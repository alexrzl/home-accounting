//! Outbox PC → Android (FR-CLD-09, контракты §7.4/7.5): статусы батчей,
//! справочник категорий и правила матчинга. Запись best-effort и идемпотентна:
//! неизменившиеся файлы не перезаписываются (outbox_state/outbox_status).

use crate::cloud::{CloudProvider, CLOUD_ROOT};
use crate::import::sha256_hex;
use serde::Serialize;
use sqlx::SqlitePool;

pub const OUTBOX_DIR: &str = "outbox";
const STATUS_DIR: &str = "status";
const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum OutboxError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Cloud(#[from] crate::cloud::CloudError),
    #[error(transparent)]
    Categories(#[from] crate::categories::CategoriesError),
    #[error(transparent)]
    Matching(#[from] crate::matching::MatchError),
}

#[derive(Debug, Default, Serialize)]
pub struct OutboxReport {
    pub published: usize,
    pub skipped: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Serialize)]
struct StatusFile {
    schema_version: u32,
    batch_id: String,
    status: String,
    processed_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    items: Vec<StatusItem>,
}

#[derive(Debug, Serialize)]
struct StatusItem {
    client_tx_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    transaction_id: Option<String>,
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    receipt_id: Option<String>,
    kind: String,
}

fn path(parts: &[&str]) -> String {
    let mut path = String::from(CLOUD_ROOT);
    path.push('/');
    path.push_str(OUTBOX_DIR);
    for part in parts {
        path.push('/');
        path.push_str(part);
    }
    path
}

/// JSON статуса батча по контракту §7.4 (+ аддитивные `kind`/`receipt_id`/`error`).
pub async fn status_json(pool: &SqlitePool, batch_id: &str) -> Result<Option<String>, OutboxError> {
    let batch: Option<(String, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT status, error, updated_at FROM import_batches WHERE batch_id = ?1")
            .bind(batch_id)
            .fetch_optional(pool)
            .await?;
    let Some((status, error, updated_at)) = batch else {
        return Ok(None);
    };
    #[derive(sqlx::FromRow)]
    struct ReceiptStatusDb {
        id: String,
        status: String,
        transaction_id: Option<String>,
        match_json: Option<String>,
        error: Option<String>,
    }
    let receipts: Vec<ReceiptStatusDb> = sqlx::query_as(
        "SELECT id, status, transaction_id, match_json, error FROM receipts WHERE batch_id = ?1 ORDER BY created_at, id",
    )
    .bind(batch_id)
    .fetch_all(pool)
    .await?;
    let mut items: Vec<StatusItem> = Vec::new();
    let mut linked_transactions: Vec<String> = Vec::new();
    for receipt in receipts {
        let receipt_id = receipt.id;
        let status = receipt.status;
        let transaction_id = receipt.transaction_id;
        if let Some(transaction_id) = &transaction_id {
            linked_transactions.push(transaction_id.clone());
        }
        let reason = receipt.error.or_else(|| {
            receipt.match_json.and_then(|raw| {
                serde_json::from_str::<serde_json::Value>(&raw)
                    .ok()
                    .and_then(|value| value.get("reason")?.as_str().map(str::to_string))
            })
        });
        items.push(StatusItem {
            client_tx_id: receipt_id.clone(),
            transaction_id,
            status,
            reason,
            receipt_id: Some(receipt_id),
            kind: "receipt".to_string(),
        });
    }
    let transactions: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT id, client_tx_id FROM transactions WHERE batch_id = ?1 ORDER BY id")
            .bind(batch_id)
            .fetch_all(pool)
            .await?;
    for (id, client_tx_id) in transactions {
        if linked_transactions.contains(&id) {
            continue;
        }
        items.push(StatusItem {
            client_tx_id: client_tx_id.unwrap_or_else(|| id.clone()),
            transaction_id: Some(id),
            status: "committed".to_string(),
            reason: None,
            receipt_id: None,
            kind: "transaction".to_string(),
        });
    }
    let file = StatusFile {
        schema_version: SCHEMA_VERSION,
        batch_id: batch_id.to_string(),
        status,
        processed_at: updated_at.unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
        error,
        items,
    };
    Ok(Some(serde_json::to_string_pretty(&file)?))
}

/// Опубликовать статус одного батча (без проверки изменений).
pub async fn publish_status(
    pool: &SqlitePool,
    provider: &dyn CloudProvider,
    batch_id: &str,
) -> Result<bool, OutboxError> {
    let Some(json) = status_json(pool, batch_id).await? else {
        return Ok(false);
    };
    let hash = sha256_hex(json.as_bytes());
    let previous: Option<(Option<String>, String)> =
        sqlx::query_as("SELECT outbox_hash, status FROM import_batches WHERE batch_id = ?1")
            .bind(batch_id)
            .fetch_optional(pool)
            .await?;
    let Some((previous_hash, status)) = previous else {
        return Ok(false);
    };
    if previous_hash.as_deref() == Some(hash.as_str()) {
        return Ok(false);
    }
    provider
        .put(
            &path(&[STATUS_DIR, &format!("{batch_id}.json")]),
            json.as_bytes(),
        )
        .await?;
    sqlx::query(
        "UPDATE import_batches SET outbox_status = ?1, outbox_hash = ?2, outbox_published_at = ?3 WHERE batch_id = ?4",
    )
    .bind(status)
    .bind(&hash)
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(batch_id)
    .execute(pool)
    .await?;
    Ok(true)
}

/// Опубликовать батчи, у которых изменился статус, содержимое items или
/// появились новые транзакции после прошлой публикации.
pub async fn publish_changed_statuses(
    pool: &SqlitePool,
    provider: &dyn CloudProvider,
    limit: usize,
) -> OutboxReport {
    let mut report = OutboxReport::default();
    let ids: Vec<String> = match sqlx::query_scalar(
        "SELECT b.batch_id FROM import_batches b WHERE b.outbox_hash IS NULL OR b.outbox_status IS NULL OR b.outbox_status <> b.status OR EXISTS (SELECT 1 FROM receipts r WHERE r.batch_id = b.batch_id AND COALESCE(r.matched_at, r.updated_at, '') > COALESCE(b.outbox_published_at, '')) OR EXISTS (SELECT 1 FROM transactions t WHERE t.batch_id = b.batch_id AND t.created_at > COALESCE(b.outbox_published_at, '')) ORDER BY b.received_at LIMIT ?1",
    )
    .bind(limit.clamp(1, 500) as i64)
    .fetch_all(pool)
    .await
    {
        Ok(ids) => ids,
        Err(error) => {
            report.failed += 1;
            report.errors.push(error.to_string());
            return report;
        }
    };
    for batch_id in ids {
        match publish_status(pool, provider, &batch_id).await {
            Ok(true) => report.published += 1,
            Ok(false) => report.skipped += 1,
            Err(error) => {
                report.failed += 1;
                report.errors.push(format!("{batch_id}: {error}"));
            }
        }
    }
    report
}

#[derive(Debug, Serialize)]
struct CategoriesFile {
    schema_version: u32,
    updated_at: String,
    categories: Vec<CategoryJson>,
}

#[derive(Debug, Serialize)]
struct CategoryJson {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    parent_id: Option<String>,
    color: Option<String>,
}

#[derive(Debug, Serialize)]
struct RulesFile {
    schema_version: u32,
    updated_at: String,
    rules: Vec<RuleJson>,
}

#[derive(Debug, Serialize)]
struct RuleJson {
    id: String,
    pattern: String,
    match_type: String,
    category_id: Option<String>,
    account_id: Option<String>,
    priority: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tag_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    created_from: Option<String>,
}

/// categories.json + rules.json: перезапись только при изменении содержимого.
pub async fn publish_directories(
    pool: &SqlitePool,
    provider: &dyn CloudProvider,
) -> Result<OutboxReport, OutboxError> {
    let mut report = OutboxReport::default();
    let now = chrono::Utc::now().to_rfc3339();

    let categories = crate::categories::list(pool).await?;
    let categories_data = serde_json::to_string(&categories)?;
    let categories_file = CategoriesFile {
        schema_version: SCHEMA_VERSION,
        updated_at: now.clone(),
        categories: categories
            .into_iter()
            .map(|row| CategoryJson {
                id: row.id,
                name: row.name,
                kind: row.kind,
                parent_id: row.parent_id,
                color: row.color,
            })
            .collect(),
    };
    let categories_json = serde_json::to_string_pretty(&categories_file)?;
    if publish_changed(
        pool,
        provider,
        "categories",
        "categories.json",
        &categories_data,
        &categories_json,
    )
    .await?
    {
        report.published += 1;
    } else {
        report.skipped += 1;
    }

    let rules = crate::matching::rules::list(pool).await?;
    let rules_data = serde_json::to_string(&rules)?;
    let rules_file = RulesFile {
        schema_version: SCHEMA_VERSION,
        updated_at: now,
        rules: rules
            .into_iter()
            .map(|row| RuleJson {
                id: row.id,
                pattern: row.pattern,
                match_type: row.match_type,
                category_id: row.category_id,
                account_id: row.account_id,
                priority: row.priority,
                tag_ids: row.tag_ids,
                created_from: row.created_from,
            })
            .collect(),
    };
    let rules_json = serde_json::to_string_pretty(&rules_file)?;
    if publish_changed(
        pool,
        provider,
        "rules",
        "rules.json",
        &rules_data,
        &rules_json,
    )
    .await?
    {
        report.published += 1;
    } else {
        report.skipped += 1;
    }
    Ok(report)
}

async fn publish_changed(
    pool: &SqlitePool,
    provider: &dyn CloudProvider,
    state_key: &str,
    file_name: &str,
    hash_source: &str,
    content: &str,
) -> Result<bool, OutboxError> {
    let hash = sha256_hex(hash_source.as_bytes());
    let previous: Option<String> =
        sqlx::query_scalar("SELECT value FROM outbox_state WHERE key = ?1")
            .bind(state_key)
            .fetch_optional(pool)
            .await?;
    if previous.as_deref() == Some(hash.as_str()) {
        return Ok(false);
    }
    provider
        .put(&path(&[file_name]), content.as_bytes())
        .await?;
    sqlx::query(
        "INSERT INTO outbox_state (key, value, updated_at) VALUES (?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(state_key)
    .bind(&hash)
    .bind(chrono::Utc::now().to_rfc3339())
    .execute(pool)
    .await?;
    Ok(true)
}

/// Публикация всего outbox: справочники + изменившиеся статусы.
pub async fn publish_all(
    pool: &SqlitePool,
    provider: &dyn CloudProvider,
) -> Result<OutboxReport, OutboxError> {
    let mut report = publish_directories(pool, provider).await?;
    let statuses = publish_changed_statuses(pool, provider, 500).await;
    report.published += statuses.published;
    report.skipped += statuses.skipped;
    report.failed += statuses.failed;
    report.errors.extend(statuses.errors);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::local::LocalProvider;

    async fn setup() -> (tempfile::TempDir, SqlitePool, LocalProvider, String) {
        let dir = tempfile::tempdir().unwrap();
        let cloud = dir.path().join("cloud");
        std::fs::create_dir_all(&cloud).unwrap();
        let pool = crate::db::open(&dir.path().join("data")).await.unwrap();
        crate::accounts::ensure_household(&pool, "RUB")
            .await
            .unwrap();
        let account = crate::accounts::add(&pool, "Наличные", "cash", "RUB", 0.0)
            .await
            .unwrap();
        let provider = LocalProvider::new(cloud.to_str().unwrap(), "");
        (dir, pool, provider, account.id)
    }

    async fn batch(pool: &SqlitePool, id: &str, status: &str) {
        sqlx::query(
            "INSERT INTO import_batches (batch_id, device_id, received_at, status, manifest_sha) VALUES (?1, 'dev-1', '2026-12-09T10:00:00Z', ?2, 'sha')",
        )
        .bind(id)
        .bind(status)
        .execute(pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn status_json_contains_receipts_and_transactions() {
        let (_dir, pool, provider, account_id) = setup().await;
        batch(&pool, "batch-1", "needs_review").await;
        sqlx::query(
            "INSERT INTO transactions (id, household_id, account_id, type, amount, currency, date, batch_id, client_tx_id, created_at) VALUES ('txn-1', 'household-default', ?1, 'expense', 100, 'RUB', '2026-12-09', 'batch-1', 'client-1', '2026-12-01T11:00:00Z')",
        )
        .bind(&account_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO receipts (id, status, batch_id, transaction_id, match_json, created_at) VALUES ('receipt-1', 'new_item', 'batch-1', 'txn-1', '{\"reason\":\"no_rule\"}', '2026-12-01T11:00:00Z')",
        )
        .execute(&pool)
        .await
        .unwrap();

        let json = status_json(&pool, "batch-1").await.unwrap().unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["schema_version"], 1);
        assert_eq!(value["status"], "needs_review");
        let items = value["items"].as_array().unwrap();
        assert_eq!(items.len(), 1, "linked transaction must not duplicate");
        assert_eq!(items[0]["receipt_id"], "receipt-1");
        assert_eq!(items[0]["status"], "new_item");
        assert_eq!(items[0]["reason"], "no_rule");

        let report = publish_changed_statuses(&pool, &provider, 100).await;
        assert_eq!(report.published, 1);
        let files = provider.list(&path(&[STATUS_DIR])).await.unwrap();
        assert_eq!(files.len(), 1);
        let second = publish_changed_statuses(&pool, &provider, 100).await;
        assert_eq!(second.published, 0);
        assert_eq!(second.skipped, 0);

        // Смена статуса позиции при неизменном статусе батча должна
        // переопубликовать файл (Android видит прогресс по items).
        sqlx::query(
            "UPDATE receipts SET status = 'committed', matched_at = '2099-12-09T18:00:00Z' WHERE id = 'receipt-1'",
        )
        .execute(&pool)
        .await
        .unwrap();
        let third = publish_changed_statuses(&pool, &provider, 100).await;
        assert_eq!(third.published, 1);
    }

    #[tokio::test]
    async fn directories_are_written_once_until_changed() {
        let (_dir, pool, provider, _account_id) = setup().await;
        crate::categories::add(&pool, "Продукты", "expense", None, None)
            .await
            .unwrap();
        let first = publish_directories(&pool, &provider).await.unwrap();
        assert_eq!(first.published, 2);
        let second = publish_directories(&pool, &provider).await.unwrap();
        assert_eq!(second.published, 0);
        assert_eq!(second.skipped, 2);
        crate::categories::add(&pool, "Транспорт", "expense", None, None)
            .await
            .unwrap();
        let third = publish_directories(&pool, &provider).await.unwrap();
        assert_eq!(third.published, 1);
    }

    #[tokio::test]
    async fn publish_all_writes_directories_and_statuses() {
        let (_dir, pool, provider, _account_id) = setup().await;
        batch(&pool, "batch-1", "recognized").await;
        let report = publish_all(&pool, &provider).await.unwrap();
        assert!(report.published >= 3);
        let outbox = provider.list(&path(&[])).await.unwrap();
        let names: Vec<String> = outbox.iter().map(|row| row.name.clone()).collect();
        assert!(names.contains(&"categories.json".to_string()));
        assert!(names.contains(&"rules.json".to_string()));
        assert!(names.contains(&"status".to_string()));
    }
}
