//! Мастер «Новая позиция» (FR-MAT-06) и ручные решения по чеку:
//! расход/доход, сплит по позициям, перевод парой, ручной ввод при сбое OCR
//! (FR-MAT-08), отклонение и обучение правилам (FR-MAT-07).

use super::{
    find_or_create_payee, finish_batch, receipt_date, BatchOutcome, MatchError, STATUS_COMMITTED,
    STATUS_NEEDS_REVIEW, STATUS_NEW_ITEM, STATUS_OCR_FAILED, STATUS_REJECTED,
};
use crate::cloud::CloudProvider;
use crate::config::Config;
use crate::ocr::receipts::{self, ReceiptRow};
use crate::payees;
use crate::rates;
use crate::transactions::{self, NewTxn, TransferInput, TxnLink};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::SqlitePool;
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
pub struct SplitInput {
    pub amount: f64,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub new_category_name: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
    /// Позиция чека для трассировки `transactions.receipt_item_id` (FR-MAT-09).
    #[serde(default)]
    pub receipt_item_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CommitInput {
    pub receipt_id: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default)]
    pub to_account_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub new_category_name: Option<String>,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub payee_name: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    #[serde(default)]
    pub splits: Vec<SplitInput>,
    #[serde(default)]
    pub create_rule: bool,
    #[serde(default)]
    pub rule_pattern: Option<String>,
    #[serde(default)]
    pub rule_match_type: Option<String>,
    /// Сумма для ручного ввода (FR-MAT-08) или коррекции распознанной суммы.
    #[serde(default)]
    pub amount: Option<f64>,
}

fn default_kind() -> String {
    "expense".to_string()
}

#[derive(Debug, Serialize)]
pub struct CommitResult {
    pub receipt_id: String,
    pub status: String,
    pub transaction_ids: Vec<String>,
    pub rule_id: Option<String>,
    pub batch: Option<BatchOutcome>,
    pub cloud_deleted: bool,
    pub warnings: Vec<String>,
}

struct Line {
    input: NewTxn,
    receipt_item_id: Option<String>,
}

