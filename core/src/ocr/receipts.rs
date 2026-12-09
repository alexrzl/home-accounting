//! OCR-обработка скачанных чеков (Спринт 5): receipts.status='downloaded' →
//! PyO3 worker → receipts/receipt_items + статус батча recognized/needs_review.
//!
//! Матчинг и коммит расходов по чекам — Спринт 6; здесь только распознавание.

use super::{
    recognize_async, OcrConfig, OcrError, ReceiptItem, RecognizedReceipt, RecognizedReceiptEnvelope,
};
use crate::config::Config;
use crate::import::{STATUS_MANUAL_ENTRY, STATUS_NEEDS_REVIEW, STATUS_RECOGNIZED};
use serde::Serialize;
use sqlx::SqlitePool;
use std::path::Path;

pub const RECEIPT_DOWNLOADED: &str = "downloaded";
pub const RECEIPT_RECOGNIZED: &str = "recognized";
pub const RECEIPT_NEEDS_REVIEW: &str = "needs_review";
pub const RECEIPT_OCR_FAILED: &str = "ocr_failed";
/// Потолок OCR-попыток для перманентно падающего чека (как import.max_attempts).
pub const MAX_OCR_ATTEMPTS: i64 = 3;

#[derive(Debug, thiserror::Error)]
pub enum ReceiptsError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unknown receipt: {0}")]
    Unknown(String),
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ReceiptRow {
    pub id: String,
    pub image_sha256: Option<String>,
    pub image_phash: Option<String>,
    pub qr_fn: Option<String>,
    pub qr_i: Option<String>,
    pub qr_fp: Option<String>,
    pub merchant: Option<String>,
    pub inn: Option<String>,
    pub purchased_at: Option<String>,
    pub total: Option<f64>,
    pub currency: Option<String>,
    pub status: String,
    pub source_device: Option<String>,
    pub batch_id: Option<String>,
    pub confidence: Option<f64>,
    pub created_at: String,
    pub image_path: Option<String>,
    pub payment_type: Option<String>,
    pub error: Option<String>,
    pub updated_at: Option<String>,
    pub attempts: i64,
    /// Спринт 6: ключ дедупа, связь с каноническим чеком/транзакцией.
    pub dedup_key: Option<String>,
    pub duplicate_of: Option<String>,
    pub transaction_id: Option<String>,
    pub match_json: Option<String>,
    pub matched_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ReceiptItemRow {
    pub id: String,
    pub receipt_id: String,
    pub name_raw: Option<String>,
    pub name_normalized: Option<String>,
    pub qty: Option<f64>,
    pub price: Option<f64>,
    pub sum: Option<f64>,
    pub category_id: Option<String>,
    pub confidence: Option<f64>,
    pub matched_transaction_id: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct OcrReport {
    pub scanned: usize,
    pub recognized: usize,
    pub needs_review: usize,
    pub failed: usize,
    pub outcomes: Vec<ReceiptOcrOutcome>,
}

#[derive(Debug, Serialize)]
pub struct ReceiptOcrOutcome {
    pub receipt_id: String,
    pub status: String,
    pub confidence: Option<f64>,
    pub error: Option<String>,
}

#[async_trait::async_trait]
pub trait ReceiptRecognizer: Send + Sync {
    async fn recognize(
        &self,
        image: &Path,
        config: &OcrConfig,
    ) -> Result<RecognizedReceiptEnvelope, OcrError>;
}

pub struct PyReceiptRecognizer;

#[async_trait::async_trait]
impl ReceiptRecognizer for PyReceiptRecognizer {
    async fn recognize(
        &self,
        image: &Path,
        config: &OcrConfig,
    ) -> Result<RecognizedReceiptEnvelope, OcrError> {
        recognize_async(image.to_path_buf(), config.clone()).await
    }
}

#[derive(Debug, sqlx::FromRow)]
struct PendingReceipt {
    id: String,
    image_path: String,
    batch_id: Option<String>,
}

/// Обработать до `limit` чеков в статусе downloaded/ocr_failed.
pub async fn process_pending(
    pool: &SqlitePool,
    prefs: &Config,
    limit: usize,
) -> Result<OcrReport, ReceiptsError> {
    process_with(pool, prefs, limit, &PyReceiptRecognizer).await
}

pub async fn process_with(
    pool: &SqlitePool,
    prefs: &Config,
    limit: usize,
    recognizer: &dyn ReceiptRecognizer,
) -> Result<OcrReport, ReceiptsError> {
    let config = OcrConfig::from_prefs(prefs);
    let limit = limit.clamp(1, 500) as i64;
    let pending: Vec<PendingReceipt> = sqlx::query_as(
        "SELECT id, image_path, batch_id FROM receipts WHERE status IN (?1, ?2) AND image_path IS NOT NULL AND (status = ?1 OR attempts < ?3) ORDER BY created_at LIMIT ?4",
    )
    .bind(RECEIPT_DOWNLOADED)
    .bind(RECEIPT_OCR_FAILED)
    .bind(MAX_OCR_ATTEMPTS)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    let mut report = OcrReport::default();
    for receipt in pending {
        report.scanned += 1;
        let image = Path::new(&receipt.image_path);
        if !image.is_file() {
            let message = format!("image file not found: {}", receipt.image_path);
            mark_failed(pool, &receipt, &message).await?;
            report.failed += 1;
            report.outcomes.push(ReceiptOcrOutcome {
                receipt_id: receipt.id.clone(),
                status: RECEIPT_OCR_FAILED.to_string(),
                confidence: None,
                error: Some(message),
            });
            continue;
        }
        match recognizer.recognize(image, &config).await {
            Ok(envelope) => {
                let status = if requires_review(&envelope.receipt, prefs.ocr.min_confidence) {
                    RECEIPT_NEEDS_REVIEW
                } else {
                    RECEIPT_RECOGNIZED
                };
                store_success(pool, &receipt.id, status, &envelope).await?;
                if status == RECEIPT_RECOGNIZED {
                    report.recognized += 1;
                } else {
                    report.needs_review += 1;
                }
                report.outcomes.push(ReceiptOcrOutcome {
                    receipt_id: receipt.id.clone(),
                    status: status.to_string(),
                    confidence: Some(envelope.receipt.overall_confidence),
                    error: None,
                });
            }
            Err(error) => {
                let message = error.to_string();
                mark_failed(pool, &receipt, &message).await?;
                report.failed += 1;
                report.outcomes.push(ReceiptOcrOutcome {
                    receipt_id: receipt.id.clone(),
                    status: RECEIPT_OCR_FAILED.to_string(),
                    confidence: None,
                    error: Some(message),
                });
            }
        }
        if let Some(batch_id) = &receipt.batch_id {
            refresh_batch_status(pool, batch_id).await?;
        }
    }
    Ok(report)
}

fn requires_review(receipt: &RecognizedReceipt, min_confidence: f64) -> bool {
    if receipt.overall_confidence < min_confidence {
        return true;
    }
    receipt.warnings.iter().any(|warning| {
        warning.starts_with("low_confidence")
            || warning == "total_missing"
            || warning == "date_missing"
            || warning == "items_missing"
            || warning == "qr_total_mismatch"
            || warning == "qr_incomplete"
    })
}

async fn store_success(
    pool: &SqlitePool,
    receipt_id: &str,
    status: &str,
    envelope: &RecognizedReceiptEnvelope,
) -> Result<(), ReceiptsError> {
    let receipt = &envelope.receipt;
    let json = serde_json::to_string(envelope)?;
    let now = chrono::Utc::now().to_rfc3339();
    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE receipts SET image_sha256 = ?1, image_phash = ?2, qr_fn = ?3, qr_i = ?4, qr_fp = ?5, merchant = ?6, inn = ?7, purchased_at = ?8, total = ?9, currency = ?10, status = ?11, confidence = ?12, payment_type = ?13, ocr_json = ?14, error = NULL, updated_at = ?15 WHERE id = ?16",
    )
    .bind(&receipt.image_sha256)
    .bind(&receipt.image_phash)
    .bind(receipt.qr.as_ref().and_then(|qr| qr.fn_number.as_deref()))
    .bind(receipt.qr.as_ref().and_then(|qr| qr.receipt_id.as_deref()))
    .bind(receipt.qr.as_ref().and_then(|qr| qr.fiscal_sign.as_deref()))
    .bind(&receipt.merchant)
    .bind(&receipt.inn)
    .bind(&receipt.purchased_at)
    .bind(receipt.total)
    .bind(&receipt.currency)
    .bind(status)
    .bind(receipt.overall_confidence)
    .bind(&receipt.payment_type)
    .bind(&json)
    .bind(&now)
    .bind(receipt_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM receipt_items WHERE receipt_id = ?1")
        .bind(receipt_id)
        .execute(&mut *tx)
        .await?;
    for item in &receipt.items {
        insert_item(&mut tx, receipt_id, item).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn insert_item(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    receipt_id: &str,
    item: &ReceiptItem,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO receipt_items (id, receipt_id, name_raw, name_normalized, qty, price, sum, confidence) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(receipt_id)
    .bind(&item.name_raw)
    .bind(&item.name_normalized)
    .bind(item.qty)
    .bind(item.price)
    .bind(item.sum)
    .bind(item.confidence)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn mark_failed(
    pool: &SqlitePool,
    receipt: &PendingReceipt,
    message: &str,
) -> Result<(), ReceiptsError> {
    sqlx::query(
        "UPDATE receipts SET status = ?1, error = ?2, updated_at = ?3, attempts = attempts + 1 WHERE id = ?4",
    )
        .bind(RECEIPT_OCR_FAILED)
        .bind(message)
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(&receipt.id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn refresh_batch_status(pool: &SqlitePool, batch_id: &str) -> Result<(), ReceiptsError> {
    let current: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT status, error FROM import_batches WHERE batch_id = ?1")
            .bind(batch_id)
            .fetch_optional(pool)
            .await?;
    let Some((current, batch_error)) = current else {
        return Ok(());
    };
    if current == STATUS_MANUAL_ENTRY || current == crate::import::STATUS_CLOUD_DELETED {
        return Ok(());
    }
    let statuses: Vec<String> =
        sqlx::query_scalar("SELECT status FROM receipts WHERE batch_id = ?1")
            .bind(batch_id)
            .fetch_all(pool)
            .await?;
    if statuses.is_empty() || statuses.iter().any(|status| status == RECEIPT_DOWNLOADED) {
        return Ok(());
    }
    let needs_review = batch_error.is_some()
        || statuses
            .iter()
            .any(|status| status == RECEIPT_NEEDS_REVIEW || status == RECEIPT_OCR_FAILED);
    let status = if needs_review {
        STATUS_NEEDS_REVIEW
    } else {
        STATUS_RECOGNIZED
    };
    sqlx::query("UPDATE import_batches SET status = ?1, updated_at = ?2 WHERE batch_id = ?3")
        .bind(status)
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(batch_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list(
    pool: &SqlitePool,
    status: Option<&str>,
) -> Result<Vec<ReceiptRow>, ReceiptsError> {
    let rows = match status {
        Some(status) => {
            sqlx::query_as::<_, ReceiptRow>(
                "SELECT id, image_sha256, image_phash, qr_fn, qr_i, qr_fp, merchant, inn, purchased_at, total, currency, status, source_device, batch_id, confidence, created_at, image_path, payment_type, error, updated_at, attempts, dedup_key, duplicate_of, transaction_id, match_json, matched_at FROM receipts WHERE status = ?1 ORDER BY created_at DESC",
            )
            .bind(status)
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query_as::<_, ReceiptRow>(
                "SELECT id, image_sha256, image_phash, qr_fn, qr_i, qr_fp, merchant, inn, purchased_at, total, currency, status, source_device, batch_id, confidence, created_at, image_path, payment_type, error, updated_at, attempts, dedup_key, duplicate_of, transaction_id, match_json, matched_at FROM receipts ORDER BY created_at DESC",
            )
            .fetch_all(pool)
            .await?
        }
    };
    Ok(rows)
}

pub async fn items(
    pool: &SqlitePool,
    receipt_id: &str,
) -> Result<Vec<ReceiptItemRow>, ReceiptsError> {
    Ok(sqlx::query_as::<_, ReceiptItemRow>(
        "SELECT id, receipt_id, name_raw, name_normalized, qty, price, sum, category_id, confidence, matched_transaction_id FROM receipt_items WHERE receipt_id = ?1 ORDER BY id",
    )
    .bind(receipt_id)
    .fetch_all(pool)
    .await?)
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<ReceiptRow, ReceiptsError> {
    sqlx::query_as::<_, ReceiptRow>(
        "SELECT id, image_sha256, image_phash, qr_fn, qr_i, qr_fp, merchant, inn, purchased_at, total, currency, status, source_device, batch_id, confidence, created_at, image_path, payment_type, error, updated_at, attempts, dedup_key, duplicate_of, transaction_id, match_json, matched_at FROM receipts WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| ReceiptsError::Unknown(id.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocr::{QrData, ReceiptItem};

    struct FakeRecognizer {
        result: Result<RecognizedReceiptEnvelope, String>,
    }

    #[async_trait::async_trait]
    impl ReceiptRecognizer for FakeRecognizer {
        async fn recognize(
            &self,
            _image: &Path,
            _config: &OcrConfig,
        ) -> Result<RecognizedReceiptEnvelope, OcrError> {
            self.result.clone().map_err(OcrError::Python)
        }
    }

    fn envelope(confidence: f64, warnings: Vec<String>) -> RecognizedReceiptEnvelope {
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
                image_sha256: "0".repeat(64),
                image_phash: "0".repeat(16),
                overall_confidence: confidence,
                field_confidence: None,
                warnings,
                preprocess_steps: vec![],
            },
        }
    }

    async fn setup() -> (tempfile::TempDir, SqlitePool, String, String) {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        let image = dir.path().join("receipt.jpg");
        std::fs::write(&image, b"image").unwrap();
        sqlx::query(
            "INSERT INTO import_batches (batch_id, device_id, received_at, status, manifest_sha) VALUES ('batch-1', 'dev-1', '2026-12-08T20:00:00Z', 'ocr_pending', 'sha')",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO receipts (id, status, source_device, batch_id, created_at, image_path) VALUES ('receipt-1', 'downloaded', 'dev-1', 'batch-1', '2026-12-08T20:00:00Z', ?1)",
        )
        .bind(image.to_string_lossy().to_string())
        .execute(&pool)
        .await
        .unwrap();
        (dir, pool, "receipt-1".to_string(), "batch-1".to_string())
    }

    #[tokio::test]
    async fn high_confidence_receipt_is_recognized_with_items() {
        let (_dir, pool, receipt_id, batch_id) = setup().await;
        let fake = FakeRecognizer {
            result: Ok(envelope(0.9, vec![])),
        };
        let report = process_with(&pool, &Config::default(), 10, &fake)
            .await
            .unwrap();
        assert_eq!(report.recognized, 1);
        assert_eq!(report.failed, 0);
        let row = list(&pool, Some("recognized")).await.unwrap();
        assert_eq!(row.len(), 1);
        assert_eq!(row[0].merchant.as_deref(), Some("Магнит"));
        assert_eq!(row[0].qr_fn.as_deref(), Some("9289000100123456"));
        assert_eq!(items(&pool, &receipt_id).await.unwrap().len(), 1);
        let batch: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = ?1")
                .bind(&batch_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(batch, STATUS_RECOGNIZED);
    }

    #[tokio::test]
    async fn low_confidence_goes_to_needs_review() {
        let (_dir, pool, _receipt_id, batch_id) = setup().await;
        let fake = FakeRecognizer {
            result: Ok(envelope(0.3, vec!["low_confidence_total".to_string()])),
        };
        let report = process_with(&pool, &Config::default(), 10, &fake)
            .await
            .unwrap();
        assert_eq!(report.needs_review, 1);
        let batch: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = ?1")
                .bind(&batch_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(batch, STATUS_NEEDS_REVIEW);
    }

    #[tokio::test]
    async fn multiple_receipts_aggregate_batch_status() {
        let (dir, pool, _receipt_id, batch_id) = setup().await;
        let second = dir.path().join("receipt-2.jpg");
        std::fs::write(&second, b"image-2").unwrap();
        sqlx::query(
            "INSERT INTO receipts (id, status, source_device, batch_id, created_at, image_path) VALUES ('receipt-2', 'downloaded', 'dev-1', ?1, '2026-12-08T20:01:00Z', ?2)",
        )
        .bind(&batch_id)
        .bind(second.to_string_lossy().to_string())
        .execute(&pool)
        .await
        .unwrap();
        let fake = FakeRecognizer {
            result: Ok(envelope(0.9, vec![])),
        };
        let report = process_with(&pool, &Config::default(), 10, &fake)
            .await
            .unwrap();
        assert_eq!(report.recognized, 2);
        let status: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = ?1")
                .bind(&batch_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, STATUS_RECOGNIZED);
        let items: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM receipt_items")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(items, 2);
    }

    #[tokio::test]
    async fn qr_total_mismatch_forces_needs_review() {
        let (_dir, pool, _receipt_id, _batch_id) = setup().await;
        let fake = FakeRecognizer {
            result: Ok(envelope(0.9, vec!["qr_total_mismatch".to_string()])),
        };
        let report = process_with(&pool, &Config::default(), 10, &fake)
            .await
            .unwrap();
        assert_eq!(report.needs_review, 1);
        assert_eq!(report.recognized, 0);
    }

    #[tokio::test]
    async fn missing_image_and_idempotent_reprocessing() {
        let (dir, pool, _receipt_id, _batch_id) = setup().await;
        let image = dir.path().join("receipt.jpg");
        std::fs::remove_file(&image).unwrap();
        let fake = FakeRecognizer {
            result: Ok(envelope(0.9, vec![])),
        };
        let report = process_with(&pool, &Config::default(), 10, &fake)
            .await
            .unwrap();
        assert_eq!(report.failed, 1);
        let row = list(&pool, Some(RECEIPT_OCR_FAILED)).await.unwrap();
        assert!(row[0].error.as_deref().unwrap_or("").contains("not found"));
    }

    #[tokio::test]
    async fn recognized_receipt_is_not_reprocessed() {
        let (_dir, pool, _receipt_id, _batch_id) = setup().await;
        let fake = FakeRecognizer {
            result: Ok(envelope(0.9, vec![])),
        };
        let first = process_with(&pool, &Config::default(), 10, &fake)
            .await
            .unwrap();
        assert_eq!(first.scanned, 1);
        let second = process_with(&pool, &Config::default(), 10, &fake)
            .await
            .unwrap();
        assert_eq!(second.scanned, 0);
        let items: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM receipt_items")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(items, 1);
    }

    #[tokio::test]
    async fn ocr_failed_is_retried_only_until_limit() {
        let (_dir, pool, _receipt_id, _batch_id) = setup().await;
        let fake = FakeRecognizer {
            result: Err("tesseract failed".to_string()),
        };
        for _ in 0..MAX_OCR_ATTEMPTS {
            let report = process_with(&pool, &Config::default(), 10, &fake)
                .await
                .unwrap();
            assert_eq!(report.failed, 1);
        }
        let report = process_with(&pool, &Config::default(), 10, &fake)
            .await
            .unwrap();
        assert_eq!(report.scanned, 0, "attempts limit was not enforced");
    }

    #[tokio::test]
    async fn batch_error_forces_needs_review_after_ocr() {
        let (_dir, pool, _receipt_id, batch_id) = setup().await;
        sqlx::query("UPDATE import_batches SET error = 'bad expense line' WHERE batch_id = ?1")
            .bind(&batch_id)
            .execute(&pool)
            .await
            .unwrap();
        let fake = FakeRecognizer {
            result: Ok(envelope(0.9, vec![])),
        };
        process_with(&pool, &Config::default(), 10, &fake)
            .await
            .unwrap();
        let status: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = ?1")
                .bind(&batch_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, STATUS_NEEDS_REVIEW);
    }

    #[tokio::test]
    async fn ocr_error_marks_failed_and_batch_needs_review() {
        let (_dir, pool, _receipt_id, batch_id) = setup().await;
        let fake = FakeRecognizer {
            result: Err("tesseract not found".to_string()),
        };
        let report = process_with(&pool, &Config::default(), 10, &fake)
            .await
            .unwrap();
        assert_eq!(report.failed, 1);
        let row = list(&pool, Some(RECEIPT_OCR_FAILED)).await.unwrap();
        assert_eq!(
            row[0].error.as_deref(),
            Some("python OCR error: tesseract not found")
        );
        let batch: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = ?1")
                .bind(&batch_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(batch, STATUS_NEEDS_REVIEW);
    }
}
