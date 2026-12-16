//! OCR-мост Python ↔ Rust (FR-OCR-01..07).
//!
//! Python-пакет `ocr/finance_ocr` делает OpenCV-препроцессинг, QR ФНС и
//! Tesseract; Rust передаёт путь и параметры через PyO3 и получает JSON
//! RecognizedReceipt (ТЗ §7.3). Все вызовы — в `spawn_blocking`, чтобы не
//! блокировать async-реактор/UI (FR-OCR-07).

use crate::cloud::{KeyringStore, SecretStore};
use crate::config::Config;
#[cfg(feature = "ocr")]
use pyo3::prelude::*;
#[cfg(feature = "ocr")]
use pyo3::types::PyDictMethods;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
#[cfg(feature = "ocr")]
use std::sync::OnceLock;

pub mod receipts;

#[derive(Debug, thiserror::Error)]
pub enum OcrError {
    #[error("python OCR error: {0}")]
    Python(String),
    #[error("ocr worker error: {0}")]
    Worker(String),
    #[error("invalid RecognizedReceipt: {0}")]
    Contract(String),
    #[error("OCR is not enabled in this build (feature `ocr`)")]
    Disabled,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct OcrConfig {
    pub tesseract_cmd: Option<String>,
    pub lang: String,
    pub psm: u32,
    pub min_confidence: f64,
    pub currency: String,
    /// AI-распознавание (OpenAI-совместимый Vision API); None — только Tesseract.
    pub ai: Option<OcrAiConfig>,
}

#[derive(Debug, Clone)]
pub struct OcrAiConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub timeout_secs: u64,
}

/// Идентификатор API-ключа AI-OCR в keyring (сервис `finance`).
pub const AI_API_KEY_ID: &str = "ocr-ai-api-key";

