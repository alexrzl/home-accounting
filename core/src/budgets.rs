//! Бюджеты (FR-BUD-01/02): месячные лимиты по категориям и общий лимит,
//! прогресс 80%/100%, мультивалютность по курсу на дату транзакции.

use crate::categories;
use crate::money;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

#[derive(Debug, thiserror::Error)]
pub enum BudgetsError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Categories(#[from] categories::CategoriesError),
    #[error("invalid budget period: {0} (expected YYYY-MM)")]
    InvalidPeriod(String),
    #[error("budget limit must be finite and positive")]
    InvalidAmount,
    #[error("budget category must be an expense category")]
    CategoryKind,
    #[error("unknown budget: {0}")]
    UnknownBudget(String),
    #[error("budget for this category and period already exists")]
    Duplicate,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct BudgetRow {
    pub id: String,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub limit_amount: f64,
    pub period: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BudgetInput {
    pub category_id: Option<String>,
    pub limit_amount: f64,
    pub period: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BudgetProgress {
    pub budget: BudgetRow,
    pub spent: f64,
    pub remaining: f64,
    pub percent: f64,
    /// `None` | `"80"` | `"100"` — для предупреждений UI (FR-BUD-02).
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BudgetsOverview {
    pub base_currency: String,
    pub period: String,
    pub total_limit: f64,
    pub total_spent: f64,
    pub budgets: Vec<BudgetProgress>,
}

/// Проверка `YYYY-MM` и границы месяца (включительно).
pub fn period_bounds(period: &str) -> Result<(NaiveDate, NaiveDate), BudgetsError> {
    if period.len() != 7 || period.as_bytes().get(4) != Some(&b'-') {
        return Err(BudgetsError::InvalidPeriod(period.to_string()));
    }
    let year: i32 = period[..4]
        .parse()
        .map_err(|_| BudgetsError::InvalidPeriod(period.to_string()))?;
    let month: u32 = period[5..]
        .parse()
        .map_err(|_| BudgetsError::InvalidPeriod(period.to_string()))?;
    if !(1..=12).contains(&month) {
        return Err(BudgetsError::InvalidPeriod(period.to_string()));
    }
    let from = NaiveDate::from_ymd_opt(year, month, 1)
        .ok_or_else(|| BudgetsError::InvalidPeriod(period.to_string()))?;
    let to = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .and_then(|date| date.pred_opt())
    .ok_or_else(|| BudgetsError::InvalidPeriod(period.to_string()))?;
    Ok((from, to))
}

/// Период текущей даты в формате `YYYY-MM` (локальный день пользователя).
pub fn current_period() -> String {
    let today = chrono::Local::now().date_naive();
    format!("{:04}-{:02}", today.year(), today.month())
}

const SELECT_BUDGET: &str = "SELECT b.id, b.category_id, c.name AS category_name, b.limit_amount, b.period, b.created_at, b.updated_at FROM budgets b LEFT JOIN categories c ON c.id = b.category_id";

pub async fn list(pool: &SqlitePool, period: Option<&str>) -> Result<Vec<BudgetRow>, BudgetsError> {
    match period {
        Some(period) => {
            period_bounds(period)?;
            Ok(sqlx::query_as::<_, BudgetRow>(&format!(
                "{SELECT_BUDGET} WHERE b.period = ?1 ORDER BY b.category_id IS NULL DESC, c.name"
            ))
            .bind(period)
            .fetch_all(pool)
            .await?)
        }
        None => Ok(sqlx::query_as::<_, BudgetRow>(&format!(
            "{SELECT_BUDGET} ORDER BY b.period DESC, b.category_id IS NULL DESC, c.name"
        ))
        .fetch_all(pool)
        .await?),
    }
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<BudgetRow, BudgetsError> {
    sqlx::query_as::<_, BudgetRow>(&format!("{SELECT_BUDGET} WHERE b.id = ?1"))
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| BudgetsError::UnknownBudget(id.to_string()))
}

pub async fn add(
    pool: &SqlitePool,
    base: &str,
    input: &BudgetInput,
) -> Result<BudgetRow, BudgetsError> {
    validate_input(pool, input).await?;
    let amount = money::round_amount(input.limit_amount, base);
    let id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    let inserted = sqlx::query(
        "INSERT INTO budgets (id, household_id, category_id, limit_amount, period, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
    )
    .bind(&id)
    .bind(crate::accounts::HOUSEHOLD_ID)
    .bind(&input.category_id)
    .bind(amount)
    .bind(&input.period)
    .bind(&now)
    .execute(pool)
    .await;
    match inserted {
        Ok(_) => get(pool, &id).await,
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => Err(BudgetsError::Duplicate),
        Err(error) => Err(error.into()),
    }
}

pub async fn update(
    pool: &SqlitePool,
    base: &str,
    id: &str,
    input: &BudgetInput,
) -> Result<BudgetRow, BudgetsError> {
    get(pool, id).await?;
    validate_input(pool, input).await?;
    let amount = money::round_amount(input.limit_amount, base);
    let now = chrono::Utc::now().to_rfc3339();
    let updated = sqlx::query(
        "UPDATE budgets SET category_id = ?1, limit_amount = ?2, period = ?3, updated_at = ?4 WHERE id = ?5",
    )
    .bind(&input.category_id)
    .bind(amount)
    .bind(&input.period)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await;
    match updated {
        Ok(_) => get(pool, id).await,
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => Err(BudgetsError::Duplicate),
        Err(error) => Err(error.into()),
    }
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), BudgetsError> {
    let deleted = sqlx::query("DELETE FROM budgets WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(BudgetsError::UnknownBudget(id.to_string()));
    }
    Ok(())
}

async fn validate_input(pool: &SqlitePool, input: &BudgetInput) -> Result<(), BudgetsError> {
    period_bounds(&input.period)?;
    if !input.limit_amount.is_finite() || input.limit_amount <= 0.0 {
        return Err(BudgetsError::InvalidAmount);
    }
    if let Some(category_id) = &input.category_id {
        let category = categories::get(pool, category_id).await?;
        if category.kind != "expense" {
            return Err(BudgetsError::CategoryKind);
        }
    }
    Ok(())
}

/// Лимиты периода + факт. Категория включает подкатегории; общий лимит —
/// все расходы периода в базовой валюте (курс на дату транзакции).
pub async fn overview(
    pool: &SqlitePool,
    base: &str,
    period: &str,
) -> Result<BudgetsOverview, BudgetsError> {
    let (from, to) = period_bounds(period)?;
    let budgets = list(pool, Some(period)).await?;
    let mut progress = Vec::with_capacity(budgets.len());
    let mut total_limit = 0.0;
    for budget in budgets {
        let spent = spent_for(pool, base, budget.category_id.as_deref(), from, to).await?;
        let percent = if budget.limit_amount > 0.0 {
            (spent / budget.limit_amount * 10_000.0).round() / 100.0
        } else {
            0.0
        };
        let warning = if percent >= 100.0 {
            Some("100".to_string())
        } else if percent >= 80.0 {
            Some("80".to_string())
        } else {
            None
        };
        total_limit += budget.limit_amount;
        progress.push(BudgetProgress {
            remaining: money::round_amount(budget.limit_amount - spent, base),
            spent,
            percent,
            warning,
            budget,
        });
    }
    // Общий факт считается один раз (сумма spent по бюджетам задвоила бы
    // общий лимит и категории). total_limit — сумма всех лимитов периода.
    let total_spent = spent_for(pool, base, None, from, to).await?;
    Ok(BudgetsOverview {
        base_currency: base.to_string(),
        period: period.to_string(),
        total_limit: money::round_amount(total_limit, base),
        total_spent,
        budgets: progress,
    })
}

async fn spent_for(
    pool: &SqlitePool,
    base: &str,
    category_id: Option<&str>,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<f64, BudgetsError> {
    let from = from.to_string();
    let to = to.to_string();
    let rows: Vec<(f64, Option<f64>)> = match category_id {
        Some(category_id) => {
            sqlx::query_as(
                "WITH RECURSIVE tree(id) AS (SELECT ?1 UNION ALL SELECT c.id FROM categories c JOIN tree t ON c.parent_id = t.id) SELECT t.amount, t.fx_rate FROM transactions t WHERE t.type = 'expense' AND t.category_id IN (SELECT id FROM tree) AND t.date BETWEEN ?2 AND ?3",
            )
            .bind(category_id)
            .bind(&from)
            .bind(&to)
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query_as(
                "SELECT amount, fx_rate FROM transactions WHERE type = 'expense' AND date BETWEEN ?1 AND ?2",
            )
            .bind(&from)
            .bind(&to)
            .fetch_all(pool)
            .await?
        }
    };
    let values: Vec<f64> = rows
        .iter()
        .map(|(amount, rate)| money::round_amount(amount * rate.unwrap_or(1.0), base))
        .collect();
    Ok(money::round_sum(&values, base))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transactions::{self, NewTxn};

    async fn setup() -> (tempfile::TempDir, SqlitePool, String, String) {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        crate::accounts::ensure_household(&pool, "RUB")
            .await
            .unwrap();
        let account = crate::accounts::add(&pool, "Наличные", "cash", "RUB", 10_000.0)
            .await
            .unwrap();
        let food = crate::categories::add(&pool, "Продукты", "expense", None, None)
            .await
            .unwrap();
        (dir, pool, account.id, food.id)
    }

    async fn expense(pool: &SqlitePool, account: &str, category: &str, amount: f64, date: &str) {
        let input = NewTxn {
            account_id: account.to_string(),
            kind: "expense".to_string(),
            amount,
            currency: "RUB".to_string(),
            date: date.to_string(),
            category_id: Some(category.to_string()),
            payee_id: None,
            comment: None,
            tag_ids: vec![],
        };
        transactions::add(pool, "RUB", &input).await.unwrap();
    }

    #[test]
    fn period_bounds_are_inclusive() {
        let (from, to) = period_bounds("2026-12").unwrap();
        assert_eq!(from.to_string(), "2026-12-01");
        assert_eq!(to.to_string(), "2026-12-31");
        assert!(period_bounds("2026-13").is_err());
        assert!(period_bounds("2026-1").is_err());
        assert!(period_bounds("nope").is_err());
    }

    #[tokio::test]
    async fn crud_and_duplicate_guard() {
        let (_dir, pool, _account, food) = setup().await;
        let input = BudgetInput {
            category_id: Some(food.clone()),
            limit_amount: 5000.0,
            period: "2026-12".to_string(),
        };
        let budget = add(&pool, "RUB", &input).await.unwrap();
        assert_eq!(budget.category_name.as_deref(), Some("Продукты"));
        assert!(matches!(
            add(&pool, "RUB", &input).await,
            Err(BudgetsError::Duplicate)
        ));
        update(
            &pool,
            "RUB",
            &budget.id,
            &BudgetInput {
                limit_amount: 7000.0,
                ..input
            },
        )
        .await
        .unwrap();
        assert_eq!(get(&pool, &budget.id).await.unwrap().limit_amount, 7000.0);
        delete(&pool, &budget.id).await.unwrap();
        assert!(matches!(
            get(&pool, &budget.id).await,
            Err(BudgetsError::UnknownBudget(_))
        ));
        pool.close().await;
    }

    #[tokio::test]
    async fn progress_includes_subcategories_and_overall() {
        let (_dir, pool, account, food) = setup().await;
        let dairy = crate::categories::add(&pool, "Молочка", "expense", Some(&food), None)
            .await
            .unwrap();
        add(
            &pool,
            "RUB",
            &BudgetInput {
                category_id: Some(food.clone()),
                limit_amount: 1000.0,
                period: "2026-12".to_string(),
            },
        )
        .await
        .unwrap();
        add(
            &pool,
            "RUB",
            &BudgetInput {
                category_id: None,
                limit_amount: 5000.0,
                period: "2026-12".to_string(),
            },
        )
        .await
        .unwrap();
        expense(&pool, &account, &dairy.id, 850.0, "2026-12-05").await;
        expense(&pool, &account, &food, 200.0, "2026-12-06").await;
        expense(&pool, &account, &food, 100.0, "2027-01-01").await;

        let overview = overview(&pool, "RUB", "2026-12").await.unwrap();
        assert_eq!(overview.total_limit, 6000.0);
        assert_eq!(overview.total_spent, 1050.0);
        let category = overview
            .budgets
            .iter()
            .find(|row| row.budget.category_id.is_some())
            .unwrap();
        assert_eq!(category.spent, 1050.0);
        assert_eq!(category.warning.as_deref(), Some("100"));
        let overall = overview
            .budgets
            .iter()
            .find(|row| row.budget.category_id.is_none())
            .unwrap();
        assert_eq!(overall.spent, 1050.0);
        assert_eq!(overall.warning, None);
        pool.close().await;
    }

    #[tokio::test]
    async fn foreign_currency_uses_rate_on_transaction_date() {
        let (_dir, pool, account, food) = setup().await;
        crate::rates::set_rate(
            &pool,
            "RUB",
            "USD",
            chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
            90.0,
        )
        .await
        .unwrap();
        let usd = crate::accounts::add(&pool, "USD", "bank", "USD", 0.0)
            .await
            .unwrap();
        transactions::add(
            &pool,
            "RUB",
            &NewTxn {
                account_id: usd.id.clone(),
                kind: "expense".to_string(),
                amount: 10.0,
                currency: "USD".to_string(),
                date: "2026-12-05".to_string(),
                category_id: Some(food.clone()),
                payee_id: None,
                comment: None,
                tag_ids: vec![],
            },
        )
        .await
        .unwrap();
        let overview = overview(&pool, "RUB", "2026-12").await.unwrap();
        let category = overview
            .budgets
            .iter()
            .find(|row| row.budget.category_id.is_some());
        assert!(category.is_none());
        assert_eq!(overview.total_spent, 900.0);
        let _ = account;
        pool.close().await;
    }
}
