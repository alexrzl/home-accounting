//! Общая логика команд для CLI и GUI (правило ТЗ: одно ядро, адаптеры тонкие).

use crate::cloud::{KeyringStore, SecretStore};
use crate::config::{Config, ConfigError};
use crate::db::DbError;
use std::path::Path;

/// Псевдоключ конфига: значение не пишется в config.toml, а хранится в keyring.
pub const OCR_AI_API_KEY_SETTING: &str = "ocr.ai.api_key";

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Accounts(#[from] crate::accounts::AccountsError),
    #[error(transparent)]
    Rates(#[from] crate::rates::RatesError),
    #[error(transparent)]
    Transactions(#[from] crate::transactions::TransactionsError),
    #[error(transparent)]
    Categories(#[from] crate::categories::CategoriesError),
    #[error(transparent)]
    Tags(#[from] crate::tags::TagsError),
    #[error(transparent)]
    Payees(#[from] crate::payees::PayeesError),
    #[error(transparent)]
    Cloud(#[from] crate::cloud::CloudError),
    #[error(transparent)]
    Import(#[from] crate::import::ImportError),
    #[error(transparent)]
    Ocr(#[from] crate::ocr::OcrError),
    #[error(transparent)]
    Receipts(#[from] crate::ocr::receipts::ReceiptsError),
    #[error(transparent)]
    Matching(#[from] crate::matching::MatchError),
    #[error(transparent)]
    Export(#[from] crate::export::ExportError),
    #[error(transparent)]
    Budgets(#[from] crate::budgets::BudgetsError),
    #[error(transparent)]
    Reports(#[from] crate::reports::ReportsError),
    #[error(transparent)]
    Outbox(#[from] crate::outbox::OutboxError),
    #[error(transparent)]
    Update(#[from] crate::update::UpdateError),
    #[error(transparent)]
    Backup(#[from] crate::backup::BackupError),
}

#[derive(Debug, Default, Clone)]
pub struct InitOptions {
    pub base_currency: Option<String>,
    pub language: Option<String>,
    pub theme: Option<String>,
}

pub async fn init(data_dir: &Path, options: InitOptions) -> Result<Config, CoreError> {
    let mut config = Config::load(data_dir)?;
    config.apply_flags(
        options.language.as_deref(),
        options.theme.as_deref(),
        options.base_currency.as_deref(),
    );
    // персистентны только config+flags; env-слой не записывается в config.toml
    config.save(data_dir)?;
    config.apply_env();
    let pool = crate::db::open(data_dir).await?;
    crate::accounts::ensure_household(&pool, &config.general.base_currency).await?;
    pool.close().await;
    Ok(config)
}

pub fn config_get(data_dir: &Path, key: &str) -> Result<String, CoreError> {
    if key == OCR_AI_API_KEY_SETTING {
        return Ok(if crate::ocr::resolve_ai_api_key(&KeyringStore).is_some() {
            "***".to_string()
        } else {
            String::new()
        });
    }
    let mut config = Config::load(data_dir)?;
    config.apply_env();
    Ok(config.get(key)?)
}

pub fn config_set(data_dir: &Path, key: &str, value: &str) -> Result<(), CoreError> {
    if key == OCR_AI_API_KEY_SETTING {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            KeyringStore.delete(crate::ocr::AI_API_KEY_ID)?;
        } else {
            KeyringStore.put(crate::ocr::AI_API_KEY_ID, trimmed)?;
        }
        return Ok(());
    }
    let mut config = Config::load(data_dir)?;
    config.set(key, value)?;
    config.save(data_dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn init_creates_config_and_db() {
        let dir = tempfile::tempdir().unwrap();
        let config = init(
            dir.path(),
            InitOptions {
                base_currency: Some("USD".to_string()),
                language: None,
                theme: Some("dark".to_string()),
            },
        )
        .await
        .unwrap();
        assert_eq!(config.general.base_currency, "USD");
        assert_eq!(config.general.theme, "dark");
        assert!(crate::config::config_path(dir.path()).exists());
        assert!(crate::db::db_path(dir.path()).exists());
    }

    #[test]
    fn config_set_then_get_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        config_set(dir.path(), "theme", "dark").unwrap();
        assert_eq!(config_get(dir.path(), "theme").unwrap(), "dark");
    }
}
