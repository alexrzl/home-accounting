use sqlx::migrate::{Migrate, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};

pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("sqlx error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
}

pub fn db_path(data_dir: &Path) -> PathBuf {
    data_dir.join("finance.db")
}

/// Открывает SQLite, прогоняет миграции; перед pending-миграциями делает
/// консистентный бэкап через VACUUM INTO (FR-DEP-06).
pub async fn open(data_dir: &Path) -> Result<SqlitePool, DbError> {
    std::fs::create_dir_all(data_dir)?;
    let path = db_path(data_dir);
    let existed = path.exists();
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .busy_timeout(std::time::Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;
    let applied = {
        let mut conn = pool.acquire().await?;
        conn.ensure_migrations_table().await?;
        conn.list_applied_migrations().await?
    };
    let has_pending = MIGRATOR
        .iter()
        .any(|migration| !applied.iter().any(|a| a.version == migration.version));
    if existed && has_pending {
        backup_now(&pool, data_dir).await?;
    }
    MIGRATOR.run(&pool).await?;
    Ok(pool)
}

pub async fn backup_now(pool: &SqlitePool, data_dir: &Path) -> Result<PathBuf, DbError> {
    let dir = data_dir.join("backups");
    std::fs::create_dir_all(&dir)?;
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%.3f");
    let target = dir.join(format!("finance-{stamp}.db"));
    let escaped = target.display().to_string().replace('\'', "''");
    let sql = format!("VACUUM INTO '{escaped}'");
    sqlx::query(&sql).execute(pool).await?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn table_names(pool: &SqlitePool) -> Vec<String> {
        sqlx::query_scalar::<_, String>(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .fetch_all(pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn open_creates_schema() {
        let dir = tempfile::tempdir().unwrap();
        let pool = open(dir.path()).await.unwrap();
        let tables = table_names(&pool).await;
        for expected in [
            "accounts",
            "budgets",
            "categories",
            "cloud_config",
            "currencies",
            "devices",
            "exchange_rates",
            "households",
            "import_batches",
            "import_files",
            "matching_rules",
            "members",
            "payees",
            "receipt_items",
            "receipts",
            "tags",
            "transaction_tags",
            "transactions",
        ] {
            assert!(tables.contains(&expected.to_string()), "missing {expected}");
        }
        pool.close().await;
    }

    #[tokio::test]
    async fn reopen_without_pending_makes_no_backup() {
        let dir = tempfile::tempdir().unwrap();
        let pool = open(dir.path()).await.unwrap();
        pool.close().await;
        let pool = open(dir.path()).await.unwrap();
        pool.close().await;
        let backups = dir.path().join("backups");
        assert!(!backups.exists() || std::fs::read_dir(&backups).unwrap().count() == 0);
    }

    #[tokio::test]
    async fn pending_migration_triggers_pre_migration_backup() {
        let dir = tempfile::tempdir().unwrap();
        let pool = open(dir.path()).await.unwrap();
        {
            let mut conn = pool.acquire().await.unwrap();
            sqlx::query("PRAGMA foreign_keys=OFF")
                .execute(&mut *conn)
                .await
                .unwrap();
            let names: Vec<String> = sqlx::query_scalar(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name <> '_sqlx_migrations'",
            )
            .fetch_all(&mut *conn)
            .await
            .unwrap();
            for name in names {
                sqlx::query(&format!("DROP TABLE \"{name}\""))
                    .execute(&mut *conn)
                    .await
                    .unwrap();
            }
            sqlx::query("DELETE FROM _sqlx_migrations WHERE version = 1")
                .execute(&mut *conn)
                .await
                .unwrap();
        }
        pool.close().await;

        let pool = open(dir.path()).await.unwrap();
        let tables = table_names(&pool).await;
        assert!(tables.contains(&"transactions".to_string()));
        pool.close().await;

        let backups = dir.path().join("backups");
        let entries: Vec<_> = std::fs::read_dir(&backups).unwrap().collect();
        assert_eq!(entries.len(), 1);

        let backup_path = entries[0].as_ref().unwrap().path();
        let backup_pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&backup_path))
            .await
            .unwrap();
        let backup_tables = table_names(&backup_pool).await;
        assert!(backup_tables.contains(&"_sqlx_migrations".to_string()));
        assert!(!backup_tables.contains(&"transactions".to_string()));
        backup_pool.close().await;
    }
}
