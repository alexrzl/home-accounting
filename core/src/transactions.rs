//! Транзакции (FR-TXN-01..03): income/expense/transfer, фильтры, массовые операции.
//! Перевод = две связанные записи (transfer_id); source хранится отрицательной суммой,
//! target — положительной, сконвертированной по курсу НА ДАТУ (решение 2026-12-04).

use crate::accounts::{self, AccountsError};
use crate::categories::{self, CategoriesError};
use crate::money;
use crate::rates::{self, RatesError};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

#[derive(Debug, thiserror::Error)]
pub enum TransactionsError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Rates(#[from] RatesError),
    #[error(transparent)]
    Accounts(#[from] AccountsError),
    #[error(transparent)]
    Categories(#[from] CategoriesError),
    #[error("unknown transaction: {0}")]
    UnknownTransaction(String),
    #[error("invalid transaction kind: {0}")]
    InvalidKind(String),
    #[error("account is archived: {0}")]
    ArchivedAccount(String),
    #[error("category kind does not match transaction kind")]
    CategoryMismatch,
    #[error("transaction currency must equal account currency")]
    CurrencyMismatch,
    #[error("amount must be finite and positive")]
    InvalidAmount,
    #[error("transfer source and target must differ")]
    SameAccount,
    #[error("transfer rows: only comment/tags editable")]
    TransferImmutable,
    #[error("bulk category change applies only to income/expense")]
    BulkTransferCategory,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TxnFilter {
    pub from: Option<String>,
    pub to: Option<String>,
    pub account_id: Option<String>,
    pub category_id: Option<String>,
    pub tag_id: Option<String>,
    pub kind: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewTxn {
    pub account_id: String,
    pub kind: String,
    pub amount: f64,
    pub currency: String,
    pub date: String,
    pub category_id: Option<String>,
    pub payee_id: Option<String>,
    pub comment: Option<String>,
    #[serde(default)]
    pub tag_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TxnUpdate {
    pub id: String,
    pub date: String,
    pub amount: f64,
    pub category_id: Option<String>,
    pub payee_id: Option<String>,
    pub comment: Option<String>,
    #[serde(default)]
    pub tag_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TransferInput {
    pub from_account_id: String,
    pub to_account_id: String,
    pub amount: f64,
    pub date: String,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TxnRow {
    pub id: String,
    pub account_id: String,
    pub account_name: String,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub payee_id: Option<String>,
    pub payee_name: Option<String>,
    pub kind: String,
    pub amount: f64,
    pub currency: String,
    pub fx_rate: Option<f64>,
    pub date: String,
    pub comment: Option<String>,
    pub transfer_id: Option<String>,
    pub tags: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct TxnFlat {
    id: String,
    account_id: String,
    account_name: String,
    category_id: Option<String>,
    category_name: Option<String>,
    payee_id: Option<String>,
    payee_name: Option<String>,
    kind: String,
    amount: f64,
    currency: String,
    fx_rate: Option<f64>,
    date: String,
    comment: Option<String>,
    transfer_id: Option<String>,
    tags_csv: Option<String>,
}

impl From<TxnFlat> for TxnRow {
    fn from(f: TxnFlat) -> Self {
        Self {
            id: f.id,
            account_id: f.account_id,
            account_name: f.account_name,
            category_id: f.category_id,
            category_name: f.category_name,
            payee_id: f.payee_id,
            payee_name: f.payee_name,
            kind: f.kind,
            amount: f.amount,
            currency: f.currency,
            fx_rate: f.fx_rate,
            date: f.date,
            comment: f.comment,
            transfer_id: f.transfer_id,
            tags: f
                .tags_csv
                .map(|s| s.split(';').map(str::to_string).collect())
                .unwrap_or_default(),
        }
    }
}

const SELECT_BASE: &str = "SELECT t.id, t.account_id, a.name AS account_name, t.category_id, c.name AS category_name, t.payee_id, p.name AS payee_name, t.type AS kind, t.amount, t.currency, t.fx_rate, t.date, t.comment, t.transfer_id, (SELECT group_concat(g.name, ';') FROM transaction_tags tt JOIN tags g ON g.id = tt.tag_id WHERE tt.transaction_id = t.id) AS tags_csv FROM transactions t JOIN accounts a ON a.id = t.account_id LEFT JOIN categories c ON c.id = t.category_id LEFT JOIN payees p ON p.id = t.payee_id";

pub async fn list(pool: &SqlitePool, filter: &TxnFilter) -> Result<Vec<TxnRow>, TransactionsError> {
    let mut sql = SELECT_BASE.to_string();
    let mut conditions: Vec<String> = Vec::new();
    if filter.from.is_some() {
        conditions.push(format!("t.date >= ?{}", conditions.len() + 1));
    }
    if filter.to.is_some() {
        conditions.push(format!("t.date <= ?{}", conditions.len() + 1));
    }
    if filter.account_id.is_some() {
        conditions.push(format!("t.account_id = ?{}", conditions.len() + 1));
    }
    if filter.category_id.is_some() {
        conditions.push(format!("t.category_id = ?{}", conditions.len() + 1));
    }
    if filter.kind.is_some() {
        conditions.push(format!("t.type = ?{}", conditions.len() + 1));
    }
    if filter.tag_id.is_some() {
        conditions.push(format!(
            "EXISTS (SELECT 1 FROM transaction_tags tt WHERE tt.transaction_id = t.id AND tt.tag_id = ?{})",
            conditions.len() + 1
        ));
    }
    if !conditions.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&conditions.join(" AND "));
    }
    sql.push_str(" ORDER BY t.date DESC, t.created_at DESC");
    match (filter.limit, filter.offset) {
        (Some(limit), Some(offset)) => sql.push_str(&format!(" LIMIT {limit} OFFSET {offset}")),
        (Some(limit), None) => sql.push_str(&format!(" LIMIT {limit}")),
        (None, Some(offset)) => sql.push_str(&format!(" LIMIT -1 OFFSET {offset}")),
        (None, None) => {}
    }
    let mut query = sqlx::query_as::<_, TxnFlat>(&sql);
    if let Some(v) = &filter.from {
        query = query.bind(v);
    }
    if let Some(v) = &filter.to {
        query = query.bind(v);
    }
    if let Some(v) = &filter.account_id {
        query = query.bind(v);
    }
    if let Some(v) = &filter.category_id {
        query = query.bind(v);
    }
    if let Some(v) = &filter.kind {
        query = query.bind(v);
    }
    if let Some(v) = &filter.tag_id {
        query = query.bind(v);
    }
    Ok(query
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

async fn set_tags(
    conn: &mut sqlx::SqliteConnection,
    txn_id: &str,
    tag_ids: &[String],
) -> Result<(), TransactionsError> {
    sqlx::query("DELETE FROM transaction_tags WHERE transaction_id = ?1")
        .bind(txn_id)
        .execute(&mut *conn)
        .await?;
    for tag_id in tag_ids {
        sqlx::query("INSERT INTO transaction_tags (transaction_id, tag_id) VALUES (?1, ?2)")
            .bind(txn_id)
            .bind(tag_id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

async fn active_account(
    pool: &SqlitePool,
    id: &str,
) -> Result<accounts::AccountRow, TransactionsError> {
    let account = accounts::get(pool, id).await?;
    if account.is_archived {
        return Err(TransactionsError::ArchivedAccount(id.to_string()));
    }
    Ok(account)
}

async fn check_category(
    pool: &SqlitePool,
    category_id: Option<&str>,
    kind: &str,
) -> Result<(), TransactionsError> {
    if let Some(id) = category_id {
        let category = categories::get(pool, id).await?;
        if category.kind != kind {
            return Err(TransactionsError::CategoryMismatch);
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub(crate) struct PreparedTxn {
    pub id: String,
    pub account_id: String,
    pub category_id: Option<String>,
    pub payee_id: Option<String>,
    pub kind: String,
    pub amount: f64,
    pub currency: String,
    pub fx_rate: f64,
    pub date: String,
    pub comment: Option<String>,
    pub transfer_id: Option<String>,
    pub tag_ids: Vec<String>,
}

/// Связь транзакции с чеком/позицией чека (FR-MAT-09).
#[derive(Debug, Clone, Copy)]
pub(crate) struct TxnLink<'a> {
    pub receipt_id: &'a str,
    pub receipt_item_id: Option<&'a str>,
}

/// Валидация + расчёт полей без записи: матчинг вставляет результат в свою
/// SQL-транзакцию вместе с обновлением чека (атомарность коммита С6).
pub(crate) async fn prepare(
    pool: &SqlitePool,
    base: &str,
    input: &NewTxn,
) -> Result<PreparedTxn, TransactionsError> {
    if input.kind != "income" && input.kind != "expense" {
        return Err(TransactionsError::InvalidKind(input.kind.clone()));
    }
    if !input.amount.is_finite() || input.amount <= 0.0 {
        return Err(TransactionsError::InvalidAmount);
    }
    let account = active_account(pool, &input.account_id).await?;
    if account.currency != input.currency {
        // валюта транзакции = валюта счёта (FR-ACC-01/FR-TXN-01)
        return Err(TransactionsError::CurrencyMismatch);
    }
    check_category(pool, input.category_id.as_deref(), &input.kind).await?;
    let date = rates::parse_date(&input.date)?;
    let amount = money::round_amount(input.amount, &input.currency);
    let fx_rate = rates::rate_on(pool, base, &input.currency, date).await?;
    Ok(PreparedTxn {
        id: uuid::Uuid::new_v4().to_string(),
        account_id: input.account_id.clone(),
        category_id: input.category_id.clone(),
        payee_id: input.payee_id.clone(),
        kind: input.kind.clone(),
        amount,
        currency: input.currency.clone(),
        fx_rate: money::round_rate(fx_rate),
        date: input.date.clone(),
        comment: input.comment.clone(),
        transfer_id: None,
        tag_ids: input.tag_ids.clone(),
    })
}

pub(crate) async fn insert(
    conn: &mut sqlx::SqliteConnection,
    row: &PreparedTxn,
    link: Option<TxnLink<'_>>,
) -> Result<(), TransactionsError> {
    sqlx::query(
        "INSERT INTO transactions (id, household_id, account_id, category_id, payee_id, type, amount, currency, fx_rate, date, comment, transfer_id, receipt_id, receipt_item_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
    )
    .bind(&row.id)
    .bind(accounts::HOUSEHOLD_ID)
    .bind(&row.account_id)
    .bind(&row.category_id)
    .bind(&row.payee_id)
    .bind(&row.kind)
    .bind(row.amount)
    .bind(&row.currency)
    .bind(row.fx_rate)
    .bind(&row.date)
    .bind(&row.comment)
    .bind(&row.transfer_id)
    .bind(link.map(|l| l.receipt_id))
    .bind(link.and_then(|l| l.receipt_item_id))
    .bind(chrono::Utc::now().to_rfc3339())
    .execute(&mut *conn)
    .await?;
    set_tags(conn, &row.id, &row.tag_ids).await?;
    Ok(())
}

pub async fn add(
    pool: &SqlitePool,
    base: &str,
    input: &NewTxn,
) -> Result<TxnRow, TransactionsError> {
    let prepared = prepare(pool, base, input).await?;
    let mut tx = pool.begin().await?;
    insert(&mut tx, &prepared, None).await?;
    tx.commit().await?;
    get(pool, &prepared.id).await
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<TxnRow, TransactionsError> {
    let flat = sqlx::query_as::<_, TxnFlat>(&format!("{SELECT_BASE} WHERE t.id = ?1"))
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| TransactionsError::UnknownTransaction(id.to_string()))?;
    Ok(flat.into())
}

/// Перевод: две записи; target = round(X * курс A→B на дату). Дрейф общего баланса
/// от округления target ≤ 0.5 * 10^-exp(to) * rate_to (половина минорной единицы
/// target-валюты, пересчитанная в base) — см. тест inexact_cross_currency_drift.
pub(crate) async fn prepare_transfer(
    pool: &SqlitePool,
    base: &str,
    input: &TransferInput,
) -> Result<(PreparedTxn, PreparedTxn), TransactionsError> {
    if input.from_account_id == input.to_account_id {
        return Err(TransactionsError::SameAccount);
    }
    if !input.amount.is_finite() || input.amount <= 0.0 {
        return Err(TransactionsError::InvalidAmount);
    }
    let from = active_account(pool, &input.from_account_id).await?;
    let to = active_account(pool, &input.to_account_id).await?;
    let date = rates::parse_date(&input.date)?;
    let x = money::round_amount(input.amount, &from.currency);
    let rate_from = rates::rate_on(pool, base, &from.currency, date).await?;
    let rate_to = rates::rate_on(pool, base, &to.currency, date).await?;
    let y = money::convert(x, rate_from / rate_to, &to.currency);
    let transfer_id = uuid::Uuid::new_v4().to_string();
    let pair = [
        (&from.id, -x, &from.currency, money::round_rate(rate_from)),
        (&to.id, y, &to.currency, money::round_rate(rate_to)),
    ];
    let mut rows = Vec::with_capacity(2);
    for (account_id, amount, currency, fx) in pair {
        rows.push(PreparedTxn {
            id: uuid::Uuid::new_v4().to_string(),
            account_id: account_id.clone(),
            category_id: None,
            payee_id: None,
            kind: "transfer".to_string(),
            amount,
            currency: currency.clone(),
            fx_rate: fx,
            date: input.date.clone(),
            comment: input.comment.clone(),
            transfer_id: Some(transfer_id.clone()),
            tag_ids: Vec::new(),
        });
    }
    let mut iter = rows.into_iter();
    Ok((iter.next().expect("from leg"), iter.next().expect("to leg")))
}

pub async fn transfer(
    pool: &SqlitePool,
    base: &str,
    input: &TransferInput,
) -> Result<Vec<TxnRow>, TransactionsError> {
    let (from_leg, to_leg) = prepare_transfer(pool, base, input).await?;
    let mut tx = pool.begin().await?;
    insert(&mut tx, &from_leg, None).await?;
    insert(&mut tx, &to_leg, None).await?;
    tx.commit().await?;
    Ok(vec![
        get(pool, &from_leg.id).await?,
        get(pool, &to_leg.id).await?,
    ])
}

pub async fn update(
    pool: &SqlitePool,
    base: &str,
    input: &TxnUpdate,
) -> Result<(), TransactionsError> {
    let current = get(pool, &input.id).await?;
    if current.kind == "transfer" {
        if (input.amount - current.amount.abs()).abs() > 1e-9 || input.date != current.date {
            return Err(TransactionsError::TransferImmutable);
        }
        // комментарий и теги редактируются у обеих ног пары
        let transfer_id = current
            .transfer_id
            .clone()
            .unwrap_or_else(|| input.id.clone());
        let legs: Vec<String> =
            sqlx::query_scalar("SELECT id FROM transactions WHERE transfer_id = ?1")
                .bind(&transfer_id)
                .fetch_all(pool)
                .await?;
        let mut tx = pool.begin().await?;
        sqlx::query("UPDATE transactions SET comment = ?1 WHERE transfer_id = ?2")
            .bind(&input.comment)
            .bind(&transfer_id)
            .execute(&mut *tx)
            .await?;
        for leg in &legs {
            set_tags(&mut tx, leg, &input.tag_ids).await?;
        }
        tx.commit().await?;
        return Ok(());
    }
    if !input.amount.is_finite() || input.amount <= 0.0 {
        return Err(TransactionsError::InvalidAmount);
    }
    check_category(pool, input.category_id.as_deref(), &current.kind).await?;
    let date = rates::parse_date(&input.date)?;
    let amount = money::round_amount(input.amount, &current.currency);
    let fx_rate = rates::rate_on(pool, base, &current.currency, date).await?;
    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE transactions SET category_id = ?1, payee_id = ?2, amount = ?3, fx_rate = ?4, date = ?5, comment = ?6 WHERE id = ?7",
    )
    .bind(&input.category_id)
    .bind(&input.payee_id)
    .bind(amount)
    .bind(money::round_rate(fx_rate))
    .bind(&input.date)
    .bind(&input.comment)
    .bind(&input.id)
    .execute(&mut *tx)
    .await?;
    set_tags(&mut tx, &input.id, &input.tag_ids).await?;
    tx.commit().await?;
    Ok(())
}

/// Массовое удаление; удаление одной записи перевода удаляет пару целиком.
pub async fn delete(pool: &SqlitePool, ids: &[String]) -> Result<(), TransactionsError> {
    let mut all: Vec<String> = ids.to_vec();
    for id in ids {
        let row = get(pool, id).await?;
        if let Some(tid) = row.transfer_id {
            let siblings: Vec<String> =
                sqlx::query_scalar("SELECT id FROM transactions WHERE transfer_id = ?1")
                    .bind(&tid)
                    .fetch_all(pool)
                    .await?;
            for s in siblings {
                if !all.contains(&s) {
                    all.push(s);
                }
            }
        }
    }
    let mut tx = pool.begin().await?;
    for id in &all {
        // Чек, проведённый этой операцией, возвращается в new_item: иначе
        // receipts.transaction_id повис бы (FK) или остался «проведённым» без
        // операции. Статус duplicate сохраняется, но теряет ссылку на txn.
        sqlx::query("UPDATE receipt_items SET matched_transaction_id = NULL WHERE matched_transaction_id = ?1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE receipts SET status = CASE WHEN status = 'duplicate' THEN status ELSE 'new_item' END, transaction_id = NULL, match_json = NULL, matched_at = NULL WHERE transaction_id = ?1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM transaction_tags WHERE transaction_id = ?1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM transactions WHERE id = ?1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn set_category(
    pool: &SqlitePool,
    ids: &[String],
    category_id: Option<&str>,
) -> Result<(), TransactionsError> {
    let mut kind: Option<String> = None;
    for id in ids {
        let row = get(pool, id).await?;
        if row.kind == "transfer" {
            return Err(TransactionsError::BulkTransferCategory);
        }
        match &kind {
            Some(k) if k != &row.kind => return Err(TransactionsError::CategoryMismatch),
            _ => kind = Some(row.kind.clone()),
        }
    }
    if let (Some(k), Some(cid)) = (&kind, category_id) {
        check_category(pool, Some(cid), k).await?;
    }
    let mut tx = pool.begin().await?;
    for id in ids {
        sqlx::query("UPDATE transactions SET category_id = ?1 WHERE id = ?2")
            .bind(category_id)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags;

    async fn seed(pool: &SqlitePool) -> (String, String) {
        accounts::ensure_household(pool, "RUB").await.unwrap();
        let a = accounts::add(pool, "Наличные", "cash", "RUB", 1000.0)
            .await
            .unwrap();
        let b = accounts::add(pool, "Карта", "card", "RUB", 0.0)
            .await
            .unwrap();
        (a.id, b.id)
    }

    fn txn(account: &str, kind: &str, amount: f64, date: &str) -> NewTxn {
        NewTxn {
            account_id: account.to_string(),
            kind: kind.to_string(),
            amount,
            currency: "RUB".to_string(),
            date: date.to_string(),
            category_id: None,
            payee_id: None,
            comment: None,
            tag_ids: vec![],
        }
    }

    #[tokio::test]
    async fn same_currency_transfer_preserves_total() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        let (a, b) = seed(&pool).await;
        let before = accounts::balances(&pool, "RUB", rates::parse_date("2026-12-01").unwrap())
            .await
            .unwrap()
            .total_base;
        transfer(
            &pool,
            "RUB",
            &TransferInput {
                from_account_id: a.clone(),
                to_account_id: b.clone(),
                amount: 300.0,
                date: "2026-12-01".to_string(),
                comment: None,
            },
        )
        .await
        .unwrap();
        let after = accounts::balances(&pool, "RUB", rates::parse_date("2026-12-01").unwrap())
            .await
            .unwrap()
            .total_base;
        assert_eq!(before, after);
        assert_eq!(accounts::balance(&pool, &a).await.unwrap(), 700.0);
        assert_eq!(accounts::balance(&pool, &b).await.unwrap(), 300.0);
        pool.close().await;
    }

    #[tokio::test]
    async fn cross_currency_transfer_preserves_total_within_minor_unit() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        accounts::ensure_household(&pool, "RUB").await.unwrap();
        let rub = accounts::add(&pool, "Рубли", "cash", "RUB", 10000.0)
            .await
            .unwrap();
        let usd = accounts::add(&pool, "Доллары", "bank", "USD", 0.0)
            .await
            .unwrap();
        let date = rates::parse_date("2026-12-01").unwrap();
        rates::set_rate(&pool, "RUB", "USD", date, 92.0)
            .await
            .unwrap();
        let before = accounts::balances(&pool, "RUB", date)
            .await
            .unwrap()
            .total_base;
        transfer(
            &pool,
            "RUB",
            &TransferInput {
                from_account_id: rub.id.clone(),
                to_account_id: usd.id.clone(),
                amount: 9200.0,
                date: "2026-12-01".to_string(),
                comment: None,
            },
        )
        .await
        .unwrap();
        let after = accounts::balances(&pool, "RUB", date)
            .await
            .unwrap()
            .total_base;
        assert!(
            (before - after).abs() <= 0.01,
            "before {before} after {after}"
        );
        assert_eq!(accounts::balance(&pool, &usd.id).await.unwrap(), 100.0);
        pool.close().await;
    }

    #[tokio::test]
    async fn inexact_cross_currency_drift_within_tolerance() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        accounts::ensure_household(&pool, "RUB").await.unwrap();
        let rub = accounts::add(&pool, "Рубли", "cash", "RUB", 1000.0)
            .await
            .unwrap();
        let usd = accounts::add(&pool, "Доллары", "bank", "USD", 0.0)
            .await
            .unwrap();
        let date = rates::parse_date("2026-12-01").unwrap();
        let rate = 92.3456;
        rates::set_rate(&pool, "RUB", "USD", date, rate)
            .await
            .unwrap();
        let before = accounts::balances(&pool, "RUB", date)
            .await
            .unwrap()
            .total_base;
        transfer(
            &pool,
            "RUB",
            &TransferInput {
                from_account_id: rub.id.clone(),
                to_account_id: usd.id.clone(),
                amount: 1000.0,
                date: "2026-12-01".to_string(),
                comment: None,
            },
        )
        .await
        .unwrap();
        let after = accounts::balances(&pool, "RUB", date)
            .await
            .unwrap()
            .total_base;
        let tolerance = 0.5 * 0.01 * rate;
        assert!(
            (before - after).abs() <= tolerance,
            "drift {} > tolerance {tolerance}",
            (before - after).abs()
        );
        pool.close().await;
    }

    #[tokio::test]
    async fn rounding_at_boundary_and_filters() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        let (a, _b) = seed(&pool).await;
        let cat = categories::add(&pool, "Еда", "expense", None, None)
            .await
            .unwrap();
        let tag = tags::add(&pool, "дом").await.unwrap();
        let mut input = txn(&a, "expense", 2.675, "2026-12-01");
        input.category_id = Some(cat.id.clone());
        input.tag_ids = vec![tag.id.clone()];
        let row = add(&pool, "RUB", &input).await.unwrap();
        assert_eq!(row.amount, 2.68);
        let filter = TxnFilter {
            category_id: Some(cat.id.clone()),
            ..Default::default()
        };
        assert_eq!(list(&pool, &filter).await.unwrap().len(), 1);
        let filter = TxnFilter {
            tag_id: Some(tag.id.clone()),
            ..Default::default()
        };
        assert_eq!(list(&pool, &filter).await.unwrap().len(), 1);
        let filter = TxnFilter {
            from: Some("2026-12-02".to_string()),
            ..Default::default()
        };
        assert_eq!(list(&pool, &filter).await.unwrap().len(), 0);
        pool.close().await;
    }

    #[tokio::test]
    async fn category_kind_mismatch_and_bulk_delete_pair() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        let (a, b) = seed(&pool).await;
        let income_cat = categories::add(&pool, "Зарплата", "income", None, None)
            .await
            .unwrap();
        let mut input = txn(&a, "expense", 10.0, "2026-12-01");
        input.category_id = Some(income_cat.id.clone());
        assert!(matches!(
            add(&pool, "RUB", &input).await,
            Err(TransactionsError::CategoryMismatch)
        ));
        let pair = transfer(
            &pool,
            "RUB",
            &TransferInput {
                from_account_id: a.clone(),
                to_account_id: b.clone(),
                amount: 50.0,
                date: "2026-12-01".to_string(),
                comment: None,
            },
        )
        .await
        .unwrap();
        delete(&pool, &[pair[0].id.clone()]).await.unwrap();
        assert!(list(&pool, &TxnFilter::default()).await.unwrap().is_empty());
        pool.close().await;
    }
}
