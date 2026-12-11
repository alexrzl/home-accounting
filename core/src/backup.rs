//! Бэкап/восстановление SQLite (FR-DEP-09): VACUUM INTO для создания,
//! проверка заголовка SQLite и обязательный safety-бэкап перед восстановлением.

use sqlx::SqlitePool;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Db(#[from] crate::db::DbError),
    #[error("not a SQLite database: {0}")]
    NotSqlite(String),
    #[error("database file not found: {0}")]
    Missing(String),
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RestoreOutcome {
    pub restored_from: String,
    pub safety_backup: Option<String>,
}

pub async fn create(pool: &SqlitePool, data_dir: &Path) -> Result<PathBuf, BackupError> {
    Ok(crate::db::backup_now(pool, data_dir).await?)
}

/// Windows/антивирус могут кратко держать файл БД после закрытия пула.
/// Повторяем remove/rename, иначе restore случайно падает с sharing violation.
fn retry_io(mut operation: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let mut last = None;
    for attempt in 0..25 {
        match operation() {
            Ok(()) => return Ok(()),
            Err(error) if error.raw_os_error() == Some(2) => return Err(error),
            Err(error) => {
                last = Some(error);
                if attempt < 24 {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }
    }
    Err(last.expect("retry loop ran at least once"))
}

fn remove_with_retry(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    retry_io(|| std::fs::remove_file(path))
}

fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    retry_io(|| std::fs::rename(from, to))
}

/// Восстановление выполняется при закрытом приложении; текущая БД сначала
/// копируется в `backups/pre-restore-*`, чтобы откатить ошибочное восстановление.
pub fn restore(data_dir: &Path, source: &Path) -> Result<RestoreOutcome, BackupError> {
    if !source.is_file() {
        return Err(BackupError::Missing(source.display().to_string()));
    }
    let mut header = [0u8; 16];
    let read = std::io::Read::read(&mut std::fs::File::open(source)?, &mut header)?;
    if read != header.len() || &header != b"SQLite format 3\0" {
        return Err(BackupError::NotSqlite(source.display().to_string()));
    }
    let target = crate::db::db_path(data_dir);
    let backups = data_dir.join("backups");
    std::fs::create_dir_all(&backups)?;
    let safety = if target.exists() {
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%.3f");
        let path = backups.join(format!("finance-pre-restore-{stamp}.db"));
        std::fs::copy(&target, &path)?;
        // WAL/SHM содержат закоммиченные, но не checkpoint'нутые данные:
        // safety-бэкап обязан сохранить их рядом с основным файлом.
        for suffix in ["-wal", "-shm"] {
            let sidecar = PathBuf::from(format!("{}{suffix}", target.display()));
            if sidecar.exists() {
                std::fs::copy(
                    &sidecar,
                    PathBuf::from(format!("{}{suffix}", path.display())),
                )?;
            }
        }
        Some(path)
    } else {
        None
    };
    // Копия во временный файл + rename: не оставляем полузаписанную БД.
    let temp = target.with_extension("db.restore-tmp");
    std::fs::copy(source, &temp)?;
    if target.exists() {
        remove_with_retry(&target)?;
    }
    rename_with_retry(&temp, &target)?;
    // Источник может быть safety-бэкапом с WAL/SHM: переносим и их, иначе
    // восстановление потеряет закоммиченные-но-не-checkpoint'нутые данные.
    for suffix in ["-wal", "-shm"] {
        let source_sidecar = PathBuf::from(format!("{}{suffix}", source.display()));
        let target_sidecar = PathBuf::from(format!("{}{suffix}", target.display()));
        if target_sidecar.exists() {
            remove_with_retry(&target_sidecar)?;
        }
        if source_sidecar.exists() {
            std::fs::copy(&source_sidecar, &target_sidecar)?;
        }
    }
    Ok(RestoreOutcome {
        restored_from: source.display().to_string(),
        safety_backup: safety.map(|path| path.display().to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transactions::{self, NewTxn};

    #[tokio::test]
    async fn backup_and_restore_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        crate::accounts::ensure_household(&pool, "RUB")
            .await
            .unwrap();
        let account = crate::accounts::add(&pool, "Наличные", "cash", "RUB", 0.0)
            .await
            .unwrap();
        transactions::add(
            &pool,
            "RUB",
            &NewTxn {
                account_id: account.id.clone(),
                kind: "expense".to_string(),
                amount: 10.0,
                currency: "RUB".to_string(),
                date: "2026-12-01".to_string(),
                category_id: None,
                payee_id: None,
                comment: None,
                tag_ids: vec![],
            },
        )
        .await
        .unwrap();
        let backup = create(&pool, dir.path()).await.unwrap();
        assert!(backup.is_file());
        // Меняем БД после бэкапа.
        transactions::delete(
            &pool,
            &sqlx::query_scalar::<_, String>("SELECT id FROM transactions")
                .fetch_all(&pool)
                .await
                .unwrap(),
        )
        .await
        .unwrap();
        let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(before, 0);
        pool.close().await;

        let outcome = restore(dir.path(), &backup).unwrap();
        assert!(outcome.safety_backup.is_some());
        let pool = crate::db::open(dir.path()).await.unwrap();
        let after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(after, 1);
        pool.close().await;
    }

    #[test]
    fn rejects_non_sqlite_file() {
        let dir = tempfile::tempdir().unwrap();
        let bogus = dir.path().join("bogus.db");
        std::fs::write(&bogus, b"not a database").unwrap();
        assert!(matches!(
            restore(dir.path(), &bogus),
            Err(BackupError::NotSqlite(_))
        ));
    }
}
