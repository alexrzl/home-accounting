//! Матчинг чеков (Спринт 6, FR-MAT-01..09): дедуп чеков, fuzzy-сопоставление
//! с транзакциями и правилами, статусы, авто-коммит и мастер «Новая позиция».
//!
//! Поток: OCR оставляет чек в `recognized`/`needs_review` → [`run_pending`]
//! проверяет дубликаты, ищет существующую транзакцию, применяет правила
//! (`auto_committed`), иначе переводит чек в `new_item` (мастер) или
//! `needs_review` (неоднозначность). Когда все чеки батча терминальны, батч
//! становится `committed` и удаляется из облака тем же двухфазным путём, что и
//! импорт Спринта 4.

pub mod commit;
pub mod dedup;
pub mod rules;

use crate::accounts;
use crate::categories;
use crate::cloud::CloudProvider;
use crate::config::Config;
use crate::import::{self, ImportError};
use crate::ocr::receipts::{self, ReceiptItemRow, ReceiptOcrMeta, ReceiptRow, ReceiptsError};
use crate::payees;
use crate::rates;
use crate::transactions::{self, NewTxn, TransactionsError, TxnLink};
use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{SqliteConnection, SqlitePool};
use std::path::Path;

pub const STATUS_AUTO_COMMITTED: &str = "auto_committed";
pub const STATUS_COMMITTED: &str = "committed";
pub const STATUS_NEW_ITEM: &str = "new_item";
pub const STATUS_DUPLICATE: &str = "duplicate";
pub const STATUS_REJECTED: &str = "rejected";
pub const STATUS_NEEDS_REVIEW: &str = receipts::RECEIPT_NEEDS_REVIEW;
pub const STATUS_OCR_FAILED: &str = receipts::RECEIPT_OCR_FAILED;

/// FR-MAT-02: дата ±3 дня (зафиксировано ТЗ, не настройка).
pub const DATE_WINDOW_DAYS: i64 = 3;

/// Статусы, после которых чек больше не требует действия пользователя.
pub fn is_terminal(status: &str) -> bool {
    matches!(
        status,
        STATUS_AUTO_COMMITTED | STATUS_COMMITTED | STATUS_DUPLICATE | STATUS_REJECTED
    )
}

/// Статусы, в которых чек ещё ждёт действия пользователя.
pub fn is_pending(status: &str) -> bool {
    matches!(
        status,
        receipts::RECEIPT_RECOGNIZED | STATUS_NEW_ITEM | STATUS_NEEDS_REVIEW | STATUS_OCR_FAILED
    )
}

