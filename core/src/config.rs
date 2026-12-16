use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GeneralConfig {
    pub language: String,
    pub theme: String,
    pub base_currency: String,
    pub first_run_done: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            language: "ru".to_string(),
            theme: "light".to_string(),
            base_currency: "RUB".to_string(),
            first_run_done: false,
        }
    }
}

/// Репозиторий GitHub Releases, откуда приложение берёт обновления по умолчанию
/// (FR-UPD-01: источник `github` работает без ручной настройки).
pub const DEFAULT_GITHUB_REPO: &str = "alexrzl/home-accounting";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GitHubConfig {
    pub repo: String,
}

impl Default for GitHubConfig {
    fn default() -> Self {
        Self {
            repo: DEFAULT_GITHUB_REPO.to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VpsConfig {
    pub base_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct S3Config {
    pub endpoint: String,
    pub bucket: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct UpdateConfig {
    pub sources: Vec<String>,
    pub auto: bool,
    pub check_interval_hours: u32,
    pub github: GitHubConfig,
    pub vps: VpsConfig,
    pub s3: S3Config,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self {
            sources: vec![
                "github".to_string(),
                "vps".to_string(),
                "manual".to_string(),
            ],
            auto: false,
            check_interval_hours: 24,
            github: GitHubConfig::default(),
            vps: VpsConfig::default(),
            s3: S3Config::default(),
        }
    }
}

/// Настройки матчинга (Спринт 6, FR-MAT-01..05).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MatchingConfig {
    /// Допуск суммы при сопоставлении с транзакцией (решение 2026-12-04).
    pub amount_tolerance: f64,
    /// Порог Jaro-Winkler для fuzzy-правил и продавца (0..=1).
    pub fuzzy_threshold: f64,
    /// Максимальное расстояние Хэмминга dHash (64 бита) для дубликата фото.
    pub phash_distance: u32,
    /// Авто-коммит по правилу при высокой уверенности OCR (FR-MAT-05).
    pub auto_commit: bool,
}

impl Default for MatchingConfig {
    fn default() -> Self {
        Self {
            amount_tolerance: 0.01,
            fuzzy_threshold: 0.85,
            phash_distance: 8,
            auto_commit: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CloudPrefs {
    /// E2E для local-folder провайдера (решение 18.3): WebDAV/S3 шифруются всегда.
    pub encrypt: bool,
}

/// Настройки PC-импорта (Спринт 4, FR-IMP-01..03).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ImportConfig {
    /// Счёт по умолчанию для импортированных расходов (флаг --account приоритетнее).
    pub account_id: Option<String>,
    /// Облачный конфиг по умолчанию (флаг --cloud приоритетнее).
    pub cloud_id: Option<String>,
    /// Интервал watch-режима headless-импорта, секунды.
    pub interval_secs: u64,
    /// Лимит попыток download/delete до перевода батча в manual_entry.
    pub max_attempts: u32,
}

impl Default for ImportConfig {
    fn default() -> Self {
        Self {
            account_id: None,
            cloud_id: None,
            interval_secs: 60,
            max_attempts: 5,
        }
    }
}

/// Настройки AI-распознавания чеков: OpenAI-совместимый Vision API
/// (`POST {base_url}/chat/completions`). API-ключ в конфиг не пишется —
/// хранится в keyring (`ocr-ai-api-key`) или задаётся env
/// `FINANCE_OCR_AI_API_KEY`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OcrAiPrefs {
    /// Включить AI как первичный движок (Tesseract остаётся фолбэком).
    pub enabled: bool,
    /// Базовый URL API, например https://api.openai.com/v1 или
    /// http://127.0.0.1:1234/v1 (LM Studio/Ollama).
    pub base_url: String,
    /// Имя vision-модели, например gpt-4o-mini или qwen2.5-vl-7b-instruct.
    pub model: String,
    /// Таймаут одного запроса к модели, секунды.
    pub timeout_secs: u64,
}

impl Default for OcrAiPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: String::new(),
            model: String::new(),
            timeout_secs: 120,
        }
    }
}

/// Настройки OCR (Спринт 5): Tesseract, язык, порог confidence.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OcrPrefs {
    pub enabled: bool,
    /// Путь к tesseract.exe; None — автопоиск (PATH/LOCALAPPDATA/Program Files).
    pub tesseract_cmd: Option<String>,
    /// Языки Tesseract, например "rus+eng".
    pub lang: String,
    /// Page segmentation mode Tesseract (6 — блок текста).
    pub psm: u32,
    /// Порог overall confidence: ниже — needs_review.
    pub min_confidence: f64,
    /// Валюта чека, если не задана иначе; None — базовая валюта.
    pub currency: Option<String>,
    /// AI-распознавание чеков (Unreleased): OpenAI-совместимый Vision API.
    pub ai: OcrAiPrefs,
}

