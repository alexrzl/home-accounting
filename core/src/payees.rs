//! Продавцы (FR-PAY-01): справочник payees, нормализация имен.

use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Debug, thiserror::Error)]
pub enum PayeesError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("unknown payee: {0}")]
    UnknownPayee(String),
    #[error("payee is used by transactions")]
    InUse,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct PayeeRow {
    pub id: String,
    pub name: String,
    pub name_normalized: String,
    pub inn: Option<String>,
}

/// Нормализация (FR-MAT-03): lowercase, убрать кавычки и орг-формы, схлопнуть пробелы.
pub fn normalize_name(name: &str) -> String {
    let lowered = name.to_lowercase();
    let cleaned: String = lowered
        .chars()
        .filter(|c| !matches!(c, '"' | '\'' | '«' | '»' | '“' | '”'))
        .collect();
    let mut words: Vec<&str> = Vec::new();
    for word in cleaned.split_whitespace() {
        if matches!(word, "ооо" | "ип" | "зао" | "ао" | "пао" | "оао" | "нпо") {
            continue;
        }
        words.push(word);
    }
    words.join(" ")
}

pub async fn add(
    pool: &SqlitePool,
    name: &str,
    inn: Option<&str>,
) -> Result<PayeeRow, PayeesError> {
    let id = uuid::Uuid::new_v4().to_string();
    let normalized = normalize_name(name);
    sqlx::query(
        "INSERT INTO payees (id, household_id, name, name_normalized, inn) VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&id)
    .bind(crate::accounts::HOUSEHOLD_ID)
    .bind(name)
    .bind(&normalized)
    .bind(inn)
    .execute(pool)
    .await?;
    get(pool, &id).await
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<PayeeRow, PayeesError> {
    sqlx::query_as::<_, PayeeRow>("SELECT id, name, name_normalized, inn FROM payees WHERE id = ?1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| PayeesError::UnknownPayee(id.to_string()))
}

pub async fn update(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    inn: Option<&str>,
) -> Result<(), PayeesError> {
    get(pool, id).await?;
    sqlx::query("UPDATE payees SET name = ?1, name_normalized = ?2, inn = ?3 WHERE id = ?4")
        .bind(name)
        .bind(normalize_name(name))
        .bind(inn)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), PayeesError> {
    get(pool, id).await?;
    let used: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions WHERE payee_id = ?1")
        .bind(id)
        .fetch_one(pool)
        .await?;
    if used > 0 {
        return Err(PayeesError::InUse);
    }
    sqlx::query("DELETE FROM payees WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<PayeeRow>, PayeesError> {
    Ok(sqlx::query_as::<_, PayeeRow>(
        "SELECT id, name, name_normalized, inn FROM payees ORDER BY name_normalized",
    )
    .fetch_all(pool)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_strips_org_forms_and_quotes() {
        assert_eq!(normalize_name("ООО «Магнит»"), "магнит");
        assert_eq!(normalize_name("ИП  Иванов   И.И."), "иванов и.и.");
        assert_eq!(normalize_name("ПАО \"Сбербанк\""), "сбербанк");
    }

    #[tokio::test]
    async fn crud_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        crate::accounts::ensure_household(&pool, "RUB")
            .await
            .unwrap();
        let p = add(&pool, "ООО «Магнит»", Some("7700000000"))
            .await
            .unwrap();
        assert_eq!(p.name_normalized, "магнит");
        update(&pool, &p.id, "Магнит", None).await.unwrap();
        assert_eq!(get(&pool, &p.id).await.unwrap().name_normalized, "магнит");
        delete(&pool, &p.id).await.unwrap();
        pool.close().await;
    }
}
