//! Теги (FR-TAG-01): гибкие метки, кросс-категорийная аналитика.

use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Debug, thiserror::Error)]
pub enum TagsError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("unknown tag: {0}")]
    UnknownTag(String),
    #[error("tag already exists: {0}")]
    Duplicate(String),
    #[error("tag name must not be empty or contain ';'")]
    InvalidName,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct TagRow {
    pub id: String,
    pub name: String,
}

fn validate_name(name: &str) -> Result<(), TagsError> {
    if name.trim().is_empty() || name.contains(';') {
        return Err(TagsError::InvalidName);
    }
    Ok(())
}

pub async fn add(pool: &SqlitePool, name: &str) -> Result<TagRow, TagsError> {
    validate_name(name)?;
    let id = uuid::Uuid::new_v4().to_string();
    let inserted = sqlx::query("INSERT INTO tags (id, household_id, name) VALUES (?1, ?2, ?3)")
        .bind(&id)
        .bind(crate::accounts::HOUSEHOLD_ID)
        .bind(name)
        .execute(pool)
        .await;
    match inserted {
        Ok(_) => Ok(TagRow {
            id,
            name: name.to_string(),
        }),
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
            Err(TagsError::Duplicate(name.to_string()))
        }
        Err(e) => Err(e.into()),
    }
}

pub async fn update(pool: &SqlitePool, id: &str, name: &str) -> Result<TagRow, TagsError> {
    validate_name(name)?;
    let existing: Option<String> = sqlx::query_scalar("SELECT id FROM tags WHERE id = ?1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    if existing.is_none() {
        return Err(TagsError::UnknownTag(id.to_string()));
    }
    let updated = sqlx::query("UPDATE tags SET name = ?1 WHERE id = ?2")
        .bind(name)
        .bind(id)
        .execute(pool)
        .await;
    match updated {
        Ok(_) => Ok(TagRow {
            id: id.to_string(),
            name: name.to_string(),
        }),
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
            Err(TagsError::Duplicate(name.to_string()))
        }
        Err(e) => Err(e.into()),
    }
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), TagsError> {
    let found: Option<String> = sqlx::query_scalar("SELECT id FROM tags WHERE id = ?1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    if found.is_none() {
        return Err(TagsError::UnknownTag(id.to_string()));
    }
    // удаление тега снимает его с транзакций и правил (связи, не данные)
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM transaction_tags WHERE tag_id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM matching_rule_tags WHERE tag_id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM tags WHERE id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<TagRow>, TagsError> {
    Ok(
        sqlx::query_as::<_, TagRow>("SELECT id, name FROM tags ORDER BY name")
            .fetch_all(pool)
            .await?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn duplicate_rejected_and_delete_unlinks() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        crate::accounts::ensure_household(&pool, "RUB")
            .await
            .unwrap();
        let tag = add(&pool, "отпуск").await.unwrap();
        assert!(matches!(
            add(&pool, "отпуск").await,
            Err(TagsError::Duplicate(_))
        ));
        delete(&pool, &tag.id).await.unwrap();
        assert!(list(&pool).await.unwrap().is_empty());
        pool.close().await;
    }
}