impl Default for OcrPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            tesseract_cmd: None,
            lang: "rus+eng".to_string(),
            psm: 6,
            min_confidence: 0.6,
            currency: None,
            ai: OcrAiPrefs::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Config {
    pub general: GeneralConfig,
    pub update: UpdateConfig,
    pub matching: MatchingConfig,
    pub cloud: CloudPrefs,
    pub import: ImportConfig,
    pub ocr: OcrPrefs,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("config parse error: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("config serialize error: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("unknown config key: {0}")]
    UnknownKey(String),
    #[error("invalid value for key {key}: {value}")]
    InvalidValue { key: String, value: String },
}

/// Крючок под portable-режим (backlog): единственная точка выбора каталога данных.
/// Приоритет: явный override > env FINANCE_DATA_DIR > платформенный default (FR-DEP-05).
pub fn resolve_data_dir(override_dir: Option<&Path>) -> PathBuf {
    if let Some(dir) = override_dir {
        return dir.to_path_buf();
    }
    if let Ok(dir) = std::env::var("FINANCE_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    platform_data_dir()
}

#[cfg(windows)]
fn platform_data_dir() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| {
        std::env::var("USERPROFILE")
            .map(|home| format!("{home}\\AppData\\Roaming"))
            .unwrap_or_else(|_| ".".to_string())
    });
    PathBuf::from(appdata).join("Finance")
}

#[cfg(not(windows))]
fn platform_data_dir() -> PathBuf {
    let base = std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        format!("{home}/.local/share")
    });
    PathBuf::from(base).join("finance")
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("config.toml")
}

impl Config {
    pub fn load(data_dir: &Path) -> Result<Self, ConfigError> {
        let path = config_path(data_dir);
        let mut config = if path.exists() {
            let raw = std::fs::read_to_string(&path)?;
            toml::from_str::<Self>(&raw)?
        } else {
            Self::default()
        };
        // Миграция: config.toml прежних версий хранит пустой `update.github.repo`
        // (поле было заведено без значения) — берём репозиторий проекта, иначе
        // источник обновлений `github` молча не работает. Если `github` убран из
        // `update.sources`, пустое значение остаётся как осознанный выбор.
        if config.update.github.repo.trim().is_empty()
            && config
                .update
                .sources
                .iter()
                .any(|source| source == "github")
        {
            config.update.github.repo = DEFAULT_GITHUB_REPO.to_string();
        }
        Ok(config)
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), ConfigError> {
        std::fs::create_dir_all(data_dir)?;
        let raw = toml::to_string_pretty(self)?;
        std::fs::write(config_path(data_dir), raw)?;
        Ok(())
    }

    /// Слой env (FINANCE_*) поверх config.toml; flags применяются отдельно после env.
    pub fn apply_env(&mut self) {
        self.apply_env_from(std::env::vars());
    }