/// Коммит чека: создаёт транзакцию(и), связывает их по receipt_id/receipt_item_id,
/// при необходимости создаёт правило и завершает батч (удаление из облака).
pub async fn commit(
    pool: &SqlitePool,
    prefs: &Config,
    data_dir: &Path,
    provider: Option<&dyn CloudProvider>,
    input: &CommitInput,
) -> Result<CommitResult, MatchError> {
    let receipt = receipts::get(pool, &input.receipt_id).await?;
    if !matches!(
        receipt.status.as_str(),
        receipts::RECEIPT_RECOGNIZED | STATUS_NEEDS_REVIEW | STATUS_NEW_ITEM | STATUS_OCR_FAILED
    ) {
        return Err(MatchError::InvalidReceiptState {
            id: receipt.id,
            status: receipt.status,
        });
    }
    let kind = input.kind.trim().to_ascii_lowercase();
    if !matches!(kind.as_str(), "expense" | "income" | "transfer") {
        return Err(MatchError::InvalidInput(format!(
            "unsupported commit kind: {}",
            input.kind
        )));
    }
    let date = match input.date.as_deref() {
        Some(raw) => rates::parse_date(raw)?,
        None => receipt_date(&receipt).unwrap_or_else(rates::today),
    };
    let mut warnings: Vec<String> = Vec::new();

    if kind == "transfer" {
        return commit_transfer(
            pool,
            prefs,
            data_dir,
            provider,
            input,
            &receipt,
            date,
            &mut warnings,
        )
        .await;
    }

    if input.to_account_id.is_some() {
        return Err(MatchError::InvalidInput(
            "to_account_id is only valid for transfer".to_string(),
        ));
    }
    let Some(account_id) = input.account_id.clone() else {
        return Err(MatchError::InvalidInput(
            "account_id is required for expense/income".to_string(),
        ));
    };
    let account = crate::accounts::get(pool, &account_id).await?;
    if account.is_archived {
        return Err(MatchError::InvalidInput(format!(
            "account is archived: {account_id}"
        )));
    }
    let currency = receipt
        .currency
        .clone()
        .unwrap_or_else(|| account.currency.clone());
    if currency != account.currency {
        return Err(MatchError::InvalidInput(format!(
            "receipt currency {currency} does not match account currency {}",
            account.currency
        )));
    }

    let payee_name = input
        .payee_name
        .clone()
        .or_else(|| receipt.merchant.clone())
        .filter(|name| !name.trim().is_empty());

    let mut tx = pool.begin().await?;
    let (lines, total, category_for_rule) = build_lines(
        &mut tx,
        prefs,
        input,
        &receipt,
        &kind,
        &currency,
        &account_id,
        date,
        &mut warnings,
    )
    .await?;

    let single_transaction = lines.len() == 1;
    let mut prepared = Vec::with_capacity(lines.len());
    for line in &lines {
        let mut transaction =
            transactions::prepare(pool, &prefs.general.base_currency, &line.input).await?;
        transaction.payee_id = None;
        prepared.push((transaction, line.receipt_item_id.clone()));
    }

    let items = receipt_items(pool, &receipt.id).await?;
    for (_, item_id) in &prepared {
        if let Some(item_id) = item_id {
            if !items.contains(item_id) {
                return Err(MatchError::InvalidInput(format!(
                    "receipt_item_id {item_id} does not belong to receipt {}",
                    receipt.id
                )));
            }
        }
    }

    let mut rule_id: Option<String> = None;
    let now = chrono::Utc::now().to_rfc3339();
    let mut transaction_ids: Vec<String> = Vec::new();

    let payee_id = match payee_name.as_deref() {
        Some(name) => Some(find_or_create_payee(&mut tx, name, receipt.inn.as_deref()).await?),
        None => None,
    };
    for (mut transaction, receipt_item_id) in prepared {
        transaction.payee_id = payee_id.clone();
        transactions::insert(
            &mut tx,
            &transaction,
            Some(TxnLink {
                receipt_id: &receipt.id,
                receipt_item_id: receipt_item_id.as_deref(),
            }),
        )
        .await?;
        transaction_ids.push(transaction.id);
    }

    // Трассировка позиций: единая транзакция покрывает весь чек, сплит —
    // только явно указанные позиции (FR-MAT-09).
    if single_transaction {
        sqlx::query("UPDATE receipt_items SET matched_transaction_id = ?1 WHERE receipt_id = ?2")
            .bind(&transaction_ids[0])
            .bind(&receipt.id)
            .execute(&mut *tx)
            .await?;
    } else {
        for (transaction_id, line) in transaction_ids.iter().zip(lines.iter()) {
            if let Some(item_id) = &line.receipt_item_id {
                sqlx::query(
                    "UPDATE receipt_items SET matched_transaction_id = ?1 WHERE id = ?2 AND receipt_id = ?3",
                )
                .bind(transaction_id)
                .bind(item_id)
                .bind(&receipt.id)
                .execute(&mut *tx)
                .await?;
            }
        }
    }

    let primary_transaction = transaction_ids
        .first()
        .cloned()
        .ok_or_else(|| MatchError::InvalidInput("no transaction lines".to_string()))?;
    let match_json = json!({
        "reason": "manual_commit",
        "mode": if single_transaction { "single" } else { "split" },
        "transaction_ids": transaction_ids,
        "category_id": category_for_rule,
    })
    .to_string();
    let purchased_at = preserved_purchased_at(&receipt, date);
    update_receipt_after_commit(
        &mut tx,
        &receipt.id,
        &primary_transaction,
        total,
        &currency,
        &purchased_at,
        payee_name.as_deref(),
        &match_json,
        &now,
    )
    .await?;

    if input.create_rule {
        rule_id = Some(
            create_rule(
                &mut tx,
                input,
                &receipt,
                payee_name.as_deref(),
                category_for_rule.as_deref(),
                &account_id,
            )
            .await?,
        );
    }
    tx.commit().await?;

    let batch = match &receipt.batch_id {
        Some(batch_id) => finish_batch(pool, prefs, data_dir, provider, batch_id).await?,
        None => None,
    };
    let cloud_deleted = batch.as_ref().is_some_and(|batch| batch.cloud_deleted);
    Ok(CommitResult {
        receipt_id: receipt.id,
        status: STATUS_COMMITTED.to_string(),
        transaction_ids,
        rule_id,
        batch,
        cloud_deleted,
        warnings,
    })
}

