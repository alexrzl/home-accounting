//! Счета (FR-ACC-01/02): CRUD, архивация, балансы в базовой валюте.

use crate::money;
use crate::rates::{self, RatesError};
use serde::Serialize;
use sqlx::SqlitePool;

pub const HOUSEHOLD_ID: &str = "household-default";
pub const ACCOUNT_KINDS: [&str; 4] = ["cash", "bank", "card", "invest"];

#[derive(Debug, thiserror::Error)]
pub enum AccountsError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Rates(#[from] RatesError),
    #[error("unknown account: {0}")]
    UnknownAccount(String),
    #[error("invalid account kind: {0}")]
    InvalidKind(String),
    #[error("account currency cannot change while transactions exist")]
    CurrencyInUse,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct AccountRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub currency: String,
    pub initial_balance: f64,
    pub is_archived: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountBalance {
    pub account_id: String,
    pub name: String,
    pub currency: String,
    pub balance: f64,
    pub balance_base: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Balances {
    pub base_currency: String,
    pub total_base: f64,
    pub accounts: Vec<AccountBalance>,
}

pub async fn ensure_household(
    pool: &SqlitePool,
    base_currency: &str,
) -> Result<String, AccountsError> {
    sqlx::query(
        "INSERT OR IGNORE INTO households (id, name, base_currency, created_at) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(HOUSEHOLD_ID)
    .bind("Дом")
    .bind(base_currency)
    .bind(chrono::Utc::now().to_rfc3339())
    .execute(pool)
    .await?;
    Ok(HOUSEHOLD_ID.to_string())
}

fn validate_kind(kind: &str) -> Result<(), AccountsError> {
    if ACCOUNT_KINDS.contains(&kind) {
        Ok(())
    } else {
        Err(AccountsError::InvalidKind(kind.to_string()))
    }
}

pub async fn add(
    pool: &SqlitePool,
    name: &str,
    kind: &str,
    currency: &str,
    initial_balance: f64,
) -> Result<AccountRow, AccountsError> {
    validate_kind(kind)?;
    let id = uuid::Uuid::new_v4().to_string();
    let initial = money::round_amount(initial_balance, currency);
    sqlx::query(
        "INSERT INTO accounts (id, household_id, name, type, currency, initial_balance, is_archived) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
    )
    .bind(&id)
    .bind(HOUSEHOLD_ID)
    .bind(name)
    .bind(kind)
    .bind(currency)
    .bind(initial)
    .execute(pool)
    .await?;
    get(pool, &id).await
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<AccountRow, AccountsError> {
    sqlx::query_as::<_, AccountRow>(
        "SELECT id, name, type AS kind, currency, initial_balance, is_archived FROM accounts WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AccountsError::UnknownAccount(id.to_string()))
}

pub async fn list(
    pool: &SqlitePool,
    include_archived: bool,
) -> Result<Vec<AccountRow>, AccountsError> {
    let rows = if include_archived {
        sqlx::query_as::<_, AccountRow>(
            "SELECT id, name, type AS kind, currency, initial_balance, is_archived FROM accounts ORDER BY name",
        )
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as::<_, AccountRow>(
            "SELECT id, name, type AS kind, currency, initial_balance, is_archived FROM accounts WHERE is_archived = 0 ORDER BY name",
        )
        .fetch_all(pool)
        .await?
    };
    Ok(rows)
}

pub async fn update(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    kind: &str,
    currency: &str,
    initial_balance: f64,
    is_archived: bool,
) -> Result<(), AccountsError> {
    validate_kind(kind)?;
    let current = get(pool, id).await?;
    if current.currency != currency {
        let used: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM transactions WHERE account_id = ?1")
                .bind(id)
                .fetch_one(pool)
                .await?;
        if used > 0 {
            return Err(AccountsError::CurrencyInUse);
        }
    }
    sqlx::query(
        "UPDATE accounts SET name = ?1, type = ?2, currency = ?3, initial_balance = ?4, is_archived = ?5 WHERE id = ?6",
    )
    .bind(name)
    .bind(kind)
    .bind(currency)
    .bind(money::round_amount(initial_balance, currency))
    .bind(is_archived)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_archived(
    pool: &SqlitePool,
    id: &str,
    archived: bool,
) -> Result<(), AccountsError> {
    get(pool, id).await?;
    sqlx::query("UPDATE accounts SET is_archived = ?1 WHERE id = ?2")
        .bind(archived)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountWithBalance {
    #[serde(flatten)]
    pub account: AccountRow,
    pub balance: f64,
}

/// Список счетов с текущими балансами (контракт accounts_list GUI/CLI).
pub async fn list_with_balances(
    pool: &SqlitePool,
    include_archived: bool,
) -> Result<Vec<AccountWithBalance>, AccountsError> {
    let accounts = list(pool, include_archived).await?;
    let mut out = Vec::with_capacity(accounts.len());
    for account in accounts {
        let balance = balance(pool, &account.id).await?;
        out.push(AccountWithBalance { account, balance });
    }
    Ok(out)
}

/// Баланс счёта в его валюте: initial + income - expense ± transfer (signed).
pub async fn balance(pool: &SqlitePool, account_id: &str) -> Result<f64, AccountsError> {
    let account = get(pool, account_id).await?;
    let sum: Option<f64> = sqlx::query_scalar(
        "SELECT SUM(CASE type WHEN 'income' THEN amount WHEN 'expense' THEN -amount ELSE amount END) FROM transactions WHERE account_id = ?1",
    )
    .bind(account_id)
    .fetch_one(pool)
    .await?;
    Ok(money::round_amount(
        account.initial_balance + sum.unwrap_or(0.0),
        &account.currency,
    ))
}

/// Общий баланс и балансы счетов в базовой валюте по курсу НА ДАТУ (FR-ACC-02, FR-CUR-03).
/// Архивные счета в общий баланс не включаются.
pub async fn balances(
    pool: &SqlitePool,
    base: &str,
    date: chrono::NaiveDate,
) -> Result<Balances, AccountsError> {
    let accounts = list(pool, false).await?;
    let mut rows = Vec::with_capacity(accounts.len());
    let mut base_values = Vec::with_capacity(accounts.len());
    for account in accounts {
        let bal = balance(pool, &account.id).await?;
        let rate = rates::rate_on(pool, base, &account.currency, date).await?;
        let bal_base = money::convert(bal, rate, base);
        base_values.push(bal_base);
        rows.push(AccountBalance {
            account_id: account.id,
            name: account.name,
            currency: account.currency,
            balance: bal,
            balance_base: bal_base,
        });
    }
    Ok(Balances {
        base_currency: base.to_string(),
        total_base: money::round_sum(&base_values, base),
        accounts: rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn seed(pool: &SqlitePool) -> String {
        ensure_household(pool, "RUB").await.unwrap();
        let acc = add(pool, "Наличные", "cash", "RUB", 1000.0).await.unwrap();
        acc.id
    }

    #[tokio::test]
    async fn crud_and_archive() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        let id = seed(&pool).await;
        update(&pool, &id, "Кошелёк", "cash", "RUB", 500.0, false)
            .await
            .unwrap();
        let acc = get(&pool, &id).await.unwrap();
        assert_eq!(acc.name, "Кошелёк");
        assert_eq!(acc.initial_balance, 500.0);
        set_archived(&pool, &id, true).await.unwrap();
        assert_eq!(list(&pool, false).await.unwrap().len(), 0);
        assert_eq!(list(&pool, true).await.unwrap().len(), 1);
        pool.close().await;
    }

    #[tokio::test]
    async fn invalid_kind_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        ensure_household(&pool, "RUB").await.unwrap();
        assert!(matches!(
            add(&pool, "X", "crypto", "RUB", 0.0).await,
            Err(AccountsError::InvalidKind(_))
        ));
        pool.close().await;
    }

    #[tokio::test]
    async fn balance_sums_signed_transfers() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        let id = seed(&pool).await;
        for (kind, amount) in [("income", 200.0), ("expense", 50.0), ("transfer", -100.0)] {
            sqlx::query(
                "INSERT INTO transactions (id, household_id, account_id, type, amount, currency, date, created_at) VALUES (?1, ?2, ?3, ?4, ?5, 'RUB', '2026-12-01', '2026-12-01T00:00:00Z')",
            )
            .bind(uuid::Uuid::new_v4().to_string())
            .bind(HOUSEHOLD_ID)
            .bind(&id)
            .bind(kind)
            .bind(amount)
            .execute(&pool)
            .await
            .unwrap();
        }
        assert_eq!(balance(&pool, &id).await.unwrap(), 1050.0);
        pool.close().await;
    }
}