#[derive(Debug, thiserror::Error)]
pub enum MatchError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Import(#[from] ImportError),
    #[error(transparent)]
    Receipts(#[from] ReceiptsError),
    #[error(transparent)]
    Transactions(#[from] TransactionsError),
    #[error(transparent)]
    Payees(#[from] payees::PayeesError),
    #[error(transparent)]
    Categories(#[from] categories::CategoriesError),
    #[error(transparent)]
    Accounts(#[from] accounts::AccountsError),
    #[error(transparent)]
    Rates(#[from] rates::RatesError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unknown receipt: {0}")]
    UnknownReceipt(String),
    #[error("receipt {id} is not awaiting a decision (status: {status})")]
    InvalidReceiptState { id: String, status: String },
    #[error("invalid matching input: {0}")]
    InvalidInput(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxnCandidate {
    pub id: String,
    pub date: String,
    pub amount: f64,
    pub currency: String,
    pub payee_name: Option<String>,
    /// Jaro-Winkler между нормализованным продавцом чека и payee (0..=1).
    pub similarity: f64,
}

#[derive(Debug, Default, Serialize)]
pub struct MatchReport {
    pub scanned: usize,
    pub matched_transactions: usize,
    pub auto_committed: usize,
    pub new_items: usize,
    pub duplicates: usize,
    pub needs_review: usize,
    pub rejected: usize,
    pub cloud_deleted: usize,
    pub errors: usize,
    pub receipts: Vec<MatchOutcome>,
    pub batches: Vec<BatchOutcome>,
}

#[derive(Debug, Serialize)]
pub struct MatchOutcome {
    pub receipt_id: String,
    pub status: String,
    pub reason: String,
    pub duplicate_of: Option<String>,
    pub transaction_ids: Vec<String>,
    pub candidate_count: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchOutcome {
    pub batch_id: String,
    pub status: String,
    pub cloud_deleted: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ReceiptDetail {
    pub receipt: ReceiptRow,
    pub items: Vec<ReceiptItemRow>,
    pub candidates: Vec<TxnCandidate>,
    pub suggested_rule: Option<rules::RuleRow>,
    pub suggested_account_id: Option<String>,
    /// Движок/ошибка AI/предупреждения из ocr_json (None у старых чеков).
    pub ocr: Option<ReceiptOcrMeta>,
}

/// Один проход матчинга: чеки `recognized`/`needs_review`, ещё не матчившиеся.
pub async fn run_pending(
    pool: &SqlitePool,
    prefs: &Config,
    data_dir: &Path,
    provider: Option<&dyn CloudProvider>,
    limit: usize,
) -> Result<MatchReport, MatchError> {
    let limit = limit.clamp(1, 500) as i64;
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM receipts WHERE status IN (?1, ?2) AND matched_at IS NULL ORDER BY created_at, id LIMIT ?3",
    )
    .bind(receipts::RECEIPT_RECOGNIZED)
    .bind(receipts::RECEIPT_NEEDS_REVIEW)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    let mut report = MatchReport::default();
    let mut touched_batches: Vec<String> = Vec::new();
    for id in ids {
        report.scanned += 1;
        let row = match receipts::get(pool, &id).await {
            Ok(row) => row,
            Err(error) => {
                report.errors += 1;
                report.receipts.push(MatchOutcome {
                    receipt_id: id,
                    status: "error".to_string(),
                    reason: "load".to_string(),
                    duplicate_of: None,
                    transaction_ids: Vec::new(),
                    candidate_count: 0,
                    error: Some(error.to_string()),
                });
                continue;
            }
        };
        // Перечитываем состояние после выборки: чек мог быть проведён из GUI/CLI
        // (WAL, два процесса) — терминальные не матчим повторно.
        if row.matched_at.is_some()
            || !matches!(
                row.status.as_str(),
                receipts::RECEIPT_RECOGNIZED | receipts::RECEIPT_NEEDS_REVIEW
            )
        {
            continue;
        }
        match evaluate(pool, prefs, &row).await {
            Ok(outcome) => {
                match outcome.status.as_str() {
                    STATUS_AUTO_COMMITTED => report.auto_committed += 1,
                    STATUS_COMMITTED => report.matched_transactions += 1,
                    STATUS_NEW_ITEM => report.new_items += 1,
                    STATUS_DUPLICATE => report.duplicates += 1,
                    STATUS_NEEDS_REVIEW => report.needs_review += 1,
                    STATUS_REJECTED => report.rejected += 1,
                    _ => {}
                }
                if let Some(batch_id) = row.batch_id.clone() {
                    if !touched_batches.contains(&batch_id) {
                        touched_batches.push(batch_id);
                    }
                }
                report.receipts.push(outcome);
            }
            Err(error) => {
                report.errors += 1;
                report.receipts.push(MatchOutcome {
                    receipt_id: id,
                    status: "error".to_string(),
                    reason: "matching".to_string(),
                    duplicate_of: None,
                    transaction_ids: Vec::new(),
                    candidate_count: 0,
                    error: Some(error.to_string()),
                });
            }
        }
    }

    for batch_id in touched_batches {
        match refresh_batch(pool, prefs, data_dir, provider, &batch_id).await {
            Ok(Some(outcome)) => {
                if outcome.cloud_deleted {
                    report.cloud_deleted += 1;
                }
                report.batches.push(outcome);
            }
            Ok(None) => {}
            Err(error) => {
                report.errors += 1;
                report.batches.push(BatchOutcome {
                    batch_id,
                    status: "error".to_string(),
                    cloud_deleted: false,
                    error: Some(error.to_string()),
                });
            }
        }
    }
    Ok(report)
}

async fn evaluate(
    pool: &SqlitePool,
    prefs: &Config,
    row: &ReceiptRow,
) -> Result<MatchOutcome, MatchError> {
    let (key, key_source) = dedup::dedup_key(row);
    if let Some(key) = &key {
        sqlx::query("UPDATE receipts SET dedup_key = ?1 WHERE id = ?2 AND (dedup_key IS NULL OR dedup_key <> ?1)")
            .bind(key)
            .bind(&row.id)
            .execute(pool)
            .await?;
    }

    if let Some(hit) = dedup::find_duplicate(pool, row, key.as_deref(), key_source, prefs).await? {
        if hit.confirmed {
            return mark_duplicate(pool, row, &hit).await;
        }
        return mark_possible_duplicate(pool, row, &hit).await;
    }

    // FR-MAT-03: правила применяются и к позициям чека — категория-подсказка
    // для мастера/сплита (merchant-правило ниже решает авто-коммит).
    apply_item_rules(pool, prefs, &row.id).await?;

    if row.status == receipts::RECEIPT_NEEDS_REVIEW {
        // Низкая уверенность OCR: автоматические решения запрещены, но кандидаты
        // сохраняем, чтобы мастер показал их пользователю (FR-MAT-02/06).
        let candidates = txn_candidates(pool, prefs, row).await?;
        let match_json = json!({
            "reason": "ocr_review",
            "candidates": candidates,
        })
        .to_string();
        sqlx::query(
            "UPDATE receipts SET status = ?1, match_json = ?2, matched_at = ?3 WHERE id = ?4",
        )
        .bind(STATUS_NEEDS_REVIEW)
        .bind(&match_json)
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(&row.id)
        .execute(pool)
        .await?;
        return Ok(outcome(
            row,
            STATUS_NEEDS_REVIEW,
            "ocr_low_confidence",
            None,
            Vec::new(),
            candidates.len(),
        ));
    }

    if !is_matchable(row) {
        let match_json =
            json!({"reason": "incomplete_receipt", "key_source": key_source}).to_string();
        sqlx::query(
            "UPDATE receipts SET status = ?1, match_json = ?2, matched_at = ?3 WHERE id = ?4",
        )
        .bind(STATUS_NEEDS_REVIEW)
        .bind(&match_json)
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(&row.id)
        .execute(pool)
        .await?;
        return Ok(outcome(
            row,
            STATUS_NEEDS_REVIEW,
            "incomplete_receipt",
            None,
            Vec::new(),
            0,
        ));
    }

    let candidates = txn_candidates(pool, prefs, row).await?;
    if let Some(candidate) = dedup::strong_candidate(&candidates, prefs) {
        let transaction_id = candidate.id.clone();
        link_transaction(pool, row, candidate, "transaction").await?;
        return Ok(outcome(
            row,
            STATUS_COMMITTED,
            "transaction",
            None,
            vec![transaction_id],
            candidates.len(),
        ));
    }
    if !candidates.is_empty() {
        let match_json =
            json!({"reason": "ambiguous_transactions", "candidates": candidates}).to_string();
        sqlx::query(
            "UPDATE receipts SET status = ?1, match_json = ?2, matched_at = ?3 WHERE id = ?4",
        )
        .bind(STATUS_NEEDS_REVIEW)
        .bind(&match_json)
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(&row.id)
        .execute(pool)
        .await?;
        return Ok(outcome(
            row,
            STATUS_NEEDS_REVIEW,
            "ambiguous_transactions",
            None,
            Vec::new(),
            candidates.len(),
        ));
    }

    if prefs.matching.auto_commit {
        if let Some(transaction_id) = auto_commit(pool, prefs, row).await? {
            return Ok(outcome(
                row,
                STATUS_AUTO_COMMITTED,
                "rule",
                None,
                vec![transaction_id],
                0,
            ));
        }
    }

    let match_json =
        json!({"reason": "no_rule_no_transaction", "key_source": key_source}).to_string();
    sqlx::query("UPDATE receipts SET status = ?1, match_json = ?2, matched_at = ?3 WHERE id = ?4")
        .bind(STATUS_NEW_ITEM)
        .bind(&match_json)
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(&row.id)
        .execute(pool)
        .await?;
    Ok(outcome(
        row,
        STATUS_NEW_ITEM,
        "no_rule",
        None,
        Vec::new(),
        0,
    ))
}

/// Категории позиций по правилам (FR-MAT-03/06): заполняет только пустые
/// `receipt_items.category_id`, ошибки категории игнорируются как подсказка.
async fn apply_item_rules(
    pool: &SqlitePool,
    prefs: &Config,
    receipt_id: &str,
) -> Result<(), MatchError> {
    let items: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT id, name_normalized FROM receipt_items WHERE receipt_id = ?1 AND category_id IS NULL",
    )
    .bind(receipt_id)
    .fetch_all(pool)
    .await?;
    for (item_id, name) in items {
        let Some(name) = name.filter(|name| !name.trim().is_empty()) else {
            continue;
        };
        let Some(rule) = rules::matching_rule(pool, &name, prefs).await? else {
            continue;
        };
        let Some(category_id) = rule.category_id else {
            continue;
        };
        let Ok(category) = categories::get(pool, &category_id).await else {
            continue;
        };
        if category.kind != "expense" {
            continue;
        }
        sqlx::query("UPDATE receipt_items SET category_id = ?1 WHERE id = ?2")
            .bind(&category_id)
            .bind(&item_id)
            .execute(pool)
            .await?;
    }
    Ok(())
}

fn outcome(
    row: &ReceiptRow,
    status: &str,
    reason: &str,
    duplicate_of: Option<String>,
    transaction_ids: Vec<String>,
    candidate_count: usize,
) -> MatchOutcome {
    MatchOutcome {
        receipt_id: row.id.clone(),
        status: status.to_string(),
        reason: reason.to_string(),
        duplicate_of,
        transaction_ids,
        candidate_count,
        error: None,
    }
}

fn is_matchable(row: &ReceiptRow) -> bool {
    row.total
        .is_some_and(|total| total.is_finite() && total > 0.0)
        && row
            .currency
            .as_deref()
            .is_some_and(|currency| !currency.trim().is_empty())
        && receipt_date(row).is_some()
}

/// Календарная дата чека из `purchased_at` (date-only или ISO timestamp).
pub(crate) fn receipt_date(row: &ReceiptRow) -> Option<NaiveDate> {
    let raw = row.purchased_at.as_deref()?;
    let date = raw.get(..10)?;
    NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()
}

async fn mark_possible_duplicate(
    pool: &SqlitePool,
    row: &ReceiptRow,
    hit: &dedup::DuplicateHit,
) -> Result<MatchOutcome, MatchError> {
    let match_json = json!({
        "reason": "possible_duplicate",
        "duplicate_of": hit.canonical_id,
        "phash_distance": hit.phash_distance,
    })
    .to_string();
    sqlx::query(
        "UPDATE receipts SET status = ?1, match_json = ?2, matched_at = ?3 WHERE id = ?4 AND matched_at IS NULL",
    )
    .bind(STATUS_NEEDS_REVIEW)
    .bind(&match_json)
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(&row.id)
    .execute(pool)
    .await?;
    Ok(outcome(
        row,
        STATUS_NEEDS_REVIEW,
        "possible_duplicate",
        Some(hit.canonical_id.clone()),
        Vec::new(),
        0,
    ))
}

async fn mark_duplicate(
    pool: &SqlitePool,
    row: &ReceiptRow,
    hit: &dedup::DuplicateHit,
) -> Result<MatchOutcome, MatchError> {
    let canonical: Option<(Option<String>,)> =
        sqlx::query_as("SELECT transaction_id FROM receipts WHERE id = ?1")
            .bind(&hit.canonical_id)
            .fetch_optional(pool)
            .await?;
    let transaction_id = canonical.and_then(|(id,)| id);
    let match_json = json!({
        "reason": hit.reason,
        "duplicate_of": hit.canonical_id,
        "phash_distance": hit.phash_distance,
    })
    .to_string();
    sqlx::query(
        "UPDATE receipts SET status = ?1, duplicate_of = ?2, transaction_id = ?3, match_json = ?4, matched_at = ?5 WHERE id = ?6 AND matched_at IS NULL",
    )
    .bind(STATUS_DUPLICATE)
    .bind(&hit.canonical_id)
    .bind(&transaction_id)
    .bind(&match_json)
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(&row.id)
    .execute(pool)
    .await?;
    Ok(outcome(
        row,
        STATUS_DUPLICATE,
        hit.reason,
        Some(hit.canonical_id.clone()),
        transaction_id.into_iter().collect(),
        0,
    ))
}

async fn link_transaction(
    pool: &SqlitePool,
    row: &ReceiptRow,
    candidate: &TxnCandidate,
    reason: &str,
) -> Result<(), MatchError> {
    let now = chrono::Utc::now().to_rfc3339();
    let match_json = json!({"reason": reason, "transaction_id": candidate.id}).to_string();
    let mut tx = pool.begin().await?;
    let updated =
        sqlx::query("UPDATE transactions SET receipt_id = ?1 WHERE id = ?2 AND receipt_id IS NULL")
            .bind(&row.id)
            .bind(&candidate.id)
            .execute(&mut *tx)
            .await?;
    if updated.rows_affected() == 0 {
        return Err(MatchError::InvalidInput(format!(
            "transaction {} is already linked to another receipt",
            candidate.id
        )));
    }
    sqlx::query(
        "UPDATE receipts SET status = ?1, transaction_id = ?2, match_json = ?3, matched_at = ?4 WHERE id = ?5",
    )
    .bind(STATUS_COMMITTED)
    .bind(&candidate.id)
    .bind(&match_json)
    .bind(&now)
    .bind(&row.id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE receipt_items SET matched_transaction_id = ?1 WHERE receipt_id = ?2")
        .bind(&candidate.id)
        .bind(&row.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE receipts SET transaction_id = ?1 WHERE duplicate_of = ?2")
        .bind(&candidate.id)
        .bind(&row.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Кандидаты-транзакции: expense, та же валюта, сумма ±допуск, дата ±3 дня,
/// без привязки к другому чеку (FR-MAT-02).
pub(crate) async fn txn_candidates(
    pool: &SqlitePool,
    prefs: &Config,
    row: &ReceiptRow,
) -> Result<Vec<TxnCandidate>, MatchError> {
    if !is_matchable(row) {
        return Ok(Vec::new());
    }
    let (Some(total), Some(currency), Some(date)) =
        (row.total, row.currency.as_deref(), receipt_date(row))
    else {
        return Ok(Vec::new());
    };
    let from = (date - Duration::days(DATE_WINDOW_DAYS))
        .format("%Y-%m-%d")
        .to_string();
    let to = (date + Duration::days(DATE_WINDOW_DAYS))
        .format("%Y-%m-%d")
        .to_string();
    let rows: Vec<(String, f64, String, Option<String>)> = sqlx::query_as(
        "SELECT t.id, t.amount, t.date, p.name FROM transactions t LEFT JOIN payees p ON p.id = t.payee_id WHERE t.type = 'expense' AND t.receipt_id IS NULL AND t.currency = ?1 AND t.date BETWEEN ?2 AND ?3 ORDER BY t.date, t.id",
    )
    .bind(currency)
    .bind(&from)
    .bind(&to)
    .fetch_all(pool)
    .await?;

    let merchant = row
        .merchant
        .as_deref()
        .map(payees::normalize_name)
        .unwrap_or_default();
    let tolerance = prefs.matching.amount_tolerance.max(0.0) + 1e-9;
    let mut candidates: Vec<TxnCandidate> = Vec::new();
    for (id, amount, txn_date, payee_name) in rows {
        if (amount - total).abs() > tolerance {
            continue;
        }
        let similarity = match (&payee_name, merchant.is_empty()) {
            (Some(name), false) => strsim::jaro_winkler(&merchant, &payees::normalize_name(name)),
            _ => 0.0,
        };
        candidates.push(TxnCandidate {
            id,
            date: txn_date,
            amount,
            currency: currency.to_string(),
            payee_name,
            similarity,
        });
    }
    candidates.sort_by(|a, b| {
        b.similarity
            .partial_cmp(&a.similarity)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.date.cmp(&b.date))
    });
    Ok(candidates)
}

/// Авто-коммит по правилу (FR-MAT-05): только для `recognized` (высокая
/// уверенность OCR), правило обязано дать категорию, счёт разрешается по
/// правилу → import.account_id → первому активному счёту валюты.
async fn auto_commit(
    pool: &SqlitePool,
    prefs: &Config,
    row: &ReceiptRow,
) -> Result<Option<String>, MatchError> {
    let Some(merchant) = row.merchant.as_deref().filter(|m| !m.trim().is_empty()) else {
        return Ok(None);
    };
    let Some(total) = row.total else {
        return Ok(None);
    };
    let Some(currency) = row.currency.clone() else {
        return Ok(None);
    };
    let Some(date) = receipt_date(row) else {
        return Ok(None);
    };
    let normalized = payees::normalize_name(merchant);
    let Some(rule) = rules::matching_rule(pool, &normalized, prefs).await? else {
        return Ok(None);
    };
    let Some(category_id) = rule.category_id.clone() else {
        return Ok(None);
    };
    let Ok(category) = categories::get(pool, &category_id).await else {
        return Ok(None);
    };
    if category.kind != "expense" {
        return Ok(None);
    }
    let Some(account_id) =
        resolve_account(pool, prefs, &currency, rule.account_id.as_deref()).await?
    else {
        return Ok(None);
    };
    let input = NewTxn {
        account_id,
        kind: "expense".to_string(),
        amount: total,
        currency: currency.clone(),
        date: date.to_string(),
        category_id: Some(category_id),
        payee_id: None,
        comment: None,
        tag_ids: rule.tag_ids.clone(),
    };
    let prepared = match transactions::prepare(pool, &prefs.general.base_currency, &input).await {
        Ok(prepared) => prepared,
        Err(
            TransactionsError::Rates(_)
            | TransactionsError::Accounts(_)
            | TransactionsError::Categories(_)
            | TransactionsError::CurrencyMismatch
            | TransactionsError::ArchivedAccount(_)
            | TransactionsError::CategoryMismatch,
        ) => return Ok(None),
        Err(error) => return Err(error.into()),
    };

    let now = chrono::Utc::now().to_rfc3339();
    let mut prepared = prepared;
    let mut tx = pool.begin().await?;
    let payee_id = find_or_create_payee(&mut tx, merchant, row.inn.as_deref()).await?;
    prepared.payee_id = Some(payee_id);
    transactions::insert(
        &mut tx,
        &prepared,
        Some(TxnLink {
            receipt_id: &row.id,
            receipt_item_id: None,
        }),
    )
    .await?;
    let match_json = json!({
        "reason": "rule",
        "rule_id": rule.id,
        "rule_pattern": rule.pattern,
        "category_id": rule.category_id,
        "account_id": rule.account_id,
    })
    .to_string();
    sqlx::query(
        "UPDATE receipts SET status = ?1, transaction_id = ?2, match_json = ?3, matched_at = ?4 WHERE id = ?5",
    )
    .bind(STATUS_AUTO_COMMITTED)
    .bind(&prepared.id)
    .bind(&match_json)
    .bind(&now)
    .bind(&row.id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE receipt_items SET matched_transaction_id = ?1 WHERE receipt_id = ?2")
        .bind(&prepared.id)
        .bind(&row.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE receipts SET transaction_id = ?1 WHERE duplicate_of = ?2")
        .bind(&prepared.id)
        .bind(&row.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Some(prepared.id))
}

pub(crate) async fn find_or_create_payee(
    conn: &mut SqliteConnection,
    name: &str,
    inn: Option<&str>,
) -> Result<String, MatchError> {
    let normalized = payees::normalize_name(name);
    if let Some(id) = sqlx::query_scalar::<_, String>(
        "SELECT id FROM payees WHERE name_normalized = ?1 ORDER BY rowid LIMIT 1",
    )
    .bind(&normalized)
    .fetch_optional(&mut *conn)
    .await?
    {
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO payees (id, household_id, name, name_normalized, inn) VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&id)
    .bind(accounts::HOUSEHOLD_ID)
    .bind(name.trim())
    .bind(&normalized)
    .bind(inn)
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

/// Счёт для чека: правило → import.account_id → первый активный счёт валюты.
pub(crate) async fn resolve_account(
    pool: &SqlitePool,
    prefs: &Config,
    currency: &str,
    preferred: Option<&str>,
) -> Result<Option<String>, sqlx::Error> {
    let mut candidates: Vec<String> = Vec::new();
    if let Some(id) = preferred {
        candidates.push(id.to_string());
    }
    if let Some(id) = &prefs.import.account_id {
        candidates.push(id.clone());
    }
    for id in candidates {
        let row: Option<(String, i64)> =
            sqlx::query_as("SELECT currency, is_archived FROM accounts WHERE id = ?1")
                .bind(&id)
                .fetch_optional(pool)
                .await?;
        if let Some((account_currency, archived)) = row {
            if account_currency == currency && archived == 0 {
                return Ok(Some(id));
            }
        }
    }
    sqlx::query_scalar::<_, String>(
        "SELECT id FROM accounts WHERE currency = ?1 AND is_archived = 0 ORDER BY name, id LIMIT 1",
    )
    .bind(currency)
    .fetch_optional(pool)
    .await
}

/// Пересчёт статуса батча после матчинга и (опционально) удаление из облака.
pub(crate) async fn refresh_batch(
    pool: &SqlitePool,
    prefs: &Config,
    data_dir: &Path,
    provider: Option<&dyn CloudProvider>,
    batch_id: &str,
) -> Result<Option<BatchOutcome>, MatchError> {
    let current: Option<(String,)> =
        sqlx::query_as("SELECT status FROM import_batches WHERE batch_id = ?1")
            .bind(batch_id)
            .fetch_optional(pool)
            .await?;
    let Some((current,)) = current else {
        return Ok(None);
    };
    if !matches!(
        current.as_str(),
        import::STATUS_RECOGNIZED | import::STATUS_NEEDS_REVIEW | import::STATUS_OCR_PENDING
    ) {
        return Ok(None);
    }
    let statuses: Vec<String> =
        sqlx::query_scalar("SELECT status FROM receipts WHERE batch_id = ?1")
            .bind(batch_id)
            .fetch_all(pool)
            .await?;
    if statuses.is_empty() {
        return Ok(None);
    }
    if statuses.iter().any(|status| {
        status == receipts::RECEIPT_DOWNLOADED || status == receipts::RECEIPT_RECOGNIZED
    }) {
        return Ok(None);
    }
    let pending = statuses.iter().any(|status| is_pending(status));
    let status = if pending {
        import::STATUS_NEEDS_REVIEW
    } else {
        import::STATUS_COMMITTED
    };
    sqlx::query("UPDATE import_batches SET status = ?1, updated_at = ?2 WHERE batch_id = ?3")
        .bind(status)
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(batch_id)
        .execute(pool)
        .await?;
    let mut outcome = BatchOutcome {
        batch_id: batch_id.to_string(),
        status: status.to_string(),
        cloud_deleted: false,
        error: None,
    };
    if status == import::STATUS_COMMITTED {
        if let Some(provider) = provider {
            match import::finalize_committed(pool, provider, data_dir, prefs, batch_id).await {
                Ok(Some(report)) => {
                    outcome.status = report.status.clone();
                    outcome.cloud_deleted = report.status == import::STATUS_CLOUD_DELETED;
                    outcome.error = report.error;
                    if outcome.cloud_deleted {
                        return Ok(Some(outcome));
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    outcome.error = Some(error.to_string());
                }
            }
        }
    }
    Ok(Some(outcome))
}

/// Детали чека для мастер/CLI: позиции, кандидаты, правило и счёт-подсказки.
pub async fn detail(
    pool: &SqlitePool,
    prefs: &Config,
    receipt_id: &str,
) -> Result<ReceiptDetail, MatchError> {
    let receipt = receipts::get(pool, receipt_id).await?;
    let items = receipts::items(pool, receipt_id).await?;
    let ocr = receipts::ocr_meta(pool, receipt_id).await?;
    let candidates = txn_candidates(pool, prefs, &receipt).await?;
    let suggested_rule = match receipt
        .merchant
        .as_deref()
        .filter(|merchant| !merchant.trim().is_empty())
    {
        Some(merchant) => {
            rules::matching_rule(pool, &payees::normalize_name(merchant), prefs).await?
        }
        None => None,
    };
    let suggested_account_id = match receipt.currency.as_deref() {
        Some(currency) => {
            resolve_account(
                pool,
                prefs,
                currency,
                suggested_rule
                    .as_ref()
                    .and_then(|rule| rule.account_id.as_deref()),
            )
            .await?
        }
        None => None,
    };
    Ok(ReceiptDetail {
        receipt,
        items,
        candidates,
        suggested_rule,
        suggested_account_id,
        ocr,
    })
}

/// Пересчитать батч после ручного решения (commit/reject) и удалить облако.
pub(crate) async fn finish_batch(
    pool: &SqlitePool,
    prefs: &Config,
    data_dir: &Path,
    provider: Option<&dyn CloudProvider>,
    batch_id: &str,
) -> Result<Option<BatchOutcome>, MatchError> {
    refresh_batch(pool, prefs, data_dir, provider, batch_id).await
}

/// Разбор JSON-подсказок `match_json` (кандидаты/причина) для GUI/CLI.
#[derive(Debug, Clone, Deserialize)]
pub struct StoredMatch {
    pub reason: Option<String>,
    pub candidates: Option<Vec<TxnCandidate>>,
}

impl StoredMatch {
    pub fn parse(raw: Option<&str>) -> Option<Self> {
        let raw = raw?;
        serde_json::from_str(raw).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::local::LocalProvider;
    use crate::matching::commit::{self, CommitInput, SplitInput};
    use crate::matching::rules::{self, NewRule};
    use crate::transactions::{self, NewTxn};

    struct Fixture {
        _dir: tempfile::TempDir,
        pool: SqlitePool,
        provider: LocalProvider,
        data_dir: std::path::PathBuf,
        account_id: String,
        category_id: String,
        tag_id: String,
    }

    async fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("data");
        let cloud_dir = dir.path().join("cloud");
        std::fs::create_dir_all(&cloud_dir).unwrap();
        let pool = crate::db::open(&data_dir).await.unwrap();
        accounts::ensure_household(&pool, "RUB").await.unwrap();
        let account = accounts::add(&pool, "Наличные", "cash", "RUB", 0.0)
            .await
            .unwrap();
        let category = categories::add(&pool, "Продукты", "expense", None, None)
            .await
            .unwrap();
        let tag = crate::tags::add(&pool, "еда").await.unwrap();
        let provider = LocalProvider::new(cloud_dir.to_str().unwrap(), "");
        Fixture {
            _dir: dir,
            pool,
            provider,
            data_dir,
            account_id: account.id,
            category_id: category.id,
            tag_id: tag.id,
        }
    }

    fn prefs() -> Config {
        let mut prefs = Config::default();
        prefs.general.base_currency = "RUB".to_string();
        prefs
    }

    async fn add_batch(pool: &SqlitePool, batch: &str, status: &str) {
        sqlx::query(
            "INSERT INTO import_batches (batch_id, device_id, received_at, status, manifest_sha) VALUES (?1, 'dev-1', '2026-12-08T20:00:00Z', ?2, 'sha')",
        )
        .bind(batch)
        .bind(status)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn put_cloud(fixture: &Fixture, batch: &str) {
        let base = format!("home-finance/inbox/dev-1/{batch}");
        fixture
            .provider
            .put(&format!("{base}/manifest.json"), b"{}")
            .await
            .unwrap();
        fixture
            .provider
            .put(&format!("{base}/img_001.jpg"), b"image")
            .await
            .unwrap();
    }

    #[allow(clippy::too_many_arguments)]
    async fn add_receipt(
        pool: &SqlitePool,
        id: &str,
        batch: &str,
        status: &str,
        total: Option<f64>,
        merchant: Option<&str>,
        qr: Option<(&str, &str, &str)>,
        phash: Option<&str>,
        items: &[(&str, f64)],
    ) -> Vec<String> {
        let (qr_fn, qr_i, qr_fp) = match qr {
            Some((qr_fn, qr_i, qr_fp)) => (Some(qr_fn), Some(qr_i), Some(qr_fp)),
            None => (None, None, None),
        };
        sqlx::query(
            "INSERT INTO receipts (id, image_phash, qr_fn, qr_i, qr_fp, merchant, purchased_at, total, currency, status, source_device, batch_id, confidence, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, '2026-12-08T20:30:00', ?7, 'RUB', ?8, 'dev-1', ?9, 0.9, '2026-12-08T20:00:00Z')",
        )
        .bind(id)
        .bind(phash)
        .bind(qr_fn)
        .bind(qr_i)
        .bind(qr_fp)
        .bind(merchant)
        .bind(total)
        .bind(status)
        .bind(batch)
        .execute(pool)
        .await
        .unwrap();
        let mut item_ids = Vec::new();
        for (name, sum) in items {
            let item_id = uuid::Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO receipt_items (id, receipt_id, name_raw, name_normalized, qty, price, sum, confidence) VALUES (?1, ?2, ?3, ?3, 1, ?4, ?4, 0.9)",
            )
            .bind(&item_id)
            .bind(id)
            .bind(*name)
            .bind(*sum)
            .execute(pool)
            .await
            .unwrap();
            item_ids.push(item_id);
        }
        item_ids
    }

    async fn status_of(pool: &SqlitePool, id: &str) -> String {
        sqlx::query_scalar("SELECT status FROM receipts WHERE id = ?1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn batch_status(pool: &SqlitePool, id: &str) -> String {
        sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = ?1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn transaction_count(pool: &SqlitePool) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn add_existing_expense(
        fixture: &Fixture,
        amount: f64,
        date: &str,
        payee: Option<&str>,
    ) -> String {
        let payee_id = match payee {
            Some(name) => Some(payees::add(&fixture.pool, name, None).await.unwrap().id),
            None => None,
        };
        let input = NewTxn {
            account_id: fixture.account_id.clone(),
            kind: "expense".to_string(),
            amount,
            currency: "RUB".to_string(),
            date: date.to_string(),
            category_id: Some(fixture.category_id.clone()),
            payee_id,
            comment: None,
            tag_ids: vec![],
        };
        transactions::add(&fixture.pool, "RUB", &input)
            .await
            .unwrap()
            .id
    }

    fn rule(pattern: &str, category_id: Option<&str>) -> NewRule {
        NewRule {
            pattern: pattern.to_string(),
            match_type: "fuzzy".to_string(),
            category_id: category_id.map(str::to_string),
            account_id: None,
            priority: 10,
            tag_ids: vec![],
            created_from: None,
        }
    }

    #[tokio::test]
    async fn rule_auto_commits_and_deletes_cloud() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "recognized").await;
        put_cloud(&fixture, "batch-1").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            "recognized",
            Some(250.0),
            Some("ООО «Магнит»"),
            Some(("9289000100123456", "12345", "1234567890")),
            Some("ffffffffffffffff"),
            &[("Молоко", 250.0)],
        )
        .await;
        let mut rule = rule("магнит", Some(&fixture.category_id));
        rule.tag_ids = vec![fixture.tag_id.clone()];
        rules::add(&fixture.pool, &rule).await.unwrap();

        let report = run_pending(
            &fixture.pool,
            &prefs(),
            &fixture.data_dir,
            Some(&fixture.provider),
            10,
        )
        .await
        .unwrap();
        assert_eq!(report.scanned, 1);
        assert_eq!(report.auto_committed, 1, "{report:?}");
        assert_eq!(report.cloud_deleted, 1);
        assert_eq!(
            status_of(&fixture.pool, "receipt-1").await,
            STATUS_AUTO_COMMITTED
        );

        let txn: (f64, String, Option<String>, Option<String>, Option<String>) = sqlx::query_as(
            "SELECT amount, type, category_id, payee_id, receipt_id FROM transactions",
        )
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(txn.0, 250.0);
        assert_eq!(txn.1, "expense");
        assert_eq!(txn.2.as_deref(), Some(fixture.category_id.as_str()));
        assert!(txn.3.is_some(), "payee was not created");
        assert_eq!(txn.4.as_deref(), Some("receipt-1"));
        let tags: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transaction_tags")
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
        assert_eq!(tags, 1, "rule tags were not applied");
        let matched: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM receipt_items WHERE matched_transaction_id IS NOT NULL",
        )
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(matched, 1);
        assert_eq!(
            batch_status(&fixture.pool, "batch-1").await,
            import::STATUS_CLOUD_DELETED
        );
        assert!(fixture
            .provider
            .list("home-finance/inbox/dev-1/batch-1")
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn no_rule_creates_new_item_and_keeps_cloud() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "recognized").await;
        put_cloud(&fixture, "batch-1").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[],
        )
        .await;

        let report = run_pending(
            &fixture.pool,
            &prefs(),
            &fixture.data_dir,
            Some(&fixture.provider),
            10,
        )
        .await
        .unwrap();
        assert_eq!(report.new_items, 1);
        assert_eq!(status_of(&fixture.pool, "receipt-1").await, STATUS_NEW_ITEM);
        assert_eq!(
            batch_status(&fixture.pool, "batch-1").await,
            import::STATUS_NEEDS_REVIEW
        );
        assert_eq!(transaction_count(&fixture.pool).await, 0);
        assert_eq!(
            fixture
                .provider
                .list("home-finance/inbox/dev-1/batch-1")
                .await
                .unwrap()
                .len(),
            2
        );
    }

    #[tokio::test]
    async fn existing_transaction_is_linked_without_duplication() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "recognized").await;
        put_cloud(&fixture, "batch-1").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[("Молоко", 250.0)],
        )
        .await;
        let existing = add_existing_expense(&fixture, 250.0, "2026-12-08", Some("Магнит")).await;

        let report = run_pending(
            &fixture.pool,
            &prefs(),
            &fixture.data_dir,
            Some(&fixture.provider),
            10,
        )
        .await
        .unwrap();
        assert_eq!(report.matched_transactions, 1, "{report:?}");
        assert_eq!(
            status_of(&fixture.pool, "receipt-1").await,
            STATUS_COMMITTED
        );
        assert_eq!(transaction_count(&fixture.pool).await, 1);
        let linked: Option<String> =
            sqlx::query_scalar("SELECT receipt_id FROM transactions WHERE id = ?1")
                .bind(&existing)
                .fetch_one(&fixture.pool)
                .await
                .unwrap();
        assert_eq!(linked.as_deref(), Some("receipt-1"));
        assert_eq!(
            batch_status(&fixture.pool, "batch-1").await,
            import::STATUS_CLOUD_DELETED
        );
    }

    #[tokio::test]
    async fn ambiguous_candidates_go_to_needs_review() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "recognized").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[],
        )
        .await;
        add_existing_expense(&fixture, 250.0, "2026-12-08", Some("Магнит")).await;
        add_existing_expense(&fixture, 250.0, "2026-12-09", Some("Магнит")).await;

        let report = run_pending(
            &fixture.pool,
            &prefs(),
            &fixture.data_dir,
            Some(&fixture.provider),
            10,
        )
        .await
        .unwrap();
        assert_eq!(report.needs_review, 1, "{report:?}");
        assert_eq!(report.receipts[0].candidate_count, 2);
        let raw: Option<String> =
            sqlx::query_scalar("SELECT match_json FROM receipts WHERE id = 'receipt-1'")
                .fetch_one(&fixture.pool)
                .await
                .unwrap();
        let stored = StoredMatch::parse(raw.as_deref()).unwrap();
        assert_eq!(stored.candidates.unwrap().len(), 2);
        assert_eq!(transaction_count(&fixture.pool).await, 2);
    }

    #[tokio::test]
    async fn item_rules_fill_item_category_suggestion() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "recognized").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[("Молоко", 250.0)],
        )
        .await;
        rules::add(&fixture.pool, &rule("молоко", Some(&fixture.category_id)))
            .await
            .unwrap();
        let report = run_pending(&fixture.pool, &prefs(), &fixture.data_dir, None, 10)
            .await
            .unwrap();
        assert_eq!(report.new_items, 1, "{report:?}");
        let category: Option<String> = sqlx::query_scalar(
            "SELECT category_id FROM receipt_items WHERE receipt_id = 'receipt-1'",
        )
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(category.as_deref(), Some(fixture.category_id.as_str()));
    }

    #[tokio::test]
    async fn duplicate_by_qr_is_linked_without_transaction() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-canon", "committed").await;
        add_batch(&fixture.pool, "batch-2", "recognized").await;
        put_cloud(&fixture, "batch-2").await;
        add_receipt(
            &fixture.pool,
            "receipt-canon",
            "batch-canon",
            "committed",
            Some(250.0),
            Some("Магнит"),
            Some(("9289000100123456", "12345", "1234567890")),
            None,
            &[],
        )
        .await;
        let canonical_key =
            dedup::qr_key(Some("9289000100123456"), Some("12345"), Some("1234567890")).unwrap();
        sqlx::query("UPDATE receipts SET dedup_key = ?1 WHERE id = 'receipt-canon'")
            .bind(&canonical_key)
            .execute(&fixture.pool)
            .await
            .unwrap();
        add_receipt(
            &fixture.pool,
            "receipt-dup",
            "batch-2",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            Some(("9289000100123456", "12345", "1234567890")),
            None,
            &[],
        )
        .await;

        let report = run_pending(
            &fixture.pool,
            &prefs(),
            &fixture.data_dir,
            Some(&fixture.provider),
            10,
        )
        .await
        .unwrap();
        assert_eq!(report.duplicates, 1, "{report:?}");
        assert_eq!(
            status_of(&fixture.pool, "receipt-dup").await,
            STATUS_DUPLICATE
        );
        let (duplicate_of, transaction_id): (Option<String>, Option<String>) = sqlx::query_as(
            "SELECT duplicate_of, transaction_id FROM receipts WHERE id = 'receipt-dup'",
        )
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(duplicate_of.as_deref(), Some("receipt-canon"));
        assert!(transaction_id.is_none());
        assert_eq!(transaction_count(&fixture.pool).await, 0);
        assert_eq!(
            batch_status(&fixture.pool, "batch-2").await,
            import::STATUS_CLOUD_DELETED
        );
    }

    #[tokio::test]
    async fn fallback_key_without_phash_confirmation_is_possible_duplicate() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-canon", "committed").await;
        add_batch(&fixture.pool, "batch-2", "recognized").await;
        add_receipt(
            &fixture.pool,
            "receipt-canon",
            "batch-canon",
            "committed",
            Some(250.0),
            Some("Магнит"),
            None,
            Some("ffffffffffffffff"),
            &[],
        )
        .await;
        let key = dedup::fallback_key(Some("Магнит"), Some("2026-12-08"), Some(250.0)).unwrap();
        sqlx::query("UPDATE receipts SET dedup_key = ?1 WHERE id = 'receipt-canon'")
            .bind(&key)
            .execute(&fixture.pool)
            .await
            .unwrap();
        add_receipt(
            &fixture.pool,
            "receipt-dup",
            "batch-2",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            None,
            Some("000000000000000f"),
            &[],
        )
        .await;

        let report = run_pending(&fixture.pool, &prefs(), &fixture.data_dir, None, 10)
            .await
            .unwrap();
        assert_eq!(report.duplicates, 0, "{report:?}");
        assert_eq!(report.needs_review, 1);
        assert_eq!(
            status_of(&fixture.pool, "receipt-dup").await,
            STATUS_NEEDS_REVIEW
        );
        assert_eq!(report.receipts[0].reason, "possible_duplicate");
    }

    #[tokio::test]
    async fn fallback_key_with_matching_phash_is_duplicate() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-canon", "committed").await;
        add_batch(&fixture.pool, "batch-2", "recognized").await;
        add_receipt(
            &fixture.pool,
            "receipt-canon",
            "batch-canon",
            "committed",
            Some(250.0),
            Some("Магнит"),
            None,
            Some("ffffffffffffffff"),
            &[],
        )
        .await;
        let key = dedup::fallback_key(Some("Магнит"), Some("2026-12-08"), Some(250.0)).unwrap();
        sqlx::query("UPDATE receipts SET dedup_key = ?1 WHERE id = 'receipt-canon'")
            .bind(&key)
            .execute(&fixture.pool)
            .await
            .unwrap();
        add_receipt(
            &fixture.pool,
            "receipt-dup",
            "batch-2",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            None,
            Some("fffffffffffffffe"),
            &[],
        )
        .await;

        let report = run_pending(&fixture.pool, &prefs(), &fixture.data_dir, None, 10)
            .await
            .unwrap();
        assert_eq!(report.duplicates, 1, "{report:?}");
        assert_eq!(
            status_of(&fixture.pool, "receipt-dup").await,
            STATUS_DUPLICATE
        );
    }

    #[tokio::test]
    async fn duplicate_by_phash_requires_same_day_and_total() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-canon", "committed").await;
        add_batch(&fixture.pool, "batch-2", "recognized").await;
        add_receipt(
            &fixture.pool,
            "receipt-canon",
            "batch-canon",
            "committed",
            Some(250.0),
            Some("Магнит"),
            None,
            Some("ffffffffffffffff"),
            &[],
        )
        .await;
        add_receipt(
            &fixture.pool,
            "receipt-dup",
            "batch-2",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            None,
            Some("fffffffffffffffe"),
            &[],
        )
        .await;

        let report = run_pending(&fixture.pool, &prefs(), &fixture.data_dir, None, 10)
            .await
            .unwrap();
        assert_eq!(report.duplicates, 1, "{report:?}");
        assert_eq!(
            status_of(&fixture.pool, "receipt-dup").await,
            STATUS_DUPLICATE
        );
        let raw: Option<String> =
            sqlx::query_scalar("SELECT match_json FROM receipts WHERE id = 'receipt-dup'")
                .fetch_one(&fixture.pool)
                .await
                .unwrap();
        let stored = StoredMatch::parse(raw.as_deref()).unwrap();
        assert_eq!(stored.reason.as_deref(), Some("duplicate_phash"));
    }

    #[tokio::test]
    async fn different_qr_keys_are_not_phash_duplicates() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-canon", "committed").await;
        add_batch(&fixture.pool, "batch-2", "recognized").await;
        add_receipt(
            &fixture.pool,
            "receipt-canon",
            "batch-canon",
            "committed",
            Some(250.0),
            Some("Магнит"),
            Some(("9289000100123456", "12345", "1234567890")),
            Some("ffffffffffffffff"),
            &[],
        )
        .await;
        add_receipt(
            &fixture.pool,
            "receipt-dup",
            "batch-2",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            Some(("9289000100123456", "12345", "0000000001")),
            Some("fffffffffffffffe"),
            &[],
        )
        .await;

        let report = run_pending(&fixture.pool, &prefs(), &fixture.data_dir, None, 10)
            .await
            .unwrap();
        assert_eq!(report.duplicates, 0, "{report:?}");
        assert_eq!(
            status_of(&fixture.pool, "receipt-dup").await,
            STATUS_NEW_ITEM
        );
    }

    #[tokio::test]
    async fn low_confidence_is_never_auto_committed() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "needs_review").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            "needs_review",
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[],
        )
        .await;
        rules::add(&fixture.pool, &rule("магнит", Some(&fixture.category_id)))
            .await
            .unwrap();

        let report = run_pending(&fixture.pool, &prefs(), &fixture.data_dir, None, 10)
            .await
            .unwrap();
        assert_eq!(report.needs_review, 1, "{report:?}");
        assert_eq!(report.auto_committed, 0);
        assert_eq!(
            status_of(&fixture.pool, "receipt-1").await,
            STATUS_NEEDS_REVIEW
        );
        assert_eq!(transaction_count(&fixture.pool).await, 0);
        assert_eq!(
            batch_status(&fixture.pool, "batch-1").await,
            import::STATUS_NEEDS_REVIEW
        );
    }

    #[tokio::test]
    async fn unmatched_candidate_blocks_auto_commit() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "recognized").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[],
        )
        .await;
        add_existing_expense(&fixture, 250.0, "2026-12-08", None).await;
        rules::add(&fixture.pool, &rule("магнит", Some(&fixture.category_id)))
            .await
            .unwrap();

        let report = run_pending(&fixture.pool, &prefs(), &fixture.data_dir, None, 10)
            .await
            .unwrap();
        assert_eq!(report.auto_committed, 0, "{report:?}");
        assert_eq!(report.needs_review, 1);
        assert_eq!(transaction_count(&fixture.pool).await, 1);
    }

    #[tokio::test]
    async fn second_run_does_not_rematch() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "recognized").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            "recognized",
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[],
        )
        .await;
        let first = run_pending(&fixture.pool, &prefs(), &fixture.data_dir, None, 10)
            .await
            .unwrap();
        assert_eq!(first.scanned, 1);
        let second = run_pending(&fixture.pool, &prefs(), &fixture.data_dir, None, 10)
            .await
            .unwrap();
        assert_eq!(second.scanned, 0);
    }

    fn commit_input(fixture: &Fixture, receipt_id: &str) -> CommitInput {
        CommitInput {
            receipt_id: receipt_id.to_string(),
            kind: "expense".to_string(),
            account_id: Some(fixture.account_id.clone()),
            to_account_id: None,
            category_id: Some(fixture.category_id.clone()),
            new_category_name: None,
            date: None,
            payee_name: Some("Магнит".to_string()),
            comment: Some("чек".to_string()),
            tag_ids: vec![fixture.tag_id.clone()],
            splits: vec![],
            create_rule: false,
            rule_pattern: None,
            rule_match_type: None,
            amount: None,
        }
    }

    #[tokio::test]
    async fn commit_single_creates_transaction_traceability_and_rule() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "needs_review").await;
        put_cloud(&fixture, "batch-1").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            STATUS_NEW_ITEM,
            Some(250.0),
            Some("ООО «Магнит»"),
            None,
            None,
            &[("Молоко", 250.0)],
        )
        .await;
        let mut input = commit_input(&fixture, "receipt-1");
        input.create_rule = true;
        input.rule_match_type = Some("exact".to_string());

        let result = commit::commit(
            &fixture.pool,
            &prefs(),
            &fixture.data_dir,
            Some(&fixture.provider),
            &input,
        )
        .await
        .unwrap();
        assert_eq!(result.status, STATUS_COMMITTED);
        assert_eq!(result.transaction_ids.len(), 1);
        assert!(result.cloud_deleted);
        let rule_id = result.rule_id.expect("rule not created");
        let created = rules::get(&fixture.pool, &rule_id).await.unwrap();
        assert_eq!(created.pattern, "магнит");
        assert_eq!(created.match_type, "exact");
        assert_eq!(
            created.category_id.as_deref(),
            Some(fixture.category_id.as_str())
        );
        assert_eq!(
            created.account_id.as_deref(),
            Some(fixture.account_id.as_str())
        );
        assert_eq!(created.created_from.as_deref(), Some("receipt-1"));
        assert_eq!(created.tag_ids, vec![fixture.tag_id.clone()]);

        let txn = transactions::get(&fixture.pool, &result.transaction_ids[0])
            .await
            .unwrap();
        assert_eq!(txn.amount, 250.0);
        assert_eq!(txn.category_name.as_deref(), Some("Продукты"));
        assert_eq!(txn.payee_name.as_deref(), Some("Магнит"));
        assert_eq!(txn.tags, vec!["еда".to_string()]);
        let (receipt_link, item_link): (Option<String>, Option<String>) =
            sqlx::query_as("SELECT receipt_id, receipt_item_id FROM transactions WHERE id = ?1")
                .bind(&txn.id)
                .fetch_one(&fixture.pool)
                .await
                .unwrap();
        assert_eq!(receipt_link.as_deref(), Some("receipt-1"));
        assert!(item_link.is_none());

        let receipt = receipts::get(&fixture.pool, "receipt-1").await.unwrap();
        assert_eq!(receipt.status, STATUS_COMMITTED);
        assert_eq!(receipt.total, Some(250.0));
        assert_eq!(receipt.transaction_id.as_deref(), Some(txn.id.as_str()));
        assert_eq!(
            batch_status(&fixture.pool, "batch-1").await,
            import::STATUS_CLOUD_DELETED
        );
        let matched: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM receipt_items WHERE matched_transaction_id = ?1",
        )
        .bind(&txn.id)
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(matched, 1);
    }

    #[tokio::test]
    async fn commit_split_links_items_and_validates_sum() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "needs_review").await;
        put_cloud(&fixture, "batch-1").await;
        let items = add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            STATUS_NEW_ITEM,
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[("Молоко", 100.0), ("Хлеб", 150.0)],
        )
        .await;
        let mut bad = commit_input(&fixture, "receipt-1");
        bad.kind = "expense".to_string();
        bad.splits = vec![
            SplitInput {
                amount: 100.0,
                category_id: Some(fixture.category_id.clone()),
                new_category_name: None,
                comment: None,
                receipt_item_id: Some(items[0].clone()),
            },
            SplitInput {
                amount: 100.0,
                category_id: Some(fixture.category_id.clone()),
                new_category_name: None,
                comment: None,
                receipt_item_id: Some(items[1].clone()),
            },
        ];
        let error = commit::commit(&fixture.pool, &prefs(), &fixture.data_dir, None, &bad)
            .await
            .unwrap_err();
        assert!(matches!(error, MatchError::InvalidInput(_)), "{error:?}");
        assert_eq!(status_of(&fixture.pool, "receipt-1").await, STATUS_NEW_ITEM);

        let mut input = bad;
        input.splits[0].amount = 100.0;
        input.splits[1].amount = 150.0;
        input.comment = None;
        let result = commit::commit(
            &fixture.pool,
            &prefs(),
            &fixture.data_dir,
            Some(&fixture.provider),
            &input,
        )
        .await
        .unwrap();
        assert_eq!(result.transaction_ids.len(), 2);
        assert_eq!(transaction_count(&fixture.pool).await, 2);
        for (transaction_id, item_id) in result.transaction_ids.iter().zip(items.iter()) {
            let linked: Option<String> = sqlx::query_scalar(
                "SELECT matched_transaction_id FROM receipt_items WHERE id = ?1 AND receipt_id = 'receipt-1'",
            )
            .bind(item_id)
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
            assert_eq!(linked.as_deref(), Some(transaction_id.as_str()));
            let item_link: Option<String> =
                sqlx::query_scalar("SELECT receipt_item_id FROM transactions WHERE id = ?1")
                    .bind(transaction_id)
                    .fetch_one(&fixture.pool)
                    .await
                    .unwrap();
            assert_eq!(item_link.as_deref(), Some(item_id.as_str()));
        }
        assert_eq!(
            batch_status(&fixture.pool, "batch-1").await,
            import::STATUS_CLOUD_DELETED
        );
    }

    #[tokio::test]
    async fn commit_transfer_creates_linked_pair() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "needs_review").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            STATUS_NEW_ITEM,
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[("Молоко", 250.0)],
        )
        .await;
        let to = accounts::add(&fixture.pool, "Карта", "card", "RUB", 0.0)
            .await
            .unwrap();
        let mut input = commit_input(&fixture, "receipt-1");
        input.kind = "transfer".to_string();
        input.category_id = None;
        input.to_account_id = Some(to.id);
        input.payee_name = Some("Магнит".to_string());

        let result = commit::commit(&fixture.pool, &prefs(), &fixture.data_dir, None, &input)
            .await
            .unwrap();
        assert_eq!(result.transaction_ids.len(), 2);
        let rows: Vec<(String, Option<String>, Option<String>, f64)> = sqlx::query_as(
            "SELECT id, transfer_id, receipt_id, amount FROM transactions ORDER BY amount",
        )
        .fetch_all(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].3, -250.0);
        assert_eq!(rows[1].3, 250.0);
        assert_eq!(rows[0].1, rows[1].1);
        assert!(rows.iter().all(|row| row.2.as_deref() == Some("receipt-1")));
        let receipt = receipts::get(&fixture.pool, "receipt-1").await.unwrap();
        assert_eq!(receipt.status, STATUS_COMMITTED);
        assert!(receipt.transaction_id.is_some());
        let matched: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM receipt_items WHERE matched_transaction_id = ?1",
        )
        .bind(receipt.transaction_id.as_deref().unwrap())
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(matched, 1);
    }

    #[tokio::test]
    async fn manual_entry_fills_missing_total_after_ocr_failure() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "needs_review").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            STATUS_OCR_FAILED,
            None,
            Some("Магнит"),
            None,
            None,
            &[],
        )
        .await;
        let mut input = commit_input(&fixture, "receipt-1");
        input.amount = Some(99.5);
        input.date = Some("2026-12-07".to_string());

        let result = commit::commit(&fixture.pool, &prefs(), &fixture.data_dir, None, &input)
            .await
            .unwrap();
        assert_eq!(result.status, STATUS_COMMITTED);
        let receipt = receipts::get(&fixture.pool, "receipt-1").await.unwrap();
        assert_eq!(receipt.total, Some(99.5));
        assert_eq!(receipt.purchased_at.as_deref(), Some("2026-12-07"));
        let amount: f64 = sqlx::query_scalar("SELECT amount FROM transactions")
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
        assert_eq!(amount, 99.5);
    }

    #[tokio::test]
    async fn reject_completes_batch_and_keeps_no_transaction() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "needs_review").await;
        put_cloud(&fixture, "batch-1").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            STATUS_NEW_ITEM,
            Some(250.0),
            None,
            None,
            None,
            &[],
        )
        .await;
        let result = commit::reject(
            &fixture.pool,
            &prefs(),
            &fixture.data_dir,
            Some(&fixture.provider),
            "receipt-1",
        )
        .await
        .unwrap();
        assert_eq!(result.status, STATUS_REJECTED);
        assert!(result.cloud_deleted);
        assert_eq!(status_of(&fixture.pool, "receipt-1").await, STATUS_REJECTED);
        assert_eq!(transaction_count(&fixture.pool).await, 0);
        assert_eq!(
            batch_status(&fixture.pool, "batch-1").await,
            import::STATUS_CLOUD_DELETED
        );
    }

    #[tokio::test]
    async fn link_existing_validates_window_and_traceability() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "needs_review").await;
        put_cloud(&fixture, "batch-1").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            STATUS_NEEDS_REVIEW,
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[("Молоко", 250.0)],
        )
        .await;
        let existing = add_existing_expense(&fixture, 250.0, "2026-12-09", Some("Магнит")).await;
        let distant = add_existing_expense(&fixture, 250.0, "2026-12-20", Some("Магнит")).await;

        let error = commit::link_existing(
            &fixture.pool,
            &prefs(),
            &fixture.data_dir,
            None,
            "receipt-1",
            &distant,
        )
        .await
        .unwrap_err();
        assert!(matches!(error, MatchError::InvalidInput(_)), "{error:?}");

        let result = commit::link_existing(
            &fixture.pool,
            &prefs(),
            &fixture.data_dir,
            Some(&fixture.provider),
            "receipt-1",
            &existing,
        )
        .await
        .unwrap();
        assert_eq!(result.transaction_ids, vec![existing.clone()]);
        assert!(result.cloud_deleted);
        let receipt = receipts::get(&fixture.pool, "receipt-1").await.unwrap();
        assert_eq!(receipt.status, STATUS_COMMITTED);
        assert_eq!(receipt.transaction_id.as_deref(), Some(existing.as_str()));
        let linked: Option<String> =
            sqlx::query_scalar("SELECT receipt_id FROM transactions WHERE id = ?1")
                .bind(&existing)
                .fetch_one(&fixture.pool)
                .await
                .unwrap();
        assert_eq!(linked.as_deref(), Some("receipt-1"));
        let matched: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM receipt_items WHERE matched_transaction_id = ?1",
        )
        .bind(&existing)
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(matched, 1);
    }

    #[tokio::test]
    async fn deleting_linked_transaction_reopens_receipt() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "needs_review").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            STATUS_NEW_ITEM,
            Some(250.0),
            Some("Магнит"),
            None,
            None,
            &[("Молоко", 250.0)],
        )
        .await;
        let input = commit_input(&fixture, "receipt-1");
        let result = commit::commit(&fixture.pool, &prefs(), &fixture.data_dir, None, &input)
            .await
            .unwrap();
        transactions::delete(&fixture.pool, &result.transaction_ids)
            .await
            .unwrap();
        let receipt = receipts::get(&fixture.pool, "receipt-1").await.unwrap();
        assert_eq!(receipt.status, STATUS_NEW_ITEM);
        assert!(receipt.transaction_id.is_none());
        assert_eq!(transaction_count(&fixture.pool).await, 0);
        let matched: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM receipt_items WHERE matched_transaction_id IS NOT NULL",
        )
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(matched, 0);
    }

    #[tokio::test]
    async fn commit_rejects_terminal_receipt() {
        let fixture = fixture().await;
        add_batch(&fixture.pool, "batch-1", "committed").await;
        add_receipt(
            &fixture.pool,
            "receipt-1",
            "batch-1",
            STATUS_COMMITTED,
            Some(250.0),
            None,
            None,
            None,
            &[],
        )
        .await;
        let input = commit_input(&fixture, "receipt-1");
        let error = commit::commit(&fixture.pool, &prefs(), &fixture.data_dir, None, &input)
            .await
            .unwrap_err();
        assert!(matches!(error, MatchError::InvalidReceiptState { .. }));
        assert_eq!(transaction_count(&fixture.pool).await, 0);
    }
}