#[allow(clippy::too_many_arguments)]
async fn commit_transfer(
    pool: &SqlitePool,
    prefs: &Config,
    data_dir: &Path,
    provider: Option<&dyn CloudProvider>,
    input: &CommitInput,
    receipt: &ReceiptRow,
    date: chrono::NaiveDate,
    warnings: &mut Vec<String>,
) -> Result<CommitResult, MatchError> {
    if !input.splits.is_empty() {
        return Err(MatchError::InvalidInput(
            "transfer does not support splits".to_string(),
        ));
    }
    if input.category_id.is_some() || input.new_category_name.is_some() {
        return Err(MatchError::InvalidInput(
            "transfer does not support a category".to_string(),
        ));
    }
    let Some(from_account_id) = input.account_id.clone() else {
        return Err(MatchError::InvalidInput(
            "account_id (transfer source) is required".to_string(),
        ));
    };
    let Some(to_account_id) = input.to_account_id.clone() else {
        return Err(MatchError::InvalidInput(
            "to_account_id is required for transfer".to_string(),
        ));
    };
    let from = crate::accounts::get(pool, &from_account_id).await?;
    if from.is_archived {
        return Err(MatchError::InvalidInput(format!(
            "account is archived: {from_account_id}"
        )));
    }
    if let Some(currency) = &receipt.currency {
        if currency != &from.currency {
            return Err(MatchError::InvalidInput(format!(
                "receipt currency {currency} does not match source account currency {}",
                from.currency
            )));
        }
    }
    let total = committed_total(input, receipt)?;
    let transfer_input = TransferInput {
        from_account_id: from_account_id.clone(),
        to_account_id,
        amount: total,
        date: date.to_string(),
        comment: input.comment.clone(),
    };
    let (from_leg, to_leg) =
        transactions::prepare_transfer(pool, &prefs.general.base_currency, &transfer_input).await?;
    let now = chrono::Utc::now().to_rfc3339();
    let mut tx = pool.begin().await?;
    transactions::insert(
        &mut tx,
        &from_leg,
        Some(TxnLink {
            receipt_id: &receipt.id,
            receipt_item_id: None,
        }),
    )
    .await?;
    transactions::insert(
        &mut tx,
        &to_leg,
        Some(TxnLink {
            receipt_id: &receipt.id,
            receipt_item_id: None,
        }),
    )
    .await?;
    sqlx::query("UPDATE receipt_items SET matched_transaction_id = ?1 WHERE receipt_id = ?2")
        .bind(&from_leg.id)
        .bind(&receipt.id)
        .execute(&mut *tx)
        .await?;
    let match_json = json!({
        "reason": "manual_commit",
        "mode": "transfer",
        "transaction_ids": [from_leg.id, to_leg.id],
        "transfer_id": from_leg.transfer_id,
    })
    .to_string();
    let purchased_at = preserved_purchased_at(receipt, date);
    update_receipt_after_commit(
        &mut tx,
        &receipt.id,
        &from_leg.id,
        total,
        &from.currency,
        &purchased_at,
        input.payee_name.as_deref(),
        &match_json,
        &now,
    )
    .await?;
    tx.commit().await?;

    let batch = match &receipt.batch_id {
        Some(batch_id) => finish_batch(pool, prefs, data_dir, provider, batch_id).await?,
        None => None,
    };
    let cloud_deleted = batch.as_ref().is_some_and(|batch| batch.cloud_deleted);
    Ok(CommitResult {
        receipt_id: receipt.id.clone(),
        status: STATUS_COMMITTED.to_string(),
        transaction_ids: vec![from_leg.id, to_leg.id],
        rule_id: None,
        batch,
        cloud_deleted,
        warnings: std::mem::take(warnings),
    })
}

/// Новая категория в той же SQL-транзакции, что и коммит чека (атомарность:
/// при сбое коммита категория не остаётся осиротевшей).
async fn create_category(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    name: &str,
    kind: &str,
) -> Result<String, MatchError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(MatchError::InvalidInput(
            "new category name is empty".to_string(),
        ));
    }
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO categories (id, household_id, name, type, parent_id, color) VALUES (?1, ?2, ?3, ?4, NULL, NULL)",
    )
    .bind(&id)
    .bind(crate::accounts::HOUSEHOLD_ID)
    .bind(name)
    .bind(kind)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

