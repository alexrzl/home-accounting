//! Диагностика `doctor` (FR-DEP-08): БД, конфиг, облако, OCR, курсы, обновления.
//! Сетевых запросов нет — проверка локального состояния и подсказок.

use crate::cloud;
use crate::config::Config;
use crate::ocr;
use crate::ocr::OcrConfig;
use serde::Serialize;
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct DoctorCheck {
    pub name: String,
    pub status: String,
    pub details: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DoctorReport {
    pub ok: bool,
    pub checks: Vec<DoctorCheck>,
}

impl DoctorReport {
    fn push(&mut self, name: &str, ok: bool, details: impl Into<String>) {
        if !ok {
            self.ok = false;
        }
        self.checks.push(DoctorCheck {
            name: name.to_string(),
            status: if ok { "ok" } else { "fail" }.to_string(),
            details: details.into(),
        });
    }
}

pub async fn run(pool: &SqlitePool, prefs: &Config, data_dir: &Path) -> DoctorReport {
    let mut report = DoctorReport {
        ok: true,
        checks: Vec::new(),
    };

    let integrity: Result<String, _> = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(pool)
        .await;
    match integrity {
        Ok(value) if value == "ok" => report.push("database", true, "integrity_check: ok"),
        Ok(value) => report.push("database", false, format!("integrity_check: {value}")),
        Err(error) => report.push("database", false, format!("query failed: {error}")),
    }
    let db_path = crate::db::db_path(data_dir);
    report.push(
        "data_dir",
        data_dir.is_dir(),
        format!(
            "{} (db: {})",
            data_dir.display(),
            if db_path.is_file() {
                "present"
            } else {
                "missing"
            }
        ),
    );
    let config_path = crate::config::config_path(data_dir);
    report.push(
        "config",
        config_path.is_file(),
        format!(
            "{} (base_currency={})",
            config_path.display(),
            prefs.general.base_currency
        ),
    );

    match cloud::list_configs(pool).await {
        Ok(configs) => report.push(
            "cloud",
            true,
            format!(
                "{} config(s): {}",
                configs.len(),
                configs
                    .iter()
                    .map(|row| format!("{}:{}", row.id, row.provider))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ),
        Err(error) => report.push("cloud", false, format!("{error}")),
    }

    let ocr_config = OcrConfig::from_prefs(prefs);
    report.push(
        "ocr_config",
        prefs.ocr.enabled,
        format!("feature={} lang={}", cfg!(feature = "ocr"), ocr_config.lang),
    );
    let tesseract = tesseract_path(prefs);
    report.push(
        "tesseract",
        tesseract.is_some(),
        tesseract
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "not found (ocr.tesseract_cmd/TESSERACT_CMD/PATH)".to_string()),
    );
    let ocr_dir = ocr::ocr_dir();
    report.push(
        "ocr_package",
        ocr_dir.is_some(),
        ocr_dir
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "finance_ocr not found (FINANCE_OCR_DIR)".to_string()),
    );
    let ai = &prefs.ocr.ai;
    let ai_configured = !ai.base_url.trim().is_empty() && !ai.model.trim().is_empty();
    let ai_key = ocr::resolve_ai_api_key(&cloud::KeyringStore).is_some();
    report.push(
        "ocr_ai",
        !ai.enabled || ai_configured,
        format!(
            "enabled={} base_url={} model={} api_key={}",
            ai.enabled,
            if ai.base_url.is_empty() {
                "-"
            } else {
                ai.base_url.as_str()
            },
            if ai.model.is_empty() {
                "-"
            } else {
                ai.model.as_str()
            },
            if ai_key { "set" } else { "none" }
        ),
    );

    let rates: Result<(i64, Option<String>), _> =
        sqlx::query_as("SELECT COUNT(*), MAX(date) FROM exchange_rates")
            .fetch_one(pool)
            .await;
    let foreign_accounts: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM accounts WHERE currency <> ?1")
            .bind(&prefs.general.base_currency)
            .fetch_one(pool)
            .await
            .unwrap_or(0);
    match rates {
        Ok((count, latest)) => report.push(
            "rates",
            count > 0 || foreign_accounts == 0,
            format!(
                "{count} cached rate(s), latest {}; foreign accounts {foreign_accounts}",
                latest.unwrap_or_else(|| "—".to_string())
            ),
        ),
        Err(error) => report.push("rates", false, format!("{error}")),
    }

    report.push(
        "update",
        !prefs.update.sources.is_empty(),
        format!(
            "sources={} auto={} github={} vps={}",
            prefs.update.sources.join(","),
            prefs.update.auto,
            if prefs.update.github.repo.is_empty() {
                "—"
            } else {
                &prefs.update.github.repo
            },
            if prefs.update.vps.base_url.is_empty() {
                "—"
            } else {
                &prefs.update.vps.base_url
            }
        ),
    );
    let backups = data_dir.join("backups");
    let backup_count = std::fs::read_dir(&backups)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "db"))
                .count()
        })
        .unwrap_or(0);
    if backup_count > 0 {
        report.push(
            "backups",
            true,
            format!("{} ({backup_count} backup file(s))", backups.display()),
        );
    } else {
        report.checks.push(DoctorCheck {
            name: "backups".to_string(),
            status: "warn".to_string(),
            details: format!(
                "{} (нет бэкапов — создайте `finance backup create`)",
                backups.display()
            ),
        });
    }
    report
}

fn tesseract_path(prefs: &Config) -> Option<PathBuf> {
    if let Some(path) = &prefs.ocr.tesseract_cmd {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Ok(path) = std::env::var("TESSERACT_CMD") {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let executable = if cfg!(windows) {
        "tesseract.exe"
    } else {
        "tesseract"
    };
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            let candidate = directory.join(executable);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(directory) = exe.parent() {
            candidates.push(directory.join("tesseract").join(executable));
            candidates.push(
                directory
                    .join("resources")
                    .join("tesseract")
                    .join(executable),
            );
        }
    }
    if cfg!(windows) {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            candidates.push(PathBuf::from(local).join("Tesseract-OCR").join(executable));
        }
        for root in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Ok(base) = std::env::var(root) {
                candidates.push(PathBuf::from(base).join("Tesseract-OCR").join(executable));
            }
        }
    } else {
        candidates.push(PathBuf::from("/usr/bin/tesseract"));
        candidates.push(PathBuf::from("/usr/local/bin/tesseract"));
    }
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn doctor_reports_database_and_config() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        crate::accounts::ensure_household(&pool, "RUB")
            .await
            .unwrap();
        let report = run(&pool, &Config::default(), dir.path()).await;
        assert!(report.checks.iter().any(|check| check.name == "database"));
        assert!(
            report
                .checks
                .iter()
                .find(|check| check.name == "database")
                .unwrap()
                .status
                == "ok"
        );
        assert!(report
            .checks
            .iter()
            .any(|check| check.name == "ocr_package"));
        assert!(report.checks.iter().any(|check| check.name == "update"));
        pool.close().await;
    }
}
