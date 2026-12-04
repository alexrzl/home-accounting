//! Категории (FR-CAT-01): иерархия parent_id, тип income/expense, цвет.

use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Debug, thiserror::Error)]
pub enum CategoriesError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("unknown category: {0}")]
    UnknownCategory(String),
    #[error("invalid category kind: {0}")]
    InvalidKind(String),
    #[error("parent must exist and have same kind")]
    InvalidParent,
    #[error("category cycle detected")]
    Cycle,
    #[error("category has children")]
    HasChildren,
    #[error("category is used by transactions or rules")]
    InUse,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct CategoryRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub parent_id: Option<String>,
    pub color: Option<String>,
}

fn validate_kind(kind: &str) -> Result<(), CategoriesError> {
    if kind == "income" || kind == "expense" {
        Ok(())
    } else {
        Err(CategoriesError::InvalidKind(kind.to_string()))
    }
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<CategoryRow, CategoriesError> {
    sqlx::query_as::<_, CategoryRow>(
        "SELECT id, name, type AS kind, parent_id, color FROM categories WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| CategoriesError::UnknownCategory(id.to_string()))
}

async fn validate_parent(
    pool: &SqlitePool,
    self_id: Option<&str>,
    parent_id: Option<&str>,
    kind: &str,
) -> Result<(), CategoriesError> {
    let Some(parent_id) = parent_id else {
        return Ok(());
    };
    if Some(parent_id) == self_id {
        return Err(CategoriesError::Cycle);
    }
    let parent = get(pool, parent_id).await?;
    if parent.kind != kind {
        return Err(CategoriesError::InvalidParent);
    }
    let mut cursor = parent.parent_id;
    let mut depth = 0;
    while let Some(id) = cursor {
        if Some(id.as_str()) == self_id || depth > 64 {
            return Err(CategoriesError::Cycle);
        }
        depth += 1;
        cursor = get(pool, &id).await?.parent_id;
    }
    Ok(())
}

pub async fn add(
    pool: &SqlitePool,
    name: &str,
    kind: &str,
    parent_id: Option<&str>,
    color: Option<&str>,
) -> Result<CategoryRow, CategoriesError> {
    validate_kind(kind)?;
    validate_parent(pool, None, parent_id, kind).await?;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO categories (id, household_id, name, type, parent_id, color) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(&id)
    .bind(crate::accounts::HOUSEHOLD_ID)
    .bind(name)
    .bind(kind)
    .bind(parent_id)
    .bind(color)
    .execute(pool)
    .await?;
    get(pool, &id).await
}

pub async fn update(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    kind: &str,
    parent_id: Option<&str>,
    color: Option<&str>,
) -> Result<(), CategoriesError> {
    validate_kind(kind)?;
    let current = get(pool, id).await?;
    if current.kind != kind {
        let children: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM categories WHERE parent_id = ?1")
                .bind(id)
                .fetch_one(pool)
                .await?;
        if children > 0 {
            return Err(CategoriesError::HasChildren);
        }
        let used: i64 = sqlx::query_scalar(
            "SELECT (SELECT COUNT(*) FROM transactions WHERE category_id = ?1) + (SELECT COUNT(*) FROM receipt_items WHERE category_id = ?1) + (SELECT COUNT(*) FROM matching_rules WHERE category_id = ?1) + (SELECT COUNT(*) FROM budgets WHERE category_id = ?1)",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;
        if used > 0 {
            return Err(CategoriesError::InUse);
        }
    }
    validate_parent(pool, Some(id), parent_id, kind).await?;
    sqlx::query(
        "UPDATE categories SET name = ?1, type = ?2, parent_id = ?3, color = ?4 WHERE id = ?5",
    )
    .bind(name)
    .bind(kind)
    .bind(parent_id)
    .bind(color)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), CategoriesError> {
    get(pool, id).await?;
    let children: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories WHERE parent_id = ?1")
        .bind(id)
        .fetch_one(pool)
        .await?;
    if children > 0 {
        return Err(CategoriesError::HasChildren);
    }
    let used: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM transactions WHERE category_id = ?1) + (SELECT COUNT(*) FROM receipt_items WHERE category_id = ?1) + (SELECT COUNT(*) FROM matching_rules WHERE category_id = ?1) + (SELECT COUNT(*) FROM budgets WHERE category_id = ?1)",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;
    if used > 0 {
        return Err(CategoriesError::InUse);
    }
    sqlx::query("DELETE FROM categories WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<CategoryRow>, CategoriesError> {
    Ok(sqlx::query_as::<_, CategoryRow>(
        "SELECT id, name, type AS kind, parent_id, color FROM categories ORDER BY type, name",
    )
    .fetch_all(pool)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hierarchy_and_cycle_guard() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        crate::accounts::ensure_household(&pool, "RUB")
            .await
            .unwrap();
        let root = add(&pool, "Продукты", "expense", None, None).await.unwrap();
        let child = add(&pool, "Молочка", "expense", Some(&root.id), None)
            .await
            .unwrap();
        assert!(matches!(
            update(
                &pool,
                &root.id,
                "Продукты",
                "expense",
                Some(&child.id),
                None
            )
            .await,
            Err(CategoriesError::Cycle)
        ));
        assert!(matches!(
            add(&pool, "X", "income", Some(&root.id), None).await,
            Err(CategoriesError::InvalidParent)
        ));
        assert!(matches!(
            delete(&pool, &root.id).await,
            Err(CategoriesError::HasChildren)
        ));
        delete(&pool, &child.id).await.unwrap();
        delete(&pool, &root.id).await.unwrap();
        pool.close().await;
    }
}