/// Собирает строки транзакций (одна или сплит) и валидирует сумму против чека.
#[allow(clippy::too_many_arguments)]
async fn build_lines(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    prefs: &Config,
    input: &CommitInput,
    receipt: &ReceiptRow,
    kind: &str,
    currency: &str,
    account_id: &str,
    date: chrono::NaiveDate,
    warnings: &mut Vec<String>,
) -> Result<(Vec<Line>, f64, Option<String>), MatchError> {
    let mut lines: Vec<Line> = Vec::new();
    let total: f64;
    let mut first_category: Option<String> = None;
    if let (Some(corrected), Some(recognized)) = (input.amount, receipt.total) {
        if (corrected - recognized).abs() > 1e-9 {
            warnings.push(format!(
                "amount corrected from {recognized:.2} to {corrected:.2}"
            ));
        }
    }

    if input.splits.is_empty() {
        let amount = committed_total(input, receipt)?;
        let category_id = match (&input.category_id, &input.new_category_name) {
            (Some(id), _) => Some(id.clone()),
            (None, Some(name)) => Some(create_category(tx, name, kind).await?),
            (None, None) => None,
        };
        first_category = category_id.clone();
        lines.push(Line {
            input: NewTxn {
                account_id: account_id.to_string(),
                kind: kind.to_string(),
                amount,
                currency: currency.to_string(),
                date: date.to_string(),
                category_id,
                payee_id: None,
                comment: input.comment.clone(),
                tag_ids: input.tag_ids.clone(),
            },
            receipt_item_id: None,
        });
        total = amount;
    } else {
        for split in &input.splits {
            if !split.amount.is_finite() || split.amount <= 0.0 {
                return Err(MatchError::InvalidInput(
                    "split amount must be finite and positive".to_string(),
                ));
            }
        }
        let expected = committed_total(input, receipt)?;
        let split_total: f64 = input.splits.iter().map(|split| split.amount).sum();
        if (split_total - expected).abs() > expected_tolerance(prefs, input.splits.len()) {
            return Err(MatchError::InvalidInput(format!(
                "split sum {split_total:.2} does not match receipt total {expected:.2}"
            )));
        }
        if (split_total - expected).abs() > 1e-9 {
            warnings.push(format!(
                "split sum differs from receipt total by {:.2}",
                split_total - expected
            ));
        }
        total = split_total;
        // Общая «новая категория» для сплита: создаётся один раз и применяется
        // к строкам без явной категории (FR-MAT-06: существующая/новая).
        let shared_category = match input.new_category_name.as_deref() {
            Some(name) if !name.trim().is_empty() => Some(create_category(tx, name, kind).await?),
            _ => None,
        };
        for split in &input.splits {
            let category_id = match (&split.category_id, &split.new_category_name) {
                (Some(id), _) => Some(id.clone()),
                (None, Some(name)) => Some(create_category(tx, name, kind).await?),
                (None, None) => shared_category
                    .clone()
                    .or_else(|| input.category_id.clone()),
            };
            if first_category.is_none() {
                first_category = category_id.clone();
            }
            lines.push(Line {
                input: NewTxn {
                    account_id: account_id.to_string(),
                    kind: kind.to_string(),
                    amount: split.amount,
                    currency: currency.to_string(),
                    date: date.to_string(),
                    category_id,
                    payee_id: None,
                    comment: split.comment.clone().or_else(|| input.comment.clone()),
                    tag_ids: input.tag_ids.clone(),
                },
                receipt_item_id: split.receipt_item_id.clone(),
            });
        }
    }
    Ok((lines, total, first_category))
}

fn expected_tolerance(prefs: &Config, lines: usize) -> f64 {
    prefs.matching.amount_tolerance.max(0.0) * lines.max(1) as f64 + 1e-9
}

fn committed_total(input: &CommitInput, receipt: &ReceiptRow) -> Result<f64, MatchError> {
    let total = input.amount.or(receipt.total).ok_or_else(|| {
        MatchError::InvalidInput(
            "receipt total is unknown; pass amount explicitly (manual entry)".to_string(),
        )
    })?;
    if !total.is_finite() || total <= 0.0 {
        return Err(MatchError::InvalidInput(
            "amount must be finite and positive".to_string(),
        ));
    }
    Ok(total)
}

async fn receipt_items(pool: &SqlitePool, receipt_id: &str) -> Result<HashSet<String>, MatchError> {
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM receipt_items WHERE receipt_id = ?1")
        .bind(receipt_id)
        .fetch_all(pool)
        .await?;
    Ok(ids.into_iter().collect())
}