/// Ключ AI-OCR: env `FINANCE_OCR_AI_API_KEY` приоритетнее keyring.
pub fn resolve_ai_api_key(secrets: &dyn SecretStore) -> Option<String> {
    if let Ok(value) = std::env::var("FINANCE_OCR_AI_API_KEY") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    secrets
        .get(AI_API_KEY_ID)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

impl OcrConfig {
    pub fn from_prefs(prefs: &Config) -> Self {
        let ai_prefs = &prefs.ocr.ai;
        let ai = ai_prefs.enabled.then(|| OcrAiConfig {
            base_url: ai_prefs.base_url.trim().to_string(),
            model: ai_prefs.model.trim().to_string(),
            api_key: resolve_ai_api_key(&KeyringStore),
            timeout_secs: ai_prefs.timeout_secs.clamp(5, 600),
        });
        Self {
            tesseract_cmd: prefs.ocr.tesseract_cmd.clone(),
            lang: prefs.ocr.lang.clone(),
            psm: prefs.ocr.psm,
            min_confidence: prefs.ocr.min_confidence,
            currency: prefs
                .ocr
                .currency
                .clone()
                .unwrap_or_else(|| prefs.general.base_currency.clone()),
            ai,
        }
    }
}

/// Контракт RecognizedReceipt (ТЗ §7.3) + аддитивные поля payment_type/
/// field_confidence/preprocess_steps (документировано в DECISIONS §17).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecognizedReceiptEnvelope {
    pub schema_version: u32,
    pub receipt: RecognizedReceipt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecognizedReceipt {
    pub merchant: Option<String>,
    pub inn: Option<String>,
    pub purchased_at: Option<String>,
    pub total: f64,
    pub currency: String,
    #[serde(default)]
    pub payment_type: Option<String>,
    pub qr: Option<QrData>,
    #[serde(default)]
    pub items: Vec<ReceiptItem>,
    pub image_sha256: String,
    pub image_phash: String,
    pub overall_confidence: f64,
    #[serde(default)]
    pub field_confidence: Option<HashMap<String, f64>>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub preprocess_steps: Vec<String>,
    /// Движок распознавания: "ai" или "tesseract" (аддитивно, Unreleased).
    #[serde(default)]
    pub engine: Option<String>,
    /// Причина перехода с AI на Tesseract-фолбэк (аддитивно, Unreleased).
    #[serde(default)]
    pub ai_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QrData {
    #[serde(rename = "fn")]
    pub fn_number: Option<String>,
    #[serde(rename = "i")]
    pub receipt_id: Option<String>,
    #[serde(rename = "fp")]
    pub fiscal_sign: Option<String>,
    #[serde(rename = "s")]
    pub total: Option<f64>,
    #[serde(rename = "t")]
    pub purchased_at: Option<String>,
    #[serde(rename = "n")]
    pub item_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptItem {
    pub name_raw: String,
    pub name_normalized: String,
    pub qty: f64,
    pub price: f64,
    pub sum: f64,
    pub confidence: f64,
}

#[cfg(feature = "ocr")]
static PYTHON_INIT: OnceLock<Result<PathBuf, String>> = OnceLock::new();

/// Каталог `ocr/` (родитель пакета `finance_ocr`): env, рядом с exe, ресурсы
/// Tauri (`resources/ocr`), исходники.
pub fn ocr_dir() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("FINANCE_OCR_DIR") {
        let candidate = PathBuf::from(value);
        if candidate.join("finance_ocr").join("__init__.py").is_file() {
            return Some(candidate);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut current = exe.parent();
        for _ in 0..4 {
            let Some(directory) = current else {
                break;
            };
            for relative in ["ocr", "resources/ocr"] {
                let candidate = directory.join(relative);
                if candidate.join("finance_ocr").join("__init__.py").is_file() {
                    return Some(candidate);
                }
            }
            current = directory.parent();
        }
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let candidate = manifest.parent()?.join("ocr");
    candidate
        .join("finance_ocr")
        .join("__init__.py")
        .is_file()
        .then_some(candidate)
}

/// Доступен ли OCR в этой сборке (GUI на Linux собирается без PyO3).
pub fn available() -> bool {
    cfg!(feature = "ocr")
}

/// Корень ресурсов с portable Python: ищем `<ancestor>/python` или
/// `<ancestor>/resources/python` (GUI в корне установки, CLI — в `bin/`).
fn bundled_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut current = exe.parent();
    for _ in 0..4 {
        let Some(directory) = current else {
            break;
        };
        for relative in [".", "resources"] {
            let candidate = directory.join(relative);
            if candidate.join("python").join("python313.dll").is_file() {
                return Some(candidate);
            }
        }
        current = directory.parent();
    }
    None
}

/// Настроить PATH/PYTHONHOME/PYTHONPATH/TESSERACT_CMD/FINANCE_OCR_DIR для
/// portable Python/Tesseract из установщика (Спринт 8). Безопасно вызывать
/// многократно; без bundled-ресурсов ничего не делает.
pub fn configure_bundled_runtime() {
    let Some(root) = bundled_root() else {
        return;
    };
    let python = root.join("python");
    let site_packages = python.join("Lib").join("site-packages");
    let mut search_path = vec![python.clone(), site_packages.clone()];
    if let Some(existing) = std::env::var_os("PATH") {
        search_path.extend(std::env::split_paths(&existing));
    }
    if let Ok(path) = std::env::join_paths(search_path) {
        std::env::set_var("PATH", path);
    }
    if std::env::var_os("PYTHONHOME").is_none() {
        std::env::set_var("PYTHONHOME", &python);
    }
    let mut pythonpath: Vec<PathBuf> = vec![site_packages];
    if let Some(ocr) = root.join("ocr").is_dir().then_some(root.join("ocr")) {
        pythonpath.push(ocr.clone());
        if std::env::var_os("FINANCE_OCR_DIR").is_none() {
            std::env::set_var("FINANCE_OCR_DIR", ocr);
        }
    }
    if let Some(existing) = std::env::var_os("PYTHONPATH") {
        pythonpath.extend(std::env::split_paths(&existing));
    }
    if let Ok(joined) = std::env::join_paths(pythonpath) {
        std::env::set_var("PYTHONPATH", joined);
    }
    let tesseract = root.join("tesseract").join(if cfg!(windows) {
        "tesseract.exe"
    } else {
        "tesseract"
    });
    if tesseract.is_file() && std::env::var_os("TESSERACT_CMD").is_none() {
        std::env::set_var("TESSERACT_CMD", tesseract);
    }
}

#[cfg(feature = "ocr")]
fn ensure_python() -> Result<PathBuf, OcrError> {
    configure_bundled_runtime();
    let result = PYTHON_INIT.get_or_init(|| {
        let directory =
            ocr_dir().ok_or_else(|| "ocr/ not found; set FINANCE_OCR_DIR".to_string())?;
        pyo3::Python::attach(|py| {
            let sys = py
                .import("sys")
                .map_err(|error| format!("import sys: {error}"))?;
            sys.getattr("path")
                .map_err(|error| format!("sys.path: {error}"))?
                .call_method1("insert", (0, directory.to_string_lossy().to_string()))
                .map_err(|error| format!("sys.path.insert: {error}"))?;
            py.import("finance_ocr")
                .map_err(|error| format!("import finance_ocr: {error}"))?;
            Ok::<_, String>(directory.clone())
        })
    });
    result.clone().map_err(OcrError::Python)
}

/// Синхронный OCR (вызывать из spawn_blocking/выделенного потока).
pub fn recognize(path: &Path, config: &OcrConfig) -> Result<RecognizedReceiptEnvelope, OcrError> {
    configure_bundled_runtime();
    #[cfg(not(feature = "ocr"))]
    {
        let _ = (path, config);
        Err(OcrError::Disabled)
    }
    #[cfg(feature = "ocr")]
    {
        ensure_python()?;
        let image_path = path.to_string_lossy().to_string();
        let json = pyo3::Python::attach(|py| {
            let module = py
                .import("finance_ocr")
                .map_err(|error| OcrError::Python(error.to_string()))?;
            let kwargs = pyo3::types::PyDict::new(py);
            kwargs
                .set_item("lang", config.lang.as_str())
                .map_err(|error| OcrError::Python(error.to_string()))?;
            kwargs
                .set_item("psm", config.psm)
                .map_err(|error| OcrError::Python(error.to_string()))?;
            kwargs
                .set_item("currency", config.currency.as_str())
                .map_err(|error| OcrError::Python(error.to_string()))?;
            kwargs
                .set_item("min_confidence", config.min_confidence)
                .map_err(|error| OcrError::Python(error.to_string()))?;
            if let Some(ai) = &config.ai {
                kwargs
                    .set_item("ai_enabled", true)
                    .map_err(|error| OcrError::Python(error.to_string()))?;
                kwargs
                    .set_item("ai_base_url", ai.base_url.as_str())
                    .map_err(|error| OcrError::Python(error.to_string()))?;
                kwargs
                    .set_item("ai_model", ai.model.as_str())
                    .map_err(|error| OcrError::Python(error.to_string()))?;
                kwargs
                    .set_item("ai_timeout_secs", ai.timeout_secs as f64)
                    .map_err(|error| OcrError::Python(error.to_string()))?;
                if let Some(key) = &ai.api_key {
                    kwargs
                        .set_item("ai_api_key", key.as_str())
                        .map_err(|error| OcrError::Python(error.to_string()))?;
                }
            }
            if let Some(command) = &config.tesseract_cmd {
                kwargs
                    .set_item("tesseract_cmd", command.as_str())
                    .map_err(|error| OcrError::Python(error.to_string()))?;
            }
            module
                .getattr("recognize_receipt")
                .map_err(|error| OcrError::Python(error.to_string()))?
                .call((image_path.as_str(),), Some(&kwargs))
                .map_err(|error| OcrError::Python(error.to_string()))?
                .extract::<String>()
                .map_err(|error| OcrError::Python(error.to_string()))
        })?;
        let envelope: RecognizedReceiptEnvelope = serde_json::from_str(&json)?;
        validate_receipt(path, &envelope)?;
        Ok(envelope)
    }
}

/// Асинхронная обёртка: PyO3/GIL не должны занимать tokio worker.
pub async fn recognize_async(
    path: PathBuf,
    config: OcrConfig,
) -> Result<RecognizedReceiptEnvelope, OcrError> {
    let joined = tokio::task::spawn_blocking(move || recognize(&path, &config))
        .await
        .map_err(|error| OcrError::Worker(error.to_string()))?;
    joined
}

/// Проверить подключение к AI-эндпоинту крошечным vision-запросом
/// (синхронно; вызывать из spawn_blocking/выделенного потока).
pub fn test_ai(config: &OcrConfig) -> Result<String, OcrError> {
    configure_bundled_runtime();
    #[cfg(not(feature = "ocr"))]
    {
        let _ = config;
        Err(OcrError::Disabled)
    }
    #[cfg(feature = "ocr")]
    {
        let Some(ai) = &config.ai else {
            return Err(OcrError::Worker(
                "AI-распознавание выключено в настройках".to_string(),
            ));
        };
        ensure_python()?;
        let result = pyo3::Python::attach(|py| -> Result<String, OcrError> {
            let module = py
                .import("finance_ocr")
                .map_err(|error| OcrError::Python(error.to_string()))?;
            let kwargs = pyo3::types::PyDict::new(py);
            kwargs
                .set_item("base_url", ai.base_url.as_str())
                .map_err(|error| OcrError::Python(error.to_string()))?;
            kwargs
                .set_item("model", ai.model.as_str())
                .map_err(|error| OcrError::Python(error.to_string()))?;
            kwargs
                .set_item("timeout", ai.timeout_secs as f64)
                .map_err(|error| OcrError::Python(error.to_string()))?;
            if let Some(key) = &ai.api_key {
                kwargs
                    .set_item("api_key", key.as_str())
                    .map_err(|error| OcrError::Python(error.to_string()))?;
            }
            module
                .getattr("test_ai_connection")
                .map_err(|error| OcrError::Python(error.to_string()))?
                .call((), Some(&kwargs))
                .map_err(|error| {
                    let text = error.to_string();
                    OcrError::Python(
                        text.strip_prefix("AiOcrError: ")
                            .unwrap_or(&text)
                            .to_string(),
                    )
                })?
                .extract::<String>()
                .map_err(|error| OcrError::Python(error.to_string()))
        });
        result
    }
}

/// Асинхронная обёртка проверки AI-подключения (PyO3/GIL — не в tokio worker).
pub async fn test_ai_async(config: OcrConfig) -> Result<String, OcrError> {
    let joined = tokio::task::spawn_blocking(move || test_ai(&config))
        .await
        .map_err(|error| OcrError::Worker(error.to_string()))?;
    joined
}

#[cfg_attr(not(feature = "ocr"), allow(dead_code))]
fn validate_receipt(path: &Path, envelope: &RecognizedReceiptEnvelope) -> Result<(), OcrError> {
    if envelope.schema_version != 1 {
        return Err(OcrError::Contract(format!(
            "unsupported schema_version {}",
            envelope.schema_version
        )));
    }
    let receipt = &envelope.receipt;
    if !receipt.total.is_finite() || receipt.total < 0.0 {
        return Err(OcrError::Contract(
            "total is not finite/non-negative".to_string(),
        ));
    }
    if !receipt.overall_confidence.is_finite() || !(0.0..=1.0).contains(&receipt.overall_confidence)
    {
        return Err(OcrError::Contract(
            "overall_confidence outside 0..1".to_string(),
        ));
    }
    if receipt.currency.len() != 3
        || !receipt
            .currency
            .chars()
            .all(|character| character.is_ascii_alphabetic())
    {
        return Err(OcrError::Contract(format!(
            "invalid currency: {}",
            receipt.currency
        )));
    }
    if receipt.image_sha256.len() != 64
        || !receipt
            .image_sha256
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    {
        return Err(OcrError::Contract("invalid image_sha256".to_string()));
    }
    let bytes = std::fs::read(path)?;
    let expected = Sha256::digest(&bytes);
    let expected_hex: String = expected.iter().map(|byte| format!("{byte:02x}")).collect();
    if !receipt.image_sha256.eq_ignore_ascii_case(&expected_hex) {
        return Err(OcrError::Contract(
            "image_sha256 does not match file".to_string(),
        ));
    }
    if receipt.image_phash.len() != 16
        || !receipt
            .image_phash
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    {
        return Err(OcrError::Contract("invalid image_phash".to_string()));
    }
    for (field, value) in [
        ("merchant", receipt.merchant.as_deref()),
        ("inn", receipt.inn.as_deref()),
        ("purchased_at", receipt.purchased_at.as_deref()),
        ("payment_type", receipt.payment_type.as_deref()),
    ] {
        if value.is_some_and(|value| value.chars().count() > 500) {
            return Err(OcrError::Contract(format!("{field} is too long")));
        }
    }
    if let Some(qr) = &receipt.qr {
        for (field, value) in [
            ("qr.fn", qr.fn_number.as_deref()),
            ("qr.i", qr.receipt_id.as_deref()),
            ("qr.fp", qr.fiscal_sign.as_deref()),
            ("qr.t", qr.purchased_at.as_deref()),
        ] {
            if value.is_some_and(|value| value.chars().count() > 128) {
                return Err(OcrError::Contract(format!("{field} is too long")));
            }
        }
        if qr
            .total
            .is_some_and(|total| !total.is_finite() || total < 0.0)
        {
            return Err(OcrError::Contract("qr.s is invalid".to_string()));
        }
        if qr.item_count.is_some_and(|count| count < 0) {
            return Err(OcrError::Contract("qr.n is negative".to_string()));
        }
    }
    if let Some(field_confidence) = &receipt.field_confidence {
        for (field, confidence) in field_confidence {
            if field.chars().count() > 64
                || !confidence.is_finite()
                || !(0.0..=1.0).contains(confidence)
            {
                return Err(OcrError::Contract("invalid field_confidence".to_string()));
            }
        }
    }
    if receipt.warnings.len() > 100
        || receipt
            .warnings
            .iter()
            .any(|warning| warning.chars().count() > 200)
    {
        return Err(OcrError::Contract("warnings are too long".to_string()));
    }
    if receipt.preprocess_steps.len() > 20 {
        return Err(OcrError::Contract("too many preprocess_steps".to_string()));
    }
    if let Some(engine) = &receipt.engine {
        if !matches!(engine.as_str(), "ai" | "tesseract") {
            return Err(OcrError::Contract(format!("unknown engine: {engine}")));
        }
    }
    if receipt
        .ai_error
        .as_deref()
        .is_some_and(|error| error.chars().count() > 500)
    {
        return Err(OcrError::Contract("ai_error is too long".to_string()));
    }
    if receipt.items.len() > 500 {
        return Err(OcrError::Contract("too many receipt items".to_string()));
    }
    for item in &receipt.items {
        if item.name_raw.chars().count() > 500 || item.name_normalized.chars().count() > 500 {
            return Err(OcrError::Contract(
                "receipt item name is too long".to_string(),
            ));
        }
        if !item.qty.is_finite()
            || item.qty <= 0.0
            || !item.price.is_finite()
            || item.price < 0.0
            || !item.sum.is_finite()
            || item.sum < 0.0
            || !item.confidence.is_finite()
            || !(0.0..=1.0).contains(&item.confidence)
        {
            return Err(OcrError::Contract(
                "receipt item has invalid numeric fields".to_string(),
            ));
        }
    }
    Ok(())
}

impl From<std::io::Error> for OcrError {
    fn from(error: std::io::Error) -> Self {
        Self::Worker(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocr_dir_points_to_package() {
        let directory = ocr_dir().expect("ocr dir");
        assert!(directory.join("finance_ocr").join("__init__.py").is_file());
    }

    #[cfg(feature = "ocr")]
    #[test]
    fn real_python_ocr_smoke() {
        // Требует установленных Python-пакетов и Tesseract; включается явно.
        if std::env::var("FINANCE_OCR_TEST").is_err() {
            return;
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ocr/tests/fixtures/receipt.jpg");
        let config = OcrConfig {
            tesseract_cmd: None,
            lang: "eng".to_string(),
            psm: 6,
            min_confidence: 0.6,
            currency: "RUB".to_string(),
            ai: None,
        };
        let envelope = recognize(&path, &config).unwrap();
        let qr = envelope.receipt.qr.expect("qr");
        assert_eq!(qr.fn_number.as_deref(), Some("9289000100123456"));
        assert_eq!(envelope.receipt.total, 250.0);
        assert!(!envelope.receipt.items.is_empty());
    }

    fn envelope_with(sha: String, phash: String) -> RecognizedReceiptEnvelope {
        RecognizedReceiptEnvelope {
            schema_version: 1,
            receipt: RecognizedReceipt {
                merchant: Some("Магнит".to_string()),
                inn: Some("7700000000".to_string()),
                purchased_at: Some("2026-12-08T20:30:00".to_string()),
                total: 250.0,
                currency: "RUB".to_string(),
                payment_type: Some("card".to_string()),
                qr: Some(QrData {
                    fn_number: Some("9289000100123456".to_string()),
                    receipt_id: Some("12345".to_string()),
                    fiscal_sign: Some("1234567890".to_string()),
                    total: Some(250.0),
                    purchased_at: Some("2026-12-08T20:30:00".to_string()),
                    item_count: Some(2),
                }),
                items: vec![ReceiptItem {
                    name_raw: "Молоко".to_string(),
                    name_normalized: "молоко".to_string(),
                    qty: 2.0,
                    price: 100.0,
                    sum: 200.0,
                    confidence: 0.9,
                }],
                image_sha256: sha,
                image_phash: phash,
                overall_confidence: 0.9,
                field_confidence: Some(HashMap::from([("total".to_string(), 0.99)])),
                warnings: vec![],
                preprocess_steps: vec!["denoise".to_string()],
                engine: Some("tesseract".to_string()),
                ai_error: None,
            },
        }
    }

    #[test]
    fn receipt_contract_validates_sha_phash_and_limits() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("receipt.jpg");
        std::fs::write(&path, b"image-bytes").unwrap();
        let sha: String = Sha256::digest(b"image-bytes")
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let envelope = envelope_with(sha.clone(), "0123456789abcdef".to_string());
        assert!(validate_receipt(&path, &envelope).is_ok());

        let mut bad_phash = envelope.clone();
        bad_phash.receipt.image_phash = "zz".to_string();
        assert!(validate_receipt(&path, &bad_phash).is_err());

        let mut bad_sha = envelope.clone();
        bad_sha.receipt.image_sha256 = "0".repeat(64);
        assert!(validate_receipt(&path, &bad_sha).is_err());

        let mut bad_total = envelope.clone();
        bad_total.receipt.total = f64::INFINITY;
        assert!(validate_receipt(&path, &bad_total).is_err());

        let mut bad_item = envelope.clone();
        bad_item.receipt.items[0].confidence = 1.5;
        assert!(validate_receipt(&path, &bad_item).is_err());

        let mut long_merchant = envelope;
        long_merchant.receipt.merchant = Some("x".repeat(501));
        assert!(validate_receipt(&path, &long_merchant).is_err());

        let mut bad_engine = envelope_with(sha.clone(), "0123456789abcdef".to_string());
        bad_engine.receipt.engine = Some("other".to_string());
        assert!(validate_receipt(&path, &bad_engine).is_err());

        let mut long_ai_error = envelope_with(sha, "0123456789abcdef".to_string());
        long_ai_error.receipt.ai_error = Some("x".repeat(501));
        assert!(validate_receipt(&path, &long_ai_error).is_err());
    }

    #[test]
    fn ai_key_resolves_from_secret_store() {
        use crate::cloud::{MemoryStore, SecretStore};

        let secrets = MemoryStore::default();
        secrets.put(AI_API_KEY_ID, " sk-test ").unwrap();
        if std::env::var_os("FINANCE_OCR_AI_API_KEY").is_none() {
            assert_eq!(resolve_ai_api_key(&secrets).as_deref(), Some("sk-test"));
        }
        secrets.delete(AI_API_KEY_ID).unwrap();
        if std::env::var_os("FINANCE_OCR_AI_API_KEY").is_none() {
            assert!(resolve_ai_api_key(&secrets).is_none());
        }
    }

    #[test]
    fn from_prefs_maps_ai_settings() {
        let mut prefs = Config::default();
        prefs.set("ocr.ai.enabled", "true").unwrap();
        prefs
            .set("ocr.ai.base_url", "http://127.0.0.1:1234/v1")
            .unwrap();
        prefs.set("ocr.ai.model", "qwen-vl").unwrap();
        prefs.set("ocr.ai.timeout_secs", "45").unwrap();
        let config = OcrConfig::from_prefs(&prefs);
        let ai = config.ai.expect("ai config");
        assert_eq!(ai.base_url, "http://127.0.0.1:1234/v1");
        assert_eq!(ai.model, "qwen-vl");
        assert_eq!(ai.timeout_secs, 45);
    }

    #[test]
    fn receipt_contract_rejects_bad_currency() {
        let mut envelope = RecognizedReceiptEnvelope {
            schema_version: 1,
            receipt: RecognizedReceipt {
                merchant: None,
                inn: None,
                purchased_at: None,
                total: 1.0,
                currency: "RU".to_string(),
                payment_type: None,
                qr: None,
                items: vec![],
                image_sha256: "0".repeat(64),
                image_phash: "0".repeat(16),
                overall_confidence: 0.5,
                field_confidence: None,
                warnings: vec![],
                preprocess_steps: vec![],
                engine: None,
                ai_error: None,
            },
        };
        assert!(validate_receipt(Path::new("missing.jpg"), &envelope).is_err());
        envelope.receipt.currency = "RUB".to_string();
        // файла нет — ошибка чтения, но контракт уже валиден по currency
        assert!(validate_receipt(Path::new("missing.jpg"), &envelope).is_err());
    }
}