    pub fn apply_env_from(&mut self, vars: impl Iterator<Item = (String, String)>) {
        for (key, value) in vars {
            match key.as_str() {
                "FINANCE_LANGUAGE" => self.general.language = value,
                "FINANCE_THEME" => self.general.theme = value,
                "FINANCE_BASE_CURRENCY" => self.general.base_currency = value,
                "FINANCE_UPDATE_AUTO" => {
                    if let Ok(v) = value.parse() {
                        self.update.auto = v;
                    }
                }
                "FINANCE_UPDATE_CHECK_INTERVAL_HOURS" => {
                    if let Ok(v) = value.parse() {
                        self.update.check_interval_hours = v;
                    }
                }
                "FINANCE_MATCHING_AMOUNT_TOLERANCE" => {
                    if let Ok(v) = value.parse::<f64>() {
                        if v.is_finite() && (0.0..=1.0).contains(&v) {
                            self.matching.amount_tolerance = v;
                        }
                    }
                }
                "FINANCE_MATCHING_FUZZY_THRESHOLD" => {
                    if let Ok(v) = value.parse::<f64>() {
                        if (0.0..=1.0).contains(&v) {
                            self.matching.fuzzy_threshold = v;
                        }
                    }
                }
                "FINANCE_MATCHING_PHASH_DISTANCE" => {
                    if let Ok(v) = value.parse::<u32>() {
                        if v <= 64 {
                            self.matching.phash_distance = v;
                        }
                    }
                }
                "FINANCE_MATCHING_AUTO_COMMIT" => {
                    if let Ok(v) = value.parse() {
                        self.matching.auto_commit = v;
                    }
                }
                "FINANCE_CLOUD_ENCRYPT" => {
                    if let Ok(v) = value.parse() {
                        self.cloud.encrypt = v;
                    }
                }
                "FINANCE_IMPORT_ACCOUNT_ID" => {
                    self.import.account_id = (!value.is_empty()).then_some(value);
                }
                "FINANCE_IMPORT_CLOUD_ID" => {
                    self.import.cloud_id = (!value.is_empty()).then_some(value);
                }
                "FINANCE_IMPORT_INTERVAL_SECS" => {
                    if let Ok(v) = value.parse() {
                        self.import.interval_secs = v;
                    }
                }
                "FINANCE_IMPORT_MAX_ATTEMPTS" => {
                    if let Ok(v) = value.parse() {
                        self.import.max_attempts = v;
                    }
                }
                "FINANCE_OCR_ENABLED" => {
                    if let Ok(v) = value.parse() {
                        self.ocr.enabled = v;
                    }
                }
                "FINANCE_OCR_TESSERACT_CMD" => {
                    self.ocr.tesseract_cmd = (!value.is_empty()).then_some(value);
                }
                "FINANCE_OCR_LANG" => {
                    if !value.trim().is_empty() {
                        self.ocr.lang = value;
                    }
                }
                "FINANCE_OCR_PSM" => {
                    if let Ok(v) = value.parse::<u32>() {
                        if v <= 13 {
                            self.ocr.psm = v;
                        }
                    }
                }
                "FINANCE_OCR_MIN_CONFIDENCE" => {
                    if let Ok(v) = value.parse::<f64>() {
                        if (0.0..=1.0).contains(&v) {
                            self.ocr.min_confidence = v;
                        }
                    }
                }
                "FINANCE_OCR_CURRENCY" => {
                    let currency = value.trim().to_ascii_uppercase();
                    if currency.is_empty() {
                        self.ocr.currency = None;
                    } else if currency.len() == 3
                        && currency
                            .chars()
                            .all(|character| character.is_ascii_alphabetic())
                    {
                        self.ocr.currency = Some(currency);
                    }
                }
                "FINANCE_OCR_AI_ENABLED" => {
                    if let Ok(v) = value.parse() {
                        self.ocr.ai.enabled = v;
                    }
                }
                "FINANCE_OCR_AI_BASE_URL" => {
                    let trimmed = value.trim().trim_end_matches('/');
                    if trimmed.is_empty()
                        || trimmed.starts_with("https://")
                        || trimmed.starts_with("http://")
                    {
                        self.ocr.ai.base_url = trimmed.to_string();
                    }
                }
                "FINANCE_OCR_AI_MODEL" => {
                    self.ocr.ai.model = value.trim().to_string();
                }
                "FINANCE_OCR_AI_TIMEOUT_SECS" => {
                    if let Ok(v) = value.parse::<u64>() {
                        if (5..=600).contains(&v) {
                            self.ocr.ai.timeout_secs = v;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    pub fn apply_flags(
        &mut self,
        language: Option<&str>,
        theme: Option<&str>,
        base_currency: Option<&str>,
    ) {
        if let Some(v) = language {
            self.general.language = v.to_string();
        }
        if let Some(v) = theme {
            self.general.theme = v.to_string();
        }
        if let Some(v) = base_currency {
            self.general.base_currency = v.to_ascii_uppercase();
        }
    }

    fn canonical_key(key: &str) -> Option<&'static str> {
        match key {
            "language" | "general.language" => Some("general.language"),
            "theme" | "general.theme" => Some("general.theme"),
            "base_currency" | "general.base_currency" => Some("general.base_currency"),
            "first_run_done" | "general.first_run_done" => Some("general.first_run_done"),
            "update.sources" => Some("update.sources"),
            "update.auto" => Some("update.auto"),
            "update.check_interval_hours" => Some("update.check_interval_hours"),
            "update.github.repo" => Some("update.github.repo"),
            "update.vps.base_url" => Some("update.vps.base_url"),
            "update.s3.endpoint" => Some("update.s3.endpoint"),
            "update.s3.bucket" => Some("update.s3.bucket"),
            "matching.amount_tolerance" => Some("matching.amount_tolerance"),
            "matching.fuzzy_threshold" => Some("matching.fuzzy_threshold"),
            "matching.phash_distance" => Some("matching.phash_distance"),
            "matching.auto_commit" => Some("matching.auto_commit"),
            "cloud.encrypt" => Some("cloud.encrypt"),
            "import.account_id" => Some("import.account_id"),
            "import.cloud_id" => Some("import.cloud_id"),
            "import.interval_secs" => Some("import.interval_secs"),
            "import.max_attempts" => Some("import.max_attempts"),
            "ocr.enabled" => Some("ocr.enabled"),
            "ocr.tesseract_cmd" => Some("ocr.tesseract_cmd"),
            "ocr.lang" => Some("ocr.lang"),
            "ocr.psm" => Some("ocr.psm"),
            "ocr.min_confidence" => Some("ocr.min_confidence"),
            "ocr.currency" => Some("ocr.currency"),
            "ocr.ai.enabled" => Some("ocr.ai.enabled"),
            "ocr.ai.base_url" => Some("ocr.ai.base_url"),
            "ocr.ai.model" => Some("ocr.ai.model"),
            "ocr.ai.timeout_secs" => Some("ocr.ai.timeout_secs"),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Result<String, ConfigError> {
        let canonical =
            Self::canonical_key(key).ok_or_else(|| ConfigError::UnknownKey(key.to_string()))?;
        let value = match canonical {
            "general.language" => self.general.language.clone(),
            "general.theme" => self.general.theme.clone(),
            "general.base_currency" => self.general.base_currency.clone(),
            "general.first_run_done" => self.general.first_run_done.to_string(),
            "update.sources" => self.update.sources.join(","),
            "update.auto" => self.update.auto.to_string(),
            "update.check_interval_hours" => self.update.check_interval_hours.to_string(),
            "update.github.repo" => self.update.github.repo.clone(),
            "update.vps.base_url" => self.update.vps.base_url.clone(),
            "update.s3.endpoint" => self.update.s3.endpoint.clone(),
            "update.s3.bucket" => self.update.s3.bucket.clone(),
            "matching.amount_tolerance" => self.matching.amount_tolerance.to_string(),
            "matching.fuzzy_threshold" => self.matching.fuzzy_threshold.to_string(),
            "matching.phash_distance" => self.matching.phash_distance.to_string(),
            "matching.auto_commit" => self.matching.auto_commit.to_string(),
            "cloud.encrypt" => self.cloud.encrypt.to_string(),
            "import.account_id" => self.import.account_id.clone().unwrap_or_default(),
            "import.cloud_id" => self.import.cloud_id.clone().unwrap_or_default(),
            "import.interval_secs" => self.import.interval_secs.to_string(),
            "import.max_attempts" => self.import.max_attempts.to_string(),
            "ocr.enabled" => self.ocr.enabled.to_string(),
            "ocr.tesseract_cmd" => self.ocr.tesseract_cmd.clone().unwrap_or_default(),
            "ocr.lang" => self.ocr.lang.clone(),
            "ocr.psm" => self.ocr.psm.to_string(),
            "ocr.min_confidence" => self.ocr.min_confidence.to_string(),
            "ocr.currency" => self.ocr.currency.clone().unwrap_or_default(),
            "ocr.ai.enabled" => self.ocr.ai.enabled.to_string(),
            "ocr.ai.base_url" => self.ocr.ai.base_url.clone(),
            "ocr.ai.model" => self.ocr.ai.model.clone(),
            "ocr.ai.timeout_secs" => self.ocr.ai.timeout_secs.to_string(),
            _ => unreachable!(),
        };
        Ok(value)
    }

    /// Меняет только слой config.toml (env/flags не персистентны).
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), ConfigError> {
        let canonical =
            Self::canonical_key(key).ok_or_else(|| ConfigError::UnknownKey(key.to_string()))?;
        let invalid = || ConfigError::InvalidValue {
            key: key.to_string(),
            value: value.to_string(),
        };
        match canonical {
            "general.language" => self.general.language = value.to_string(),
            "general.theme" => self.general.theme = value.to_string(),
            "general.base_currency" => {
                let normalized = value.to_ascii_uppercase();
                if normalized.len() != 3 || !normalized.chars().all(|c| c.is_ascii_alphabetic()) {
                    return Err(invalid());
                }
                self.general.base_currency = normalized;
            }
            "general.first_run_done" => {
                self.general.first_run_done = value.parse().map_err(|_| invalid())?;
            }
            "update.sources" => {
                self.update.sources = value
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "update.auto" => self.update.auto = value.parse().map_err(|_| invalid())?,
            "update.check_interval_hours" => {
                self.update.check_interval_hours = value.parse().map_err(|_| invalid())?;
            }
            "update.github.repo" => self.update.github.repo = value.to_string(),
            "update.vps.base_url" => self.update.vps.base_url = value.to_string(),
            "update.s3.endpoint" => self.update.s3.endpoint = value.to_string(),
            "update.s3.bucket" => self.update.s3.bucket = value.to_string(),
            "matching.amount_tolerance" => {
                let parsed: f64 = value.parse().map_err(|_| invalid())?;
                if !parsed.is_finite() || !(0.0..=1.0).contains(&parsed) {
                    return Err(invalid());
                }
                self.matching.amount_tolerance = parsed;
            }
            "matching.fuzzy_threshold" => {
                let parsed: f64 = value.parse().map_err(|_| invalid())?;
                if !(0.0..=1.0).contains(&parsed) {
                    return Err(invalid());
                }
                self.matching.fuzzy_threshold = parsed;
            }
            "matching.phash_distance" => {
                let parsed: u32 = value.parse().map_err(|_| invalid())?;
                if parsed > 64 {
                    return Err(invalid());
                }
                self.matching.phash_distance = parsed;
            }
            "matching.auto_commit" => {
                self.matching.auto_commit = value.parse().map_err(|_| invalid())?;
            }
            "cloud.encrypt" => self.cloud.encrypt = value.parse().map_err(|_| invalid())?,
            "import.account_id" => {
                let trimmed = value.trim();
                self.import.account_id = (!trimmed.is_empty()).then(|| trimmed.to_string());
            }
            "import.cloud_id" => {
                let trimmed = value.trim();
                self.import.cloud_id = (!trimmed.is_empty()).then(|| trimmed.to_string());
            }
            "import.interval_secs" => {
                let parsed: u64 = value.parse().map_err(|_| invalid())?;
                if parsed == 0 {
                    return Err(invalid());
                }
                self.import.interval_secs = parsed;
            }
            "import.max_attempts" => {
                let parsed: u32 = value.parse().map_err(|_| invalid())?;
                if parsed == 0 {
                    return Err(invalid());
                }
                self.import.max_attempts = parsed;
            }
            "ocr.enabled" => self.ocr.enabled = value.parse().map_err(|_| invalid())?,
            "ocr.tesseract_cmd" => {
                let trimmed = value.trim();
                self.ocr.tesseract_cmd = (!trimmed.is_empty()).then(|| trimmed.to_string());
            }
            "ocr.lang" => {
                if value.trim().is_empty() {
                    return Err(invalid());
                }
                self.ocr.lang = value.trim().to_string();
            }
            "ocr.psm" => {
                let parsed: u32 = value.parse().map_err(|_| invalid())?;
                if parsed > 13 {
                    return Err(invalid());
                }
                self.ocr.psm = parsed;
            }
            "ocr.min_confidence" => {
                let parsed: f64 = value.parse().map_err(|_| invalid())?;
                if !(0.0..=1.0).contains(&parsed) {
                    return Err(invalid());
                }
                self.ocr.min_confidence = parsed;
            }
            "ocr.currency" => {
                let trimmed = value.trim().to_ascii_uppercase();
                if trimmed.is_empty() {
                    self.ocr.currency = None;
                } else if trimmed.len() == 3 && trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
                    self.ocr.currency = Some(trimmed);
                } else {
                    return Err(invalid());
                }
            }
            "ocr.ai.enabled" => self.ocr.ai.enabled = value.parse().map_err(|_| invalid())?,
            "ocr.ai.base_url" => {
                let trimmed = value.trim().trim_end_matches('/');
                if !trimmed.is_empty()
                    && !(trimmed.starts_with("https://") || trimmed.starts_with("http://"))
                {
                    return Err(invalid());
                }
                self.ocr.ai.base_url = trimmed.to_string();
            }
            "ocr.ai.model" => self.ocr.ai.model = value.trim().to_string(),
            "ocr.ai.timeout_secs" => {
                let parsed: u64 = value.parse().map_err(|_| invalid())?;
                if !(5..=600).contains(&parsed) {
                    return Err(invalid());
                }
                self.ocr.ai.timeout_secs = parsed;
            }
            _ => unreachable!(),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let cfg = Config::default();
        assert_eq!(cfg.general.language, "ru");
        assert_eq!(cfg.general.theme, "light");
        assert_eq!(cfg.general.base_currency, "RUB");
        assert!(!cfg.general.first_run_done);
        assert!(!cfg.update.auto);
        assert_eq!(cfg.update.check_interval_hours, 24);
        assert_eq!(cfg.matching.amount_tolerance, 0.01);
        assert_eq!(cfg.matching.fuzzy_threshold, 0.85);
        assert_eq!(cfg.matching.phash_distance, 8);
        assert!(cfg.matching.auto_commit);
        assert_eq!(cfg.import.interval_secs, 60);
        assert_eq!(cfg.import.max_attempts, 5);
        assert!(cfg.import.account_id.is_none());
        assert!(cfg.ocr.enabled);
        assert_eq!(cfg.ocr.lang, "rus+eng");
        assert_eq!(cfg.ocr.psm, 6);
        assert_eq!(cfg.ocr.min_confidence, 0.6);
        assert!(!cfg.ocr.ai.enabled);
        assert_eq!(cfg.ocr.ai.base_url, "");
        assert_eq!(cfg.ocr.ai.model, "");
        assert_eq!(cfg.ocr.ai.timeout_secs, 120);
    }

    #[test]
    fn ocr_settings_roundtrip_and_guards() {
        let mut cfg = Config::default();
        cfg.set("ocr.enabled", "false").unwrap();
        cfg.set("ocr.tesseract_cmd", r"C:\Tesseract\tesseract.exe")
            .unwrap();
        cfg.set("ocr.lang", "rus+eng").unwrap();
        cfg.set("ocr.psm", "4").unwrap();
        cfg.set("ocr.min_confidence", "0.75").unwrap();
        cfg.set("ocr.currency", "rub").unwrap();
        assert!(!cfg.ocr.enabled);
        assert_eq!(
            cfg.ocr.tesseract_cmd.as_deref(),
            Some(r"C:\Tesseract\tesseract.exe")
        );
        assert_eq!(cfg.ocr.psm, 4);
        assert_eq!(cfg.ocr.min_confidence, 0.75);
        assert_eq!(cfg.ocr.currency.as_deref(), Some("RUB"));
        assert!(matches!(
            cfg.set("ocr.psm", "14"),
            Err(ConfigError::InvalidValue { .. })
        ));
        assert!(matches!(
            cfg.set("ocr.min_confidence", "1.5"),
            Err(ConfigError::InvalidValue { .. })
        ));
        assert!(matches!(
            cfg.set("ocr.currency", "RU"),
            Err(ConfigError::InvalidValue { .. })
        ));
    }

    #[test]
    fn import_settings_roundtrip_and_guards() {
        let mut cfg = Config::default();
        cfg.set("import.account_id", "acc-1").unwrap();
        cfg.set("import.cloud_id", "cloud-1").unwrap();
        cfg.set("import.interval_secs", "15").unwrap();
        cfg.set("import.max_attempts", "3").unwrap();
        assert_eq!(cfg.get("import.account_id").unwrap(), "acc-1");
        assert_eq!(cfg.get("import.cloud_id").unwrap(), "cloud-1");
        assert_eq!(cfg.get("import.interval_secs").unwrap(), "15");
        assert_eq!(cfg.get("import.max_attempts").unwrap(), "3");
        cfg.set("import.account_id", "").unwrap();
        assert!(cfg.import.account_id.is_none());
        assert!(matches!(
            cfg.set("import.interval_secs", "0"),
            Err(ConfigError::InvalidValue { .. })
        ));
        assert!(matches!(
            cfg.set("import.max_attempts", "0"),
            Err(ConfigError::InvalidValue { .. })
        ));
    }

    #[test]
    fn ocr_env_invalid_values_are_ignored() {
        let mut cfg = Config::default();
        cfg.apply_env_from(
            [
                ("FINANCE_OCR_PSM".to_string(), "99".to_string()),
                ("FINANCE_OCR_MIN_CONFIDENCE".to_string(), "2.0".to_string()),
                ("FINANCE_OCR_CURRENCY".to_string(), "RU".to_string()),
                ("FINANCE_OCR_LANG".to_string(), "  ".to_string()),
            ]
            .into_iter(),
        );
        assert_eq!(cfg.ocr.psm, 6);
        assert_eq!(cfg.ocr.min_confidence, 0.6);
        assert!(cfg.ocr.currency.is_none());
        assert_eq!(cfg.ocr.lang, "rus+eng");
        cfg.apply_env_from(
            [
                ("FINANCE_OCR_PSM".to_string(), "4".to_string()),
                ("FINANCE_OCR_CURRENCY".to_string(), "rub".to_string()),
            ]
            .into_iter(),
        );
        assert_eq!(cfg.ocr.psm, 4);
        assert_eq!(cfg.ocr.currency.as_deref(), Some("RUB"));
    }

    #[test]
    fn ocr_ai_settings_roundtrip_and_guards() {
        let mut cfg = Config::default();
        cfg.set("ocr.ai.enabled", "true").unwrap();
        cfg.set("ocr.ai.base_url", " https://api.openai.com/v1/ ")
            .unwrap();
        cfg.set("ocr.ai.model", " gpt-4o-mini ").unwrap();
        cfg.set("ocr.ai.timeout_secs", "90").unwrap();
        assert!(cfg.ocr.ai.enabled);
        assert_eq!(cfg.ocr.ai.base_url, "https://api.openai.com/v1");
        assert_eq!(cfg.ocr.ai.model, "gpt-4o-mini");
        assert_eq!(cfg.ocr.ai.timeout_secs, 90);
        assert_eq!(cfg.get("ocr.ai.enabled").unwrap(), "true");
        assert_eq!(
            cfg.get("ocr.ai.base_url").unwrap(),
            "https://api.openai.com/v1"
        );
        assert_eq!(cfg.get("ocr.ai.model").unwrap(), "gpt-4o-mini");
        assert_eq!(cfg.get("ocr.ai.timeout_secs").unwrap(), "90");

        cfg.set("ocr.ai.base_url", "http://127.0.0.1:1234/v1")
            .unwrap();
        assert_eq!(cfg.ocr.ai.base_url, "http://127.0.0.1:1234/v1");
        cfg.set("ocr.ai.base_url", "").unwrap();
        assert_eq!(cfg.ocr.ai.base_url, "");
        assert!(matches!(
            cfg.set("ocr.ai.base_url", "api.openai.com/v1"),
            Err(ConfigError::InvalidValue { .. })
        ));
        assert!(matches!(
            cfg.set("ocr.ai.timeout_secs", "4"),
            Err(ConfigError::InvalidValue { .. })
        ));
        assert!(matches!(
            cfg.set("ocr.ai.timeout_secs", "601"),
            Err(ConfigError::InvalidValue { .. })
        ));
    }

    #[test]
    fn ocr_ai_env_layer() {
        let mut cfg = Config::default();
        cfg.apply_env_from(
            [
                ("FINANCE_OCR_AI_ENABLED".to_string(), "true".to_string()),
                (
                    "FINANCE_OCR_AI_BASE_URL".to_string(),
                    "http://127.0.0.1:1234/v1".to_string(),
                ),
                ("FINANCE_OCR_AI_MODEL".to_string(), "qwen-vl".to_string()),
                ("FINANCE_OCR_AI_TIMEOUT_SECS".to_string(), "45".to_string()),
            ]
            .into_iter(),
        );
        assert!(cfg.ocr.ai.enabled);
        assert_eq!(cfg.ocr.ai.base_url, "http://127.0.0.1:1234/v1");
        assert_eq!(cfg.ocr.ai.model, "qwen-vl");
        assert_eq!(cfg.ocr.ai.timeout_secs, 45);
        cfg.apply_env_from(
            [(
                "FINANCE_OCR_AI_TIMEOUT_SECS".to_string(),
                "9999".to_string(),
            )]
            .into_iter(),
        );
        assert_eq!(cfg.ocr.ai.timeout_secs, 45);
        cfg.apply_env_from(
            [(
                "FINANCE_OCR_AI_BASE_URL".to_string(),
                "not-a-url".to_string(),
            )]
            .into_iter(),
        );
        assert_eq!(cfg.ocr.ai.base_url, "http://127.0.0.1:1234/v1");
        cfg.apply_env_from(
            [(
                "FINANCE_OCR_AI_BASE_URL".to_string(),
                "https://api.openai.com/v1/".to_string(),
            )]
            .into_iter(),
        );
        assert_eq!(cfg.ocr.ai.base_url, "https://api.openai.com/v1");
    }

    #[test]
    fn import_env_layer() {
        let mut cfg = Config::default();
        cfg.apply_env_from(
            [
                (
                    "FINANCE_IMPORT_ACCOUNT_ID".to_string(),
                    "acc-env".to_string(),
                ),
                (
                    "FINANCE_IMPORT_CLOUD_ID".to_string(),
                    "cloud-env".to_string(),
                ),
                ("FINANCE_IMPORT_INTERVAL_SECS".to_string(), "90".to_string()),
                ("FINANCE_IMPORT_MAX_ATTEMPTS".to_string(), "7".to_string()),
            ]
            .into_iter(),
        );
        assert_eq!(cfg.import.account_id.as_deref(), Some("acc-env"));
        assert_eq!(cfg.import.cloud_id.as_deref(), Some("cloud-env"));
        assert_eq!(cfg.import.interval_secs, 90);
        assert_eq!(cfg.import.max_attempts, 7);
    }

    #[test]
    fn matching_settings_roundtrip_and_guards() {
        let mut cfg = Config::default();
        cfg.set("matching.fuzzy_threshold", "0.9").unwrap();
        cfg.set("matching.phash_distance", "4").unwrap();
        cfg.set("matching.auto_commit", "false").unwrap();
        assert_eq!(cfg.get("matching.fuzzy_threshold").unwrap(), "0.9");
        assert_eq!(cfg.get("matching.phash_distance").unwrap(), "4");
        assert_eq!(cfg.get("matching.auto_commit").unwrap(), "false");
        assert_eq!(cfg.matching.phash_distance, 4);
        assert!(!cfg.matching.auto_commit);
        assert!(matches!(
            cfg.set("matching.fuzzy_threshold", "1.5"),
            Err(ConfigError::InvalidValue { .. })
        ));
        assert!(matches!(
            cfg.set("matching.phash_distance", "65"),
            Err(ConfigError::InvalidValue { .. })
        ));
        assert!(matches!(
            cfg.set("matching.amount_tolerance", "-1"),
            Err(ConfigError::InvalidValue { .. })
        ));
    }

    #[test]
    fn matching_env_invalid_values_are_ignored() {
        let mut cfg = Config::default();
        cfg.apply_env_from(
            [
                (
                    "FINANCE_MATCHING_FUZZY_THRESHOLD".to_string(),
                    "2.0".to_string(),
                ),
                (
                    "FINANCE_MATCHING_PHASH_DISTANCE".to_string(),
                    "99".to_string(),
                ),
                (
                    "FINANCE_MATCHING_AMOUNT_TOLERANCE".to_string(),
                    "-0.5".to_string(),
                ),
            ]
            .into_iter(),
        );
        assert_eq!(cfg.matching.fuzzy_threshold, 0.85);
        assert_eq!(cfg.matching.phash_distance, 8);
        assert_eq!(cfg.matching.amount_tolerance, 0.01);
        cfg.apply_env_from(
            [
                (
                    "FINANCE_MATCHING_AUTO_COMMIT".to_string(),
                    "false".to_string(),
                ),
                (
                    "FINANCE_MATCHING_PHASH_DISTANCE".to_string(),
                    "3".to_string(),
                ),
            ]
            .into_iter(),
        );
        assert!(!cfg.matching.auto_commit);
        assert_eq!(cfg.matching.phash_distance, 3);
    }

    #[test]
    fn priority_flags_over_env_over_config_over_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.general.language = "en".to_string();
        cfg.save(dir.path()).unwrap();

        let mut loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.general.language, "en");
        loaded.apply_env_from([("FINANCE_LANGUAGE".to_string(), "de".to_string())].into_iter());
        assert_eq!(loaded.general.language, "de");
        loaded.apply_flags(Some("fr"), None, None);
        assert_eq!(loaded.general.language, "fr");
    }

    #[test]
    fn set_get_roundtrip_and_persistence() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.set("theme", "dark").unwrap();
        cfg.set("matching.amount_tolerance", "0.05").unwrap();
        cfg.set("first_run_done", "true").unwrap();
        cfg.save(dir.path()).unwrap();

        let loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.get("theme").unwrap(), "dark");
        assert_eq!(loaded.get("general.theme").unwrap(), "dark");
        assert_eq!(loaded.get("matching.amount_tolerance").unwrap(), "0.05");
        assert_eq!(loaded.get("first_run_done").unwrap(), "true");
    }

    #[test]
    fn default_update_source_is_github_repo() {
        let cfg = Config::default();
        assert_eq!(cfg.update.github.repo, DEFAULT_GITHUB_REPO);
        assert_eq!(
            cfg.update.sources.first().map(String::as_str),
            Some("github")
        );
        assert_eq!(cfg.get("update.github.repo").unwrap(), DEFAULT_GITHUB_REPO);
        // Старый config.toml без update.github.repo получает дефолт из serde(default).
        let parsed: Config = toml::from_str("").unwrap();
        assert_eq!(parsed.update.github.repo, DEFAULT_GITHUB_REPO);
    }

    #[test]
    fn load_migrates_empty_github_repo() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(config_path(dir.path()), "[update.github]\nrepo = \"\"\n").unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.update.github.repo, DEFAULT_GITHUB_REPO);

        std::fs::write(
            config_path(dir.path()),
            "[update.github]\nrepo = \"other/project\"\n",
        )
        .unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.update.github.repo, "other/project");

        // Без `github` в update.sources пустое значение не перетирается.
        std::fs::write(
            config_path(dir.path()),
            "[update]\nsources = [\"vps\"]\n\n[update.github]\nrepo = \"\"\n",
        )
        .unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        assert!(loaded.update.github.repo.is_empty());
    }

    #[test]
    fn unknown_key_and_invalid_value_rejected() {
        let mut cfg = Config::default();
        assert!(matches!(
            cfg.set("nope", "1"),
            Err(ConfigError::UnknownKey(_))
        ));
        assert!(matches!(
            cfg.set("update.auto", "not-bool"),
            Err(ConfigError::InvalidValue { .. })
        ));
    }

    #[test]
    fn resolve_data_dir_override_wins() {
        let override_dir = Path::new("X:/portable/finance");
        assert_eq!(resolve_data_dir(Some(override_dir)), override_dir);
    }

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn resolve_data_dir_env_hook() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("FINANCE_DATA_DIR", "Y:/env/finance");
        assert_eq!(resolve_data_dir(None), PathBuf::from("Y:/env/finance"));
        std::env::remove_var("FINANCE_DATA_DIR");
    }
}