/// Сохраняет распознанное время, если пользователь не менял календарную дату.
fn preserved_purchased_at(receipt: &ReceiptRow, date: chrono::NaiveDate) -> String {
    let date_text = date.to_string();
    match receipt.purchased_at.as_deref() {
        Some(raw) if raw.len() > 10 && raw.get(..10) == Some(date_text.as_str()) => raw.to_string(),
        _ => date_text,
    }
}

#[allow(clippy::too_many_arguments)]
async fn update_receipt_after_commit(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    receipt_id: &str,
    transaction_id: &str,
    total: f64,
    currency: &str,
    purchased_at: &str,
    payee_name: Option<&str>,
    match_json: &str,
    now: &str,
) -> Result<(), MatchError> {
    sqlx::query(
        "UPDATE receipts SET status = ?1, total = ?2, currency = ?3, purchased_at = ?4, merchant = COALESCE(?5, merchant), transaction_id = ?6, match_json = ?7, matched_at = ?8 WHERE id = ?9",
    )
    .bind(STATUS_COMMITTED)
    .bind(total)
    .bind(currency)
    .bind(purchased_at)
    .bind(payee_name)
    .bind(transaction_id)
    .bind(match_json)
    .bind(now)
    .bind(receipt_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query("UPDATE receipts SET transaction_id = ?1 WHERE duplicate_of = ?2")
        .bind(transaction_id)
        .bind(receipt_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn create_rule(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    input: &CommitInput,
    receipt: &ReceiptRow,
    payee_name: Option<&str>,
    category_id: Option<&str>,
    account_id: &str,
) -> Result<String, MatchError> {
    let pattern = input
        .rule_pattern
        .clone()
        .or_else(|| payee_name.map(payees::normalize_name))
        .unwrap_or_default();
    if pattern.trim().is_empty() {
        return Err(MatchError::InvalidInput(
            "cannot create a rule without a pattern/payee".to_string(),
        ));
    }
    let match_type = input
        .rule_match_type
        .clone()
        .unwrap_or_else(|| "fuzzy".to_string())
        .to_ascii_lowercase();
    if !super::rules::MATCH_TYPES.contains(&match_type.as_str()) {
        return Err(MatchError::InvalidInput(format!(
            "unsupported rule match_type: {match_type}"
        )));
    }
    if match_type == "regex" {
        regex::RegexBuilder::new(&pattern)
            .case_insensitive(true)
            .build()
            .map_err(|error| MatchError::InvalidInput(format!("invalid rule regex: {error}")))?;
    }
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO matching_rules (id, pattern, match_type, category_id, account_id, priority, created_from) VALUES (?1, ?2, ?3, ?4, ?5, 10, ?6)",
    )
    .bind(&id)
    .bind(pattern.trim())
    .bind(&match_type)
    .bind(category_id)
    .bind(account_id)
    .bind(&receipt.id)
    .execute(&mut **tx)
    .await?;
    for tag_id in &input.tag_ids {
        sqlx::query("INSERT OR IGNORE INTO matching_rule_tags (rule_id, tag_id) VALUES (?1, ?2)")
            .bind(&id)
            .bind(tag_id)
            .execute(&mut **tx)
            .await?;
    }
    Ok(id)
}

/// Связать чек с уже существующей транзакцией (FR-MAT-02: «связать»).
/// Кандидат обязан пройти те же ограничения сумма/валюта/дата, что и авто-матч.
pub async fn link_existing(
    pool: &SqlitePool,
    prefs: &Config,
    data_dir: &Path,
    provider: Option<&dyn CloudProvider>,
    receipt_id: &str,
    transaction_id: &str,
) -> Result<CommitResult, MatchError> {
    let receipt = receipts::get(pool, receipt_id).await?;
    if !matches!(
        receipt.status.as_str(),
        receipts::RECEIPT_RECOGNIZED | STATUS_NEEDS_REVIEW | STATUS_NEW_ITEM | STATUS_OCR_FAILED
    ) {
        return Err(MatchError::InvalidReceiptState {
            id: receipt.id,
            status: receipt.status,
        });
    }
    let Some(total) = receipt.total else {
        return Err(MatchError::InvalidInput(
            "receipt total is unknown; link requires a recognized amount".to_string(),
        ));
    };
    let Some(receipt_day) = receipt_date(&receipt) else {
        return Err(MatchError::InvalidInput(
            "receipt date is unknown; link requires a recognized date".to_string(),
        ));
    };
    let row: Option<(String, f64, String, String, Option<String>)> = sqlx::query_as(
        "SELECT id, amount, currency, date, receipt_id FROM transactions WHERE id = ?1 AND type = 'expense'",
    )
    .bind(transaction_id)
    .fetch_optional(pool)
    .await?;
    let Some((id, amount, currency, date, linked)) = row else {
        return Err(MatchError::InvalidInput(format!(
            "unknown transaction: {transaction_id}"
        )));
    };
    if linked.is_some() {
        return Err(MatchError::InvalidInput(format!(
            "transaction {id} is already linked to a receipt"
        )));
    }
    if receipt.currency.as_deref() != Some(currency.as_str()) {
        return Err(MatchError::InvalidInput(
            "transaction currency does not match receipt currency".to_string(),
        ));
    }
    if (amount - total).abs() > prefs.matching.amount_tolerance.max(0.0) + 1e-9 {
        return Err(MatchError::InvalidInput(
            "transaction amount is outside matching tolerance".to_string(),
        ));
    }
    let txn_day = rates::parse_date(&date)?;
    if (txn_day - receipt_day).num_days().abs() > super::DATE_WINDOW_DAYS {
        return Err(MatchError::InvalidInput(
            "transaction date is outside the matching window".to_string(),
        ));
    }

    let now = chrono::Utc::now().to_rfc3339();
    let match_json = json!({"reason": "manual_link", "transaction_id": id}).to_string();
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE transactions SET receipt_id = ?1 WHERE id = ?2")
        .bind(&receipt.id)
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE receipts SET status = ?1, transaction_id = ?2, match_json = ?3, matched_at = ?4 WHERE id = ?5",
    )
    .bind(STATUS_COMMITTED)
    .bind(&id)
    .bind(&match_json)
    .bind(&now)
    .bind(&receipt.id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE receipt_items SET matched_transaction_id = ?1 WHERE receipt_id = ?2")
        .bind(&id)
        .bind(&receipt.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE receipts SET transaction_id = ?1 WHERE duplicate_of = ?2")
        .bind(&id)
        .bind(&receipt.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let batch = match &receipt.batch_id {
        Some(batch_id) => finish_batch(pool, prefs, data_dir, provider, batch_id).await?,
        None => None,
    };
    let cloud_deleted = batch.as_ref().is_some_and(|batch| batch.cloud_deleted);
    Ok(CommitResult {
        receipt_id: receipt.id,
        status: STATUS_COMMITTED.to_string(),
        transaction_ids: vec![id],
        rule_id: None,
        batch,
        cloud_deleted,
        warnings: Vec::new(),
    })
}

/// Отклонить чек (FR-MAT-04): без транзакции, позиция не создаётся.
pub async fn reject(
    pool: &SqlitePool,
    prefs: &Config,
    data_dir: &Path,
    provider: Option<&dyn CloudProvider>,
    receipt_id: &str,
) -> Result<CommitResult, MatchError> {
    let receipt = receipts::get(pool, receipt_id).await?;
    if !matches!(
        receipt.status.as_str(),
        receipts::RECEIPT_RECOGNIZED | STATUS_NEEDS_REVIEW | STATUS_NEW_ITEM | STATUS_OCR_FAILED
    ) {
        return Err(MatchError::InvalidReceiptState {
            id: receipt.id,
            status: receipt.status,
        });
    }
    let now = chrono::Utc::now().to_rfc3339();
    let match_json = json!({"reason": "rejected"}).to_string();
    sqlx::query("UPDATE receipts SET status = ?1, match_json = ?2, matched_at = ?3 WHERE id = ?4")
        .bind(STATUS_REJECTED)
        .bind(&match_json)
        .bind(&now)
        .bind(&receipt.id)
        .execute(pool)
        .await?;
    let batch = match &receipt.batch_id {
        Some(batch_id) => finish_batch(pool, prefs, data_dir, provider, batch_id).await?,
        None => None,
    };
    let cloud_deleted = batch.as_ref().is_some_and(|batch| batch.cloud_deleted);
    Ok(CommitResult {
        receipt_id: receipt.id,
        status: STATUS_REJECTED.to_string(),
        transaction_ids: Vec::new(),
        rule_id: None,
        batch,
        cloud_deleted,
        warnings: Vec::new(),
    })
}
