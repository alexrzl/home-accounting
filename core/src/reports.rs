//! Отчёты (FR-RPT-01..03): метрики периода, расходы по категориям/счетам,
//! динамика баланса; конвертация в базовую валюту по курсу на дату транзакции.

use crate::money;
use crate::rates;
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::HashMap;

#[derive(Debug, thiserror::Error)]
pub enum ReportsError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Rates(#[from] rates::RatesError),
    #[error("invalid report period: {0}")]
    InvalidPeriod(String),
    #[error("unknown account: {0}")]
    UnknownAccount(String),
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ReportFilter {
    pub from: Option<String>,
    pub to: Option<String>,
    pub account_id: Option<String>,
    pub category_id: Option<String>,
    pub tag_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CategoryTotal {
    pub category_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub total: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountTotal {
    pub account_id: String,
    pub name: String,
    pub currency: String,
    pub income: f64,
    pub expense: f64,
    pub net: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DailyPoint {
    pub date: String,
    pub income: f64,
    pub expense: f64,
    pub balance: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportSummary {
    pub from: String,
    pub to: String,
    pub base_currency: String,
    pub income: f64,
    pub expense: f64,
    pub net: f64,
    pub by_category: Vec<CategoryTotal>,
    pub by_account: Vec<AccountTotal>,
    pub daily: Vec<DailyPoint>,
}

#[derive(Debug, Clone)]
struct ReportTxn {
    id: String,
    account_id: String,
    account_name: String,
    account_currency: String,
    category_id: Option<String>,
    category_name: Option<String>,
    kind: String,
    amount: f64,
    fx_rate: Option<f64>,
}

fn base_amount(txn: &ReportTxn, base: &str) -> f64 {
    money::round_amount(txn.amount * txn.fx_rate.unwrap_or(1.0), base)
}

pub async fn summary(
    pool: &SqlitePool,
    base: &str,
    filter: &ReportFilter,
) -> Result<ReportSummary, ReportsError> {
    let today = chrono::Local::now().date_naive();
    let from = match filter.from.as_deref() {
        Some(raw) => rates::parse_date(raw)?,
        None => NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today),
    };
    let to = match filter.to.as_deref() {
        Some(raw) => rates::parse_date(raw)?,
        None => today,
    };
    if to < from {
        return Err(ReportsError::InvalidPeriod(format!(
            "from {from} is after to {to}"
        )));
    }
    if filter.account_id.is_some() {
        let exists: Option<String> = sqlx::query_scalar("SELECT id FROM accounts WHERE id = ?1")
            .bind(filter.account_id.as_deref())
            .fetch_optional(pool)
            .await?;
        if exists.is_none() {
            return Err(ReportsError::UnknownAccount(
                filter.account_id.clone().unwrap_or_default(),
            ));
        }
    }

    let mut txns = load_transactions(pool, from, to, filter.account_id.as_deref()).await?;
    let category_ids = match filter.category_id.as_deref() {
        Some(root) => Some(category_subtree(pool, root).await?),
        None => None,
    };
    let tag_txns: Option<Vec<String>> = match filter.tag_id.as_deref() {
        Some(tag_id) => Some(
            sqlx::query_scalar("SELECT transaction_id FROM transaction_tags WHERE tag_id = ?1")
                .bind(tag_id)
                .fetch_all(pool)
                .await?,
        ),
        None => None,
    };
    if let Some(ids) = &category_ids {
        txns.retain(|txn| {
            txn.category_id
                .as_ref()
                .is_some_and(|category| ids.contains(category))
        });
    }
    if let Some(ids) = &tag_txns {
        txns.retain(|txn| ids.contains(&txn.id));
    }

    let mut income = 0.0f64;
    let mut expense = 0.0f64;
    let mut by_category: HashMap<String, CategoryTotal> = HashMap::new();
    let mut by_account: HashMap<String, AccountTotal> = HashMap::new();
    for txn in &txns {
        let amount = base_amount(txn, base);
        let account = by_account
            .entry(txn.account_id.clone())
            .or_insert_with(|| AccountTotal {
                account_id: txn.account_id.clone(),
                name: txn.account_name.clone(),
                currency: txn.account_currency.clone(),
                income: 0.0,
                expense: 0.0,
                net: 0.0,
            });
        match txn.kind.as_str() {
            "income" => {
                income += amount;
                account.income += amount;
                account.net += amount;
            }
            "expense" => {
                expense += amount;
                account.expense += amount;
                account.net -= amount;
            }
            _ => {}
        }
        if txn.kind == "income" || txn.kind == "expense" {
            let key = format!(
                "{}|{}",
                txn.category_id.clone().unwrap_or_default(),
                txn.kind
            );
            let entry = by_category.entry(key).or_insert_with(|| CategoryTotal {
                category_id: txn.category_id.clone(),
                name: txn
                    .category_name
                    .clone()
                    .unwrap_or_else(|| "Без категории".to_string()),
                kind: txn.kind.clone(),
                total: 0.0,
            });
            entry.total += amount;
        }
    }
    let mut by_category: Vec<CategoryTotal> = by_category.into_values().collect();
    by_category.sort_by(|a, b| {
        b.total
            .partial_cmp(&a.total)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for row in &mut by_category {
        row.total = money::round_amount(row.total, base);
    }
    let mut by_account: Vec<AccountTotal> = by_account.into_values().collect();
    by_account.sort_by(|a, b| a.name.cmp(&b.name));
    for row in &mut by_account {
        row.income = money::round_amount(row.income, base);
        row.expense = money::round_amount(row.expense, base);
        row.net = money::round_amount(row.net, base);
    }

    let daily = daily_series(pool, base, from, to, filter.account_id.as_deref()).await?;
    Ok(ReportSummary {
        from: from.to_string(),
        to: to.to_string(),
        base_currency: base.to_string(),
        income: money::round_amount(income, base),
        expense: money::round_amount(expense, base),
        net: money::round_amount(income - expense, base),
        by_category,
        by_account,
        daily,
    })
}

async fn load_transactions(
    pool: &SqlitePool,
    from: NaiveDate,
    to: NaiveDate,
    account_id: Option<&str>,
) -> Result<Vec<ReportTxn>, sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct RawReportTxn {
        id: String,
        account_id: String,
        account_name: String,
        account_currency: String,
        category_id: Option<String>,
        category_name: Option<String>,
        kind: String,
        amount: f64,
        fx_rate: Option<f64>,
    }
    let rows: Vec<RawReportTxn> = match account_id {
        Some(account_id) => {
            sqlx::query_as(
                "SELECT t.id, t.account_id, a.name AS account_name, a.currency AS account_currency, t.category_id, c.name AS category_name, t.type AS kind, t.amount, t.fx_rate FROM transactions t JOIN accounts a ON a.id = t.account_id LEFT JOIN categories c ON c.id = t.category_id WHERE t.date BETWEEN ?1 AND ?2 AND t.account_id = ?3 ORDER BY t.date, t.id",
            )
            .bind(from.to_string())
            .bind(to.to_string())
            .bind(account_id)
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query_as(
                "SELECT t.id, t.account_id, a.name AS account_name, a.currency AS account_currency, t.category_id, c.name AS category_name, t.type AS kind, t.amount, t.fx_rate FROM transactions t JOIN accounts a ON a.id = t.account_id LEFT JOIN categories c ON c.id = t.category_id WHERE t.date BETWEEN ?1 AND ?2 ORDER BY t.date, t.id",
            )
            .bind(from.to_string())
            .bind(to.to_string())
            .fetch_all(pool)
            .await?
        }
    };
    Ok(rows
        .into_iter()
        .map(|row| ReportTxn {
            id: row.id,
            account_id: row.account_id,
            account_name: row.account_name,
            account_currency: row.account_currency,
            category_id: row.category_id,
            category_name: row.category_name,
            kind: row.kind,
            amount: row.amount,
            fx_rate: row.fx_rate,
        })
        .collect())
}

async fn category_subtree(pool: &SqlitePool, root: &str) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "WITH RECURSIVE tree(id) AS (SELECT ?1 UNION ALL SELECT c.id FROM categories c JOIN tree t ON c.parent_id = t.id) SELECT id FROM tree",
    )
    .bind(root)
    .fetch_all(pool)
    .await
}

/// Динамика баланса: начальный остаток на `from` (initial + операции до from,
/// курс на дату операции) и ежедневный кумулятив с учётом переводов.
/// Фильтры категории/тега на график баланса не влияют (это поток, не остаток).
async fn daily_series(
    pool: &SqlitePool,
    base: &str,
    from: NaiveDate,
    to: NaiveDate,
    account_id: Option<&str>,
) -> Result<Vec<DailyPoint>, ReportsError> {
    let accounts: Vec<(String, f64, String)> = match account_id {
        Some(account_id) => {
            sqlx::query_as("SELECT id, initial_balance, currency FROM accounts WHERE id = ?1")
                .bind(account_id)
                .fetch_all(pool)
                .await?
        }
        None => {
            sqlx::query_as("SELECT id, initial_balance, currency FROM accounts")
                .fetch_all(pool)
                .await?
        }
    };
    let mut opening = 0.0f64;
    for (_, initial, currency) in &accounts {
        let rate = rates::rate_on(pool, base, currency, from).await?;
        opening += money::convert(*initial, rate, base);
    }
    let before: Vec<(f64, Option<f64>)> = match account_id {
        Some(account_id) => {
            sqlx::query_as(
                "SELECT CASE type WHEN 'expense' THEN -amount ELSE amount END, fx_rate FROM transactions WHERE date < ?1 AND account_id = ?2",
            )
            .bind(from.to_string())
            .bind(account_id)
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query_as(
                "SELECT CASE type WHEN 'expense' THEN -amount ELSE amount END, fx_rate FROM transactions WHERE date < ?1",
            )
            .bind(from.to_string())
            .fetch_all(pool)
            .await?
        }
    };
    for (amount, rate) in before {
        opening += money::round_amount(amount * rate.unwrap_or(1.0), base);
    }
    opening = money::round_amount(opening, base);

    let rows: Vec<(String, String, f64, Option<f64>)> = match account_id {
        Some(account_id) => {
            sqlx::query_as(
                "SELECT date, type, amount, fx_rate FROM transactions WHERE date BETWEEN ?1 AND ?2 AND account_id = ?3 ORDER BY date",
            )
            .bind(from.to_string())
            .bind(to.to_string())
            .bind(account_id)
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query_as(
                "SELECT date, type, amount, fx_rate FROM transactions WHERE date BETWEEN ?1 AND ?2 ORDER BY date",
            )
            .bind(from.to_string())
            .bind(to.to_string())
            .fetch_all(pool)
            .await?
        }
    };
    let mut flows: HashMap<String, (f64, f64, f64)> = HashMap::new();
    for (date, kind, amount, rate) in rows {
        let value = money::round_amount(amount * rate.unwrap_or(1.0), base);
        let entry = flows.entry(date).or_insert((0.0, 0.0, 0.0));
        match kind.as_str() {
            "income" => {
                entry.0 += value;
                entry.2 += value;
            }
            "expense" => {
                entry.1 += value;
                entry.2 -= value;
            }
            _ => entry.2 += value,
        }
    }
    let mut points = Vec::new();
    let mut balance = opening;
    let mut cursor = from;
    while cursor <= to {
        let key = cursor.to_string();
        let (income, expense, delta) = flows.get(&key).copied().unwrap_or((0.0, 0.0, 0.0));
        balance = money::round_amount(balance + delta, base);
        points.push(DailyPoint {
            date: key,
            income: money::round_amount(income, base),
            expense: money::round_amount(expense, base),
            balance,
        });
        cursor += Duration::days(1);
    }
    Ok(points)
}

// chrono::Datelike импортирован выше для месяца по умолчанию.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transactions::{self, NewTxn};

    async fn setup() -> (tempfile::TempDir, SqlitePool, String, String, String) {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        crate::accounts::ensure_household(&pool, "RUB")
            .await
            .unwrap();
        let account = crate::accounts::add(&pool, "Наличные", "cash", "RUB", 1000.0)
            .await
            .unwrap();
        let food = crate::categories::add(&pool, "Продукты", "expense", None, None)
            .await
            .unwrap();
        let salary = crate::categories::add(&pool, "Зарплата", "income", None, None)
            .await
            .unwrap();
        (dir, pool, account.id, food.id, salary.id)
    }

    async fn add_txn(
        pool: &SqlitePool,
        account: &str,
        kind: &str,
        category: &str,
        amount: f64,
        date: &str,
    ) -> String {
        transactions::add(
            pool,
            "RUB",
            &NewTxn {
                account_id: account.to_string(),
                kind: kind.to_string(),
                amount,
                currency: "RUB".to_string(),
                date: date.to_string(),
                category_id: Some(category.to_string()),
                payee_id: None,
                comment: None,
                tag_ids: vec![],
            },
        )
        .await
        .unwrap()
        .id
    }

    #[tokio::test]
    async fn summary_totals_categories_and_daily_balance() {
        let (_dir, pool, account, food, salary) = setup().await;
        add_txn(&pool, &account, "income", &salary, 5000.0, "2026-12-01").await;
        add_txn(&pool, &account, "expense", &food, 300.0, "2026-12-02").await;
        add_txn(&pool, &account, "expense", &food, 200.0, "2026-12-03").await;
        add_txn(&pool, &account, "expense", &food, 999.0, "2027-01-02").await;

        let summary = summary(
            &pool,
            "RUB",
            &ReportFilter {
                from: Some("2026-12-01".to_string()),
                to: Some("2026-12-31".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(summary.income, 5000.0);
        assert_eq!(summary.expense, 500.0);
        assert_eq!(summary.net, 4500.0);
        let food_total = summary
            .by_category
            .iter()
            .find(|row| row.kind == "expense")
            .unwrap();
        assert_eq!(food_total.total, 500.0);
        assert_eq!(summary.daily.len(), 31);
        assert_eq!(summary.daily[0].date, "2026-12-01");
        assert_eq!(summary.daily[0].balance, 6000.0);
        assert_eq!(summary.daily[1].balance, 5700.0);
        assert_eq!(summary.daily.last().unwrap().balance, 5500.0);
        pool.close().await;
    }

    #[tokio::test]
    async fn filters_by_tag_and_category_subtree() {
        let (_dir, pool, account, food, salary) = setup().await;
        let dairy = crate::categories::add(&pool, "Молочка", "expense", Some(&food), None)
            .await
            .unwrap();
        let tag = crate::tags::add(&pool, "еда").await.unwrap();
        let txn = transactions::add(
            &pool,
            "RUB",
            &NewTxn {
                account_id: account.clone(),
                kind: "expense".to_string(),
                amount: 100.0,
                currency: "RUB".to_string(),
                date: "2026-12-05".to_string(),
                category_id: Some(dairy.id.clone()),
                payee_id: None,
                comment: None,
                tag_ids: vec![tag.id.clone()],
            },
        )
        .await
        .unwrap()
        .id;
        add_txn(&pool, &account, "income", &salary, 1000.0, "2026-12-05").await;

        let by_category = summary(
            &pool,
            "RUB",
            &ReportFilter {
                from: Some("2026-12-01".to_string()),
                to: Some("2026-12-31".to_string()),
                category_id: Some(food.clone()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(by_category.expense, 100.0);
        assert_eq!(by_category.income, 0.0);

        let by_tag = summary(
            &pool,
            "RUB",
            &ReportFilter {
                from: Some("2026-12-01".to_string()),
                to: Some("2026-12-31".to_string()),
                tag_id: Some(tag.id),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(by_tag.expense, 100.0);
        assert_eq!(by_tag.by_account.len(), 1);
        assert_eq!(by_tag.by_account[0].account_id, account);
        let _ = txn;
        pool.close().await;
    }

    #[tokio::test]
    async fn invalid_period_and_account_are_rejected() {
        let (_dir, pool, _account, _food, _salary) = setup().await;
        assert!(matches!(
            summary(
                &pool,
                "RUB",
                &ReportFilter {
                    from: Some("2026-12-31".to_string()),
                    to: Some("2026-12-01".to_string()),
                    ..Default::default()
                }
            )
            .await,
            Err(ReportsError::InvalidPeriod(_))
        ));
        assert!(matches!(
            summary(
                &pool,
                "RUB",
                &ReportFilter {
                    account_id: Some("missing".to_string()),
                    ..Default::default()
                }
            )
            .await,
            Err(ReportsError::UnknownAccount(_))
        ));
        pool.close().await;
    }
}
