//! PC-импорт (FR-IMP-01..03, FR-CLD-05..07): скачивание inbox-батчей,
//! валидация manifest/sha256, дедуп, state machine §8.4, двухфазное удаление.
//!
//! Состояния батча (`import_batches.status`):
//! `downloaded` → `validated` → `ocr_pending` (фото ждут OCR Спринта 5)
//! → `committed` → `cloud_deleted`; транспортные сбои → `retry_queue`,
//! ошибки валидации/исчерпание попыток → `manual_entry`.
//!
//! Спринт 4 импортирует ручные позиции (`expenses.jsonl`) и складывает фото
//! в локальный inbox (`<data_dir>/inbox/<device>/<batch>/`), создавая
//! `receipts.status='downloaded'`. Облачные файлы фото-батчей не удаляются
//! до OCR-коммита (Спринт 5); батчи без фото проходят двухфазное удаление.

use crate::accounts;
use crate::cloud::{self, CloudProvider, CLOUD_ROOT};
use crate::config::Config;
use crate::money;
use crate::payees;
use crate::rates;
use chrono::{DateTime, NaiveDate};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const INBOX_DIR: &str = "inbox";
pub const MANIFEST_FILE: &str = "manifest.json";
pub const EXPENSES_FILE: &str = "expenses.jsonl";
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
pub const EXPENSE_SCHEMA_VERSION: u32 = 1;
pub const NOTES_FILE: &str = "notes.jsonl";
pub const NOTE_SCHEMA_VERSION: u32 = 1;
/// Защита от OOM при чтении облачных файлов (фото Android ~1–5 МБ).
pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_BATCH_FILES: usize = 200;
const MAX_JSONL_LINE_BYTES: usize = 16 * 1024;

pub const STATUS_DOWNLOADED: &str = "downloaded";
pub const STATUS_VALIDATED: &str = "validated";
pub const STATUS_OCR_PENDING: &str = "ocr_pending";
pub const STATUS_RECOGNIZED: &str = "recognized";
pub const STATUS_NEEDS_REVIEW: &str = "needs_review";
pub const STATUS_COMMITTED: &str = "committed";
pub const STATUS_CLOUD_DELETED: &str = "cloud_deleted";
pub const STATUS_RETRY_QUEUE: &str = "retry_queue";
pub const STATUS_MANUAL_ENTRY: &str = "manual_entry";
pub const FILE_STATUS_IMPORTED: &str = "imported";
pub const FILE_STATUS_DELETED: &str = "deleted";

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Cloud(#[from] cloud::CloudError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("import configuration error: {0}")]
    Config(String),
}

#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    /// Явный счёт для импортируемых расходов (флаг --account / config import.account_id).
    pub account_id: Option<String>,
    /// 0 — взять config import.max_attempts.
    pub max_attempts: u32,
}

#[derive(Debug, Default, Serialize)]
pub struct ImportReport {
    pub scanned_batches: usize,
    pub skipped_batches: usize,
    pub processed_batches: usize,
    pub imported_transactions: usize,
    pub duplicates: usize,
    pub deferred_photos: usize,
    pub errors: usize,
    pub deleted_batches: usize,
    pub batches: Vec<BatchReport>,
}

#[derive(Debug, Serialize)]
pub struct BatchReport {
    pub batch_id: String,
    pub device_id: String,
    pub status: String,
    pub transactions: usize,
    pub duplicates: usize,
    pub photos: usize,
    pub deferred_photos: usize,
    pub error: Option<String>,
}

/// Контракт manifest.json (ТЗ §7.1).
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub batch_id: String,
    pub device_id: String,
    #[serde(default)]
    pub member_id: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub app_version: Option<String>,
    #[serde(default)]
    pub items: Vec<ManifestItem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ManifestItem {
    #[serde(rename = "type")]
    pub kind: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
    #[serde(default)]
    pub mime: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct NoteDocumentLine {
    schema_version: u32,
    #[serde(rename = "type")]
    kind: String,
    doc_id: String,
    #[serde(default)]
    parent_id: Option<String>,
    #[serde(default)]
    note_id: Option<String>,
    #[serde(default)]
    note_title: Option<String>,
    amount: f64,
    currency: String,
    date: String,
    #[serde(default)]
    created_at: Option<String>,
    #[serde(default)]
    group: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    items: Vec<NoteDocumentItem>,
}

#[derive(Debug, Clone, Deserialize)]
struct NoteDocumentItem {
    name: String,
}

#[derive(Debug, Clone)]
struct NormalizedNoteDocument {
    doc_id: String,
    kind: String,
    parent_id: Option<String>,
    note_id: Option<String>,
    note_title: Option<String>,
    amount: f64,
    currency: String,
    date: String,
    created_at: String,
    group_name: Option<String>,
    tags_json: String,
    items_json: String,
    item_names: Vec<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct NoteParentRow {
    transaction_id: String,
    currency: String,
    note_id: Option<String>,
    note_title: Option<String>,
    group_name: Option<String>,
    tags_json: String,
    items_json: String,
}

/// Контракт expenses.jsonl (ТЗ §7.2).
#[derive(Debug, Clone, Deserialize)]
pub struct ExpenseLine {
    pub schema_version: u32,
    pub client_tx_id: String,
    #[serde(default)]
    pub member_id: Option<String>,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    pub amount: f64,
    pub currency: String,
    pub date: String,
    #[serde(default)]
    pub category_hint: Option<String>,
    #[serde(default)]
    pub payee_hint: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
}

#[derive(Debug, Clone)]
struct NormalizedExpense {
    client_tx_id: String,
    kind: String,
    amount: f64,
    currency: String,
    date: String,
    category_hint: Option<String>,
    payee_hint: Option<String>,
    comment: Option<String>,
}

#[derive(Debug, Clone)]
struct PreparedExpense {
    line: NormalizedExpense,
    account_id: String,
    category_id: Option<String>,
    fx_rate: f64,
}

#[derive(Debug, sqlx::FromRow)]
struct BatchRow {
    device_id: String,
    status: String,
    manifest_sha: String,
    attempts: i64,
    error: Option<String>,
}

struct Context<'a> {
    pool: &'a SqlitePool,
    provider: &'a dyn CloudProvider,
    data_dir: &'a Path,
    base: &'a str,
    account_id: Option<&'a str>,
    max_attempts: u32,
}

/// Один проход импорта: сканирует `<root>/home-finance/inbox` и обрабатывает батчи.
pub async fn run_once(
    pool: &SqlitePool,
    provider: &dyn CloudProvider,
    data_dir: &Path,
    prefs: &Config,
    options: &ImportOptions,
) -> Result<ImportReport, ImportError> {
    let max_attempts = if options.max_attempts > 0 {
        options.max_attempts
    } else {
        prefs.import.max_attempts.max(1)
    };
    let account_id = options
        .account_id
        .clone()
        .or_else(|| prefs.import.account_id.clone());
    let ctx = Context {
        pool,
        provider,
        data_dir,
        base: &prefs.general.base_currency,
        account_id: account_id.as_deref(),
        max_attempts,
    };

    let mut report = ImportReport::default();
    let inbox = format!("{CLOUD_ROOT}/{INBOX_DIR}");
    let devices = provider.list(&inbox).await?;
    for device in devices.iter().filter(|entry| entry.is_dir) {
        if cloud::validate_entry_name(&device.name).is_err() {
            report.errors += 1;
            report.batches.push(BatchReport {
                batch_id: String::new(),
                device_id: device.name.clone(),
                status: STATUS_MANUAL_ENTRY.to_string(),
                transactions: 0,
                duplicates: 0,
                photos: 0,
                deferred_photos: 0,
                error: Some("unsafe device directory name".to_string()),
            });
            continue;
        }
        let device_dir = format!("{inbox}/{}", device.name);
        let batches = provider.list(&device_dir).await?;
        for batch in batches.iter().filter(|entry| entry.is_dir) {
            report.scanned_batches += 1;
            if cloud::validate_entry_name(&batch.name).is_err() {
                report.errors += 1;
                report.batches.push(BatchReport {
                    batch_id: batch.name.clone(),
                    device_id: device.name.clone(),
                    status: STATUS_MANUAL_ENTRY.to_string(),
                    transactions: 0,
                    duplicates: 0,
                    photos: 0,
                    deferred_photos: 0,
                    error: Some("unsafe batch directory name".to_string()),
                });
                continue;
            }
            match process_batch(&ctx, &device.name, &batch.name).await {
                Ok(Some(outcome)) => {
                    report.processed_batches += 1;
                    report.imported_transactions += outcome.report.transactions;
                    report.duplicates += outcome.report.duplicates;
                    report.deferred_photos += outcome.report.deferred_photos;
                    if outcome.deleted {
                        report.deleted_batches += 1;
                    }
                    if outcome.report.error.is_some() {
                        report.errors += 1;
                    }
                    report.batches.push(outcome.report);
                }
                Ok(None) => report.skipped_batches += 1,
                Err(error) => {
                    report.errors += 1;
                    report.batches.push(BatchReport {
                        batch_id: batch.name.clone(),
                        device_id: device.name.clone(),
                        status: "error".to_string(),
                        transactions: 0,
                        duplicates: 0,
                        photos: 0,
                        deferred_photos: 0,
                        error: Some(error.to_string()),
                    });
                }
            }
        }
        // Если после обработки устройство опустело (в т.ч. остались каталоги
        // от старых версий) — убираем его; неудача здесь не влияет на отчёт.
        let _ = provider.delete_empty_dir(&device_dir).await;
    }
    let _ = provider.delete_empty_dir(&inbox).await;
    Ok(report)
}

struct Outcome {
    report: BatchReport,
    deleted: bool,
}

#[allow(clippy::too_many_lines)]
async fn process_batch(
    ctx: &Context<'_>,
    device: &str,
    batch: &str,
) -> Result<Option<Outcome>, ImportError> {
    let existing = fetch_batch(ctx.pool, batch).await?;
    if let Some(row) = &existing {
        if row.device_id != device {
            let message = format!(
                "batch_id collision: stored device {} != folder device {device}",
                row.device_id
            );
            mark_manual(
                ctx.pool,
                batch,
                device,
                &row.manifest_sha,
                &message,
                row.attempts,
            )
            .await?;
            return Ok(Some(simple_outcome(
                batch,
                device,
                STATUS_MANUAL_ENTRY,
                Some(message),
            )));
        }
        match row.status.as_str() {
            STATUS_CLOUD_DELETED => {
                // После старого удаления файлов каталоги могли остаться пустыми —
                // подчищаем их без изменения статуса и отчёта (best-effort).
                let _ = prune_empty_cloud_dirs(ctx.provider, device, batch).await;
                return Ok(None);
            }
            STATUS_OCR_PENDING | STATUS_MANUAL_ENTRY | STATUS_RECOGNIZED | STATUS_NEEDS_REVIEW => {
                return Ok(None);
            }
            STATUS_COMMITTED => {
                return finalize_delete(ctx, row, device, batch).await.map(Some);
            }
            STATUS_RETRY_QUEUE if row.attempts as u32 >= ctx.max_attempts => {
                let message = format!(
                    "retry attempts exhausted ({}): {}",
                    row.attempts,
                    row.error.as_deref().unwrap_or("unknown error")
                );
                mark_manual(
                    ctx.pool,
                    batch,
                    device,
                    &row.manifest_sha,
                    &message,
                    row.attempts,
                )
                .await?;
                return Ok(Some(simple_outcome(
                    batch,
                    device,
                    STATUS_MANUAL_ENTRY,
                    Some(message),
                )));
            }
            _ => {}
        }
    }

    let manifest_path = cloud_path(device, batch, MANIFEST_FILE);
    let raw_manifest = match ctx.provider.get(&manifest_path).await {
        Ok(bytes) => bytes,
        Err(cloud::CloudError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            // Manifest пишется последним: незавершённый батч ещё не виден.
            return Ok(None);
        }
        Err(error) => {
            let attempts = existing.as_ref().map_or(1, |row| row.attempts + 1);
            let sha = existing
                .as_ref()
                .map(|row| row.manifest_sha.as_str())
                .unwrap_or("");
            mark_retry(
                ctx.pool,
                batch,
                device,
                sha,
                &format!("manifest download failed: {error}"),
                attempts,
            )
            .await?;
            return Ok(Some(simple_outcome(
                batch,
                device,
                STATUS_RETRY_QUEUE,
                Some(error.to_string()),
            )));
        }
    };
    if raw_manifest.len() as u64 > MAX_FILE_BYTES {
        let message = "manifest is too large".to_string();
        mark_manual(ctx.pool, batch, device, "", &message, 0).await?;
        return Ok(Some(simple_outcome(
            batch,
            device,
            STATUS_MANUAL_ENTRY,
            Some(message),
        )));
    }
    let manifest_sha = sha256_hex(&raw_manifest);
    let manifest: Manifest = match serde_json::from_slice(&raw_manifest) {
        Ok(manifest) => manifest,
        Err(error) => {
            let message = format!("manifest parse error: {error}");
            mark_manual(ctx.pool, batch, device, &manifest_sha, &message, 0).await?;
            return Ok(Some(simple_outcome(
                batch,
                device,
                STATUS_MANUAL_ENTRY,
                Some(message),
            )));
        }
    };
    if let Err(message) = validate_manifest(&manifest, device, batch) {
        mark_manual(ctx.pool, batch, device, &manifest_sha, &message, 0).await?;
        return Ok(Some(simple_outcome(
            batch,
            device,
            STATUS_MANUAL_ENTRY,
            Some(message),
        )));
    }

    // attempts не сбрасываем: crash между resume и повторной ошибкой не должен
    // обнулять счётчик retry (см. ревью С4, m1). Успешный импорт сбросит его в 0.
    let resume_attempts = existing.as_ref().map_or(0, |row| row.attempts);
    upsert_batch(
        ctx.pool,
        batch,
        device,
        STATUS_DOWNLOADED,
        &manifest_sha,
        None,
        resume_attempts,
        Some(&manifest),
    )
    .await?;

    let local_dir = local_batch_dir(ctx.data_dir, device, batch);
    let mut downloaded: Vec<(ManifestItem, Vec<u8>, String)> = Vec::new();
    for item in &manifest.items {
        let remote = cloud_path(device, batch, &item.file);
        let bytes = match ctx.provider.get(&remote).await {
            Ok(bytes) => bytes,
            Err(error) => {
                let attempts = existing.as_ref().map_or(1, |row| row.attempts + 1);
                let message = format!("download {} failed: {error}", item.file);
                mark_retry(ctx.pool, batch, device, &manifest_sha, &message, attempts).await?;
                upsert_import_file(
                    ctx.pool,
                    batch,
                    item,
                    None,
                    STATUS_RETRY_QUEUE,
                    Some(&message),
                )
                .await?;
                return Ok(Some(simple_outcome(
                    batch,
                    device,
                    STATUS_RETRY_QUEUE,
                    Some(message),
                )));
            }
        };
        if bytes.len() as u64 != item.size {
            let message = format!(
                "size mismatch for {}: manifest {} != downloaded {}",
                item.file,
                item.size,
                bytes.len()
            );
            mark_manual(ctx.pool, batch, device, &manifest_sha, &message, 0).await?;
            return Ok(Some(simple_outcome(
                batch,
                device,
                STATUS_MANUAL_ENTRY,
                Some(message),
            )));
        }
        if !manifest_sha_matches(&bytes, &item.sha256) {
            let message = format!("sha256 mismatch for {}", item.file);
            mark_manual(ctx.pool, batch, device, &manifest_sha, &message, 0).await?;
            return Ok(Some(simple_outcome(
                batch,
                device,
                STATUS_MANUAL_ENTRY,
                Some(message),
            )));
        }
        let local_path = local_dir.join(&item.file);
        write_atomic(&local_path, &bytes).await?;
        let local_string = local_path.to_string_lossy().to_string();
        upsert_import_file(
            ctx.pool,
            batch,
            item,
            Some(&local_string),
            STATUS_DOWNLOADED,
            None,
        )
        .await?;
        downloaded.push((item.clone(), bytes, local_string));
    }
    upsert_batch(
        ctx.pool,
        batch,
        device,
        STATUS_VALIDATED,
        &manifest_sha,
        None,
        resume_attempts,
        Some(&manifest),
    )
    .await?;

    let photo_count = downloaded
        .iter()
        .filter(|(item, _, _)| item.kind == "photo")
        .count();
    let mut expense_lines: Vec<NormalizedExpense> = Vec::new();
    let mut line_errors: Vec<String> = Vec::new();
    let mut duplicates: usize = 0;
    let mut seen_clients: HashSet<String> = HashSet::new();
    let mut expense_file_name: Option<String> = None;

    for (item, bytes, _) in &downloaded {
        if item.kind != "expense" {
            continue;
        }
        expense_file_name = Some(item.file.clone());
        let text = match std::str::from_utf8(bytes) {
            Ok(text) => text,
            Err(_) => {
                line_errors.push(format!("{} is not valid UTF-8", item.file));
                continue;
            }
        };
        for (number, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            if line.len() > MAX_JSONL_LINE_BYTES {
                line_errors.push(format!(
                    "{}:{} line is too long ({} bytes)",
                    item.file,
                    number + 1,
                    line.len()
                ));
                continue;
            }
            let parsed: ExpenseLine = match serde_json::from_str(line) {
                Ok(parsed) => parsed,
                Err(error) => {
                    line_errors.push(format!("{}:{} parse error: {error}", item.file, number + 1));
                    continue;
                }
            };
            match normalize_expense(&parsed, &manifest.device_id) {
                Ok(line) => {
                    if !seen_clients.insert(line.client_tx_id.clone()) {
                        duplicates += 1;
                        continue;
                    }
                    if transaction_exists(ctx.pool, &manifest.device_id, &line.client_tx_id).await?
                    {
                        duplicates += 1;
                        continue;
                    }
                    expense_lines.push(line);
                }
                Err(message) => {
                    line_errors.push(format!("{}:{} {message}", item.file, number + 1));
                }
            }
        }
    }

    let mut prepared: Vec<PreparedExpense> = Vec::new();
    for line in expense_lines {
        let account_id = match resolve_account(ctx.pool, ctx.account_id, &line.currency).await {
            Ok(Some(account_id)) => account_id,
            Ok(None) => {
                line_errors.push(format!(
                    "{}: no active {} account for {:.2} {}",
                    line.client_tx_id, line.currency, line.amount, line.currency
                ));
                continue;
            }
            Err(message) => {
                line_errors.push(format!("{}: {message}", line.client_tx_id));
                continue;
            }
        };
        let category_id =
            match resolve_category(ctx.pool, &line.kind, line.category_hint.as_deref()).await {
                Ok(id) => id,
                Err(error) => {
                    line_errors.push(format!(
                        "{}: category lookup failed: {error}",
                        line.client_tx_id
                    ));
                    continue;
                }
            };
        let date = match rates::parse_date(&line.date) {
            Ok(date) => date,
            Err(error) => {
                line_errors.push(format!("{}: {error}", line.client_tx_id));
                continue;
            }
        };
        let fx_rate = match rates::rate_on(ctx.pool, ctx.base, &line.currency, date).await {
            Ok(rate) => rate,
            Err(error) => {
                line_errors.push(format!("{}: rate unavailable: {error}", line.client_tx_id));
                continue;
            }
        };
        prepared.push(PreparedExpense {
            line,
            account_id,
            category_id,
            fx_rate: money::round_rate(fx_rate),
        });
    }

    // notes.jsonl: покупки из заметок и корректировки их суммы (FR-AND, notes).
    let mut note_docs: Vec<NormalizedNoteDocument> = Vec::new();
    let mut note_file_name: Option<String> = None;
    for (item, bytes, _) in &downloaded {
        if item.kind != "note" {
            continue;
        }
        note_file_name = Some(item.file.clone());
        let text = match std::str::from_utf8(bytes) {
            Ok(text) => text,
            Err(_) => {
                line_errors.push(format!("{} is not valid UTF-8", item.file));
                continue;
            }
        };
        for (number, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            if line.len() > MAX_JSONL_LINE_BYTES {
                line_errors.push(format!(
                    "{}:{} line is too long ({} bytes)",
                    item.file,
                    number + 1,
                    line.len()
                ));
                continue;
            }
            let parsed: NoteDocumentLine = match serde_json::from_str(line) {
                Ok(parsed) => parsed,
                Err(error) => {
                    line_errors.push(format!("{}:{} parse error: {error}", item.file, number + 1));
                    continue;
                }
            };
            match normalize_note_document(&parsed) {
                Ok(doc) => note_docs.push(doc),
                Err(message) => {
                    line_errors.push(format!("{}:{} {message}", item.file, number + 1));
                }
            }
        }
    }
    // В одном батче покупка должна быть применена раньше своей корректировки.
    note_docs.sort_by_key(|doc| if doc.kind == "purchase" { 0u8 } else { 1u8 });

    let mut note_purchase_context: HashMap<String, (String, f64)> = HashMap::new();
    for doc in &note_docs {
        if doc.kind != "purchase" {
            continue;
        }
        let account_id = match resolve_account(ctx.pool, ctx.account_id, &doc.currency).await {
            Ok(Some(account_id)) => account_id,
            Ok(None) => {
                line_errors.push(format!(
                    "note {}: no active {} account for {:.2} {}",
                    doc.doc_id, doc.currency, doc.amount, doc.currency
                ));
                continue;
            }
            Err(message) => {
                line_errors.push(format!("note {}: {message}", doc.doc_id));
                continue;
            }
        };
        let date = match rates::parse_date(&doc.date) {
            Ok(date) => date,
            Err(error) => {
                line_errors.push(format!("note {}: {error}", doc.doc_id));
                continue;
            }
        };
        let fx_rate = match rates::rate_on(ctx.pool, ctx.base, &doc.currency, date).await {
            Ok(rate) => rate,
            Err(error) => {
                line_errors.push(format!("note {}: rate unavailable: {error}", doc.doc_id));
                continue;
            }
        };
        note_purchase_context.insert(doc.doc_id.clone(), (account_id, money::round_rate(fx_rate)));
    }

    let now = chrono::Utc::now().to_rfc3339();
    let mut tx = ctx.pool.begin().await?;
    let mut imported = 0usize;
    for line in &prepared {
        let payee_id = match line.line.payee_hint.as_deref() {
            Some(hint) => resolve_payee(&mut tx, hint).await?,
            None => None,
        };
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO transactions (id, household_id, account_id, category_id, payee_id, type, amount, currency, fx_rate, date, comment, source_device, batch_id, client_tx_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        )
        .bind(&id)
        .bind(accounts::HOUSEHOLD_ID)
        .bind(&line.account_id)
        .bind(&line.category_id)
        .bind(&payee_id)
        .bind(&line.line.kind)
        .bind(line.line.amount)
        .bind(&line.line.currency)
        .bind(line.fx_rate)
        .bind(&line.line.date)
        .bind(&line.line.comment)
        .bind(device)
        .bind(batch)
        .bind(&line.line.client_tx_id)
        .bind(&now)
        .execute(&mut *tx)
        .await?;
        imported += 1;
    }

    for doc in &note_docs {
        let exists: Option<String> =
            sqlx::query_scalar("SELECT doc_id FROM note_documents WHERE doc_id = ?1")
                .bind(&doc.doc_id)
                .fetch_optional(&mut *tx)
                .await?;
        if exists.is_some() {
            duplicates += 1;
            continue;
        }
        if doc.kind == "purchase" {
            let Some((account_id, fx_rate)) = note_purchase_context.get(&doc.doc_id) else {
                continue;
            };
            let transaction_id = uuid::Uuid::new_v4().to_string();
            let comment = note_document_comment(doc);
            sqlx::query(
                "INSERT INTO transactions (id, household_id, account_id, category_id, payee_id, type, amount, currency, fx_rate, date, comment, source_device, batch_id, client_tx_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            )
            .bind(&transaction_id)
            .bind(accounts::HOUSEHOLD_ID)
            .bind(account_id)
            .bind(Option::<String>::None)
            .bind(Option::<String>::None)
            .bind("expense")
            .bind(doc.amount)
            .bind(&doc.currency)
            .bind(*fx_rate)
            .bind(&doc.date)
            .bind(&comment)
            .bind(device)
            .bind(batch)
            .bind(format!("note:{}", doc.doc_id))
            .bind(&now)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "INSERT INTO note_documents (doc_id, kind, parent_doc_id, transaction_id, note_id, note_title, amount, previous_amount, delta, currency, date, group_name, tags_json, items_json, source_device, batch_id, created_at, imported_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            )
            .bind(&doc.doc_id)
            .bind(&doc.kind)
            .bind(Option::<String>::None)
            .bind(&transaction_id)
            .bind(&doc.note_id)
            .bind(&doc.note_title)
            .bind(doc.amount)
            .bind(Option::<f64>::None)
            .bind(Option::<f64>::None)
            .bind(&doc.currency)
            .bind(&doc.date)
            .bind(&doc.group_name)
            .bind(&doc.tags_json)
            .bind(&doc.items_json)
            .bind(device)
            .bind(batch)
            .bind(&doc.created_at)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
            imported += 1;
        } else {
            let Some(parent_id) = doc.parent_id.as_deref() else {
                line_errors.push(format!("note {}: parent_id is missing", doc.doc_id));
                continue;
            };
            let parent: Option<NoteParentRow> = sqlx::query_as(
                "SELECT transaction_id, currency, note_id, note_title, group_name, tags_json, items_json FROM note_documents WHERE doc_id = ?1 AND kind = 'purchase' AND source_device = ?2",
            )
            .bind(parent_id)
            .bind(device)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(parent) = parent else {
                line_errors.push(format!(
                    "note {}: parent purchase {} not found",
                    doc.doc_id, parent_id
                ));
                continue;
            };
            if doc.currency != parent.currency {
                line_errors.push(format!(
                    "note {}: correction currency {} != purchase currency {}",
                    doc.doc_id, doc.currency, parent.currency
                ));
                continue;
            }
            let previous: f64 = sqlx::query_scalar(
                "SELECT amount + COALESCE((SELECT SUM(delta) FROM note_documents WHERE parent_doc_id = ?2), 0) FROM note_documents WHERE doc_id = ?1",
            )
            .bind(parent_id)
            .bind(parent_id)
            .fetch_one(&mut *tx)
            .await?;
            let previous = money::round_amount(previous, &parent.currency);
            let delta = money::round_amount(doc.amount - previous, &parent.currency);
            sqlx::query("UPDATE transactions SET amount = ?1 WHERE id = ?2")
                .bind(doc.amount)
                .bind(&parent.transaction_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "INSERT INTO note_documents (doc_id, kind, parent_doc_id, transaction_id, note_id, note_title, amount, previous_amount, delta, currency, date, group_name, tags_json, items_json, source_device, batch_id, created_at, imported_at) VALUES (?1, 'correction', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            )
            .bind(&doc.doc_id)
            .bind(parent_id)
            .bind(&parent.transaction_id)
            .bind(&parent.note_id)
            .bind(&parent.note_title)
            .bind(doc.amount)
            .bind(previous)
            .bind(delta)
            .bind(&parent.currency)
            .bind(&doc.date)
            .bind(&parent.group_name)
            .bind(&parent.tags_json)
            .bind(&parent.items_json)
            .bind(device)
            .bind(batch)
            .bind(&doc.created_at)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }
    }

    for (item, _, local_path) in downloaded
        .iter()
        .filter(|(item, _, _)| item.kind == "photo")
    {
        let receipt_id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT OR IGNORE INTO receipts (id, image_sha256, status, source_device, batch_id, created_at, image_path) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .bind(&receipt_id)
        .bind(&item.sha256)
        .bind(STATUS_DOWNLOADED)
        .bind(device)
        .bind(batch)
        .bind(&now)
        .bind(local_path)
        .execute(&mut *tx)
        .await?;
    }

    if let Some(file) = &expense_file_name {
        let (status, error) = if line_errors.is_empty() {
            (FILE_STATUS_IMPORTED, None)
        } else {
            (STATUS_MANUAL_ENTRY, Some(line_errors.join("; ")))
        };
        sqlx::query(
            "UPDATE import_files SET status = ?1, error = ?2, updated_at = ?3 WHERE batch_id = ?4 AND filename = ?5",
        )
        .bind(status)
        .bind(error)
        .bind(&now)
        .bind(batch)
        .bind(file)
        .execute(&mut *tx)
        .await?;
    }

    if let Some(file) = &note_file_name {
        let (status, error) = if line_errors.is_empty() {
            (FILE_STATUS_IMPORTED, None)
        } else {
            (STATUS_MANUAL_ENTRY, Some(line_errors.join("; ")))
        };
        sqlx::query(
            "UPDATE import_files SET status = ?1, error = ?2, updated_at = ?3 WHERE batch_id = ?4 AND filename = ?5",
        )
        .bind(status)
        .bind(error)
        .bind(&now)
        .bind(batch)
        .bind(file)
        .execute(&mut *tx)
        .await?;
    }

    let has_errors = !line_errors.is_empty();
    // Фото-батч уходит в ocr_pending даже при ошибках строк: фото должен забрать
    // OCR Спринта 5, а ошибки строк остаются в error и отчёте. Без фото — manual_entry.
    let status = if photo_count > 0 {
        STATUS_OCR_PENDING
    } else if has_errors {
        STATUS_MANUAL_ENTRY
    } else {
        STATUS_COMMITTED
    };
    let error_text = has_errors.then(|| line_errors.join("; "));
    sqlx::query(
        "UPDATE import_batches SET status = ?1, error = ?2, attempts = 0, updated_at = ?3 WHERE batch_id = ?4",
    )
    .bind(status)
    .bind(&error_text)
    .bind(&now)
    .bind(batch)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut report = outcome(batch, device, status, error_text);
    report.transactions = imported;
    report.duplicates = duplicates;
    report.photos = photo_count;
    // Фото всегда отложены до OCR Спринта 5, даже если батч ушёл в manual_entry.
    report.deferred_photos = photo_count;

    if status == STATUS_COMMITTED {
        if let Some(row) = fetch_batch(ctx.pool, batch).await? {
            let mut finalized = finalize_delete(ctx, &row, device, batch).await?;
            // phase 2 не должна терять счётчики уже закоммиченных позиций
            finalized.report.transactions = report.transactions;
            finalized.report.duplicates = report.duplicates;
            finalized.report.photos = report.photos;
            finalized.report.deferred_photos = report.deferred_photos;
            return Ok(Some(finalized));
        }
    }
    Ok(Some(Outcome {
        report,
        deleted: false,
    }))
}

async fn finalize_delete(
    ctx: &Context<'_>,
    row: &BatchRow,
    device: &str,
    batch: &str,
) -> Result<Outcome, ImportError> {
    let attempts = row.attempts + 1;
    if attempts as u32 > ctx.max_attempts {
        let message = format!(
            "cloud delete attempts exhausted ({}): {}",
            attempts,
            row.error.as_deref().unwrap_or("unknown error")
        );
        mark_manual(
            ctx.pool,
            batch,
            device,
            &row.manifest_sha,
            &message,
            attempts,
        )
        .await?;
        return Ok(simple_outcome(
            batch,
            device,
            STATUS_MANUAL_ENTRY,
            Some(message),
        ));
    }
    // Двухфазность: коммит в БД уже есть; файлы удаляем первыми, manifest — последним,
    // чтобы прерванное удаление не оставило полу-видимый батч.
    let mut files: Vec<String> = sqlx::query_scalar(
        "SELECT filename FROM import_files WHERE batch_id = ?1 ORDER BY filename",
    )
    .bind(batch)
    .fetch_all(ctx.pool)
    .await?;
    if files.is_empty() {
        // crash/legacy-батч: import_files мог не сохраниться — удаляем всё из каталога
        let batch_dir = format!("{CLOUD_ROOT}/{INBOX_DIR}/{device}/{batch}");
        files = ctx
            .provider
            .list(&batch_dir)
            .await?
            .into_iter()
            .map(|entry| entry.name)
            .filter(|name| cloud::validate_entry_name(name).is_ok())
            .collect();
    }
    for file in &files {
        if file == MANIFEST_FILE {
            continue;
        }
        let path = cloud_path(device, batch, file);
        if let Err(error) = ctx.provider.delete(&path).await {
            let message = format!("cloud delete failed for {file}: {error}");
            update_batch_error(ctx.pool, batch, STATUS_COMMITTED, &message, attempts).await?;
            return Ok(simple_outcome(
                batch,
                device,
                STATUS_COMMITTED,
                Some(message),
            ));
        }
    }
    let manifest_path = cloud_path(device, batch, MANIFEST_FILE);
    if let Err(error) = ctx.provider.delete(&manifest_path).await {
        let message = format!("cloud delete failed for manifest: {error}");
        update_batch_error(ctx.pool, batch, STATUS_COMMITTED, &message, attempts).await?;
        return Ok(simple_outcome(
            batch,
            device,
            STATUS_COMMITTED,
            Some(message),
        ));
    }
    // После manifest батч пуст. Убираем пустые каталоги батча, устройства и inbox,
    // не трогая корень home-finance. Ошибка → committed и повтор прохода:
    // удаление файлов идемпотентно (отсутствующие файлы считаются удалёнными).
    if let Err(message) = prune_empty_cloud_dirs(ctx.provider, device, batch).await {
        update_batch_error(ctx.pool, batch, STATUS_COMMITTED, &message, attempts).await?;
        return Ok(simple_outcome(
            batch,
            device,
            STATUS_COMMITTED,
            Some(message),
        ));
    }
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE import_batches SET status = ?1, error = NULL, attempts = ?2, updated_at = ?3 WHERE batch_id = ?4",
    )
    .bind(STATUS_CLOUD_DELETED)
    .bind(attempts)
    .bind(&now)
    .bind(batch)
    .execute(ctx.pool)
    .await?;
    sqlx::query("UPDATE import_files SET status = ?1, updated_at = ?2 WHERE batch_id = ?3")
        .bind(FILE_STATUS_DELETED)
        .bind(&now)
        .bind(batch)
        .execute(ctx.pool)
        .await?;
    Ok(Outcome {
        report: outcome(batch, device, STATUS_CLOUD_DELETED, None),
        deleted: true,
    })
}

fn simple_outcome(batch: &str, device: &str, status: &str, error: Option<String>) -> Outcome {
    Outcome {
        report: outcome(batch, device, status, error),
        deleted: false,
    }
}

/// Удаляет пустые каталоги батча и его пустых родителей (устройство, inbox).
/// Корень `home-finance` не удаляется. Непустые каталоги провайдеры оставляют.
async fn prune_empty_cloud_dirs(
    provider: &dyn CloudProvider,
    device: &str,
    batch: &str,
) -> Result<(), String> {
    for dir in [
        format!("{CLOUD_ROOT}/{INBOX_DIR}/{device}/{batch}"),
        format!("{CLOUD_ROOT}/{INBOX_DIR}/{device}"),
        format!("{CLOUD_ROOT}/{INBOX_DIR}"),
    ] {
        if let Err(error) = provider.delete_empty_dir(&dir).await {
            return Err(format!("cloud directory cleanup failed for {dir}: {error}"));
        }
    }
    Ok(())
}

/// Фаза 2 удаления для батча, закоммиченного вне `run_once` (матчинг С6):
/// тот же двухфазный путь файлы→manifest, ретраи через `import.max_attempts`.
/// Возвращает `None`, если батч не в статусе `committed`.
pub async fn finalize_committed(
    pool: &SqlitePool,
    provider: &dyn CloudProvider,
    data_dir: &Path,
    prefs: &Config,
    batch_id: &str,
) -> Result<Option<BatchReport>, ImportError> {
    let Some(row) = fetch_batch(pool, batch_id).await? else {
        return Ok(None);
    };
    if row.status != STATUS_COMMITTED {
        return Ok(None);
    }
    let ctx = Context {
        pool,
        provider,
        data_dir,
        base: &prefs.general.base_currency,
        account_id: prefs.import.account_id.as_deref(),
        max_attempts: prefs.import.max_attempts.max(1),
    };
    let device = row.device_id.clone();
    let outcome = finalize_delete(&ctx, &row, &device, batch_id).await?;
    Ok(Some(outcome.report))
}

fn outcome(batch: &str, device: &str, status: &str, error: Option<String>) -> BatchReport {
    BatchReport {
        batch_id: batch.to_string(),
        device_id: device.to_string(),
        status: status.to_string(),
        transactions: 0,
        duplicates: 0,
        photos: 0,
        deferred_photos: 0,
        error,
    }
}

fn validate_manifest(manifest: &Manifest, device: &str, batch: &str) -> Result<(), String> {
    if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
        return Err(format!(
            "unsupported manifest schema_version: {}",
            manifest.schema_version
        ));
    }
    if manifest.batch_id != batch {
        return Err(format!(
            "manifest batch_id {} does not match folder {batch}",
            manifest.batch_id
        ));
    }
    if manifest.device_id != device {
        return Err(format!(
            "manifest device_id {} does not match folder {device}",
            manifest.device_id
        ));
    }
    if manifest.items.is_empty() {
        return Err("manifest has no items".to_string());
    }
    if manifest.items.len() > MAX_BATCH_FILES {
        return Err(format!(
            "manifest has too many items: {}",
            manifest.items.len()
        ));
    }
    let mut names: HashSet<&str> = HashSet::new();
    let mut expenses = 0usize;
    let mut notes = 0usize;
    for item in &manifest.items {
        if item.kind != "photo" && item.kind != "expense" && item.kind != "note" {
            return Err(format!("unknown item type: {}", item.kind));
        }
        if item.kind == "expense" {
            expenses += 1;
        }
        if item.kind == "note" {
            notes += 1;
        }
        cloud::validate_entry_name(&item.file)
            .map_err(|_| format!("unsafe item file name: {}", item.file))?;
        if item.file == MANIFEST_FILE {
            return Err("manifest.json cannot be an item".to_string());
        }
        if item.kind == "expense" && item.file != EXPENSES_FILE {
            return Err(format!(
                "expense item must be {EXPENSES_FILE}, got {}",
                item.file
            ));
        }
        if item.kind == "photo" && item.file == EXPENSES_FILE {
            return Err(format!("photo item must not be {EXPENSES_FILE}"));
        }
        if item.kind == "note" && item.file != NOTES_FILE {
            return Err(format!("note item must be {NOTES_FILE}, got {}", item.file));
        }

        if !names.insert(item.file.as_str()) {
            return Err(format!("duplicate item file: {}", item.file));
        }
        if item.size > MAX_FILE_BYTES {
            return Err(format!(
                "item {} is too large: {} bytes",
                item.file, item.size
            ));
        }
        if item.kind == "photo" && item.size == 0 {
            return Err(format!("photo {} is empty", item.file));
        }
        if item.sha256.len() != 64 || !item.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("invalid sha256 for {}", item.file));
        }
    }
    if expenses > 1 {
        return Err("manifest must contain at most one expenses.jsonl".to_string());
    }
    if notes > 1 {
        return Err("manifest must contain at most one notes.jsonl".to_string());
    }
    Ok(())
}

fn normalize_expense(
    line: &ExpenseLine,
    manifest_device: &str,
) -> Result<NormalizedExpense, String> {
    if line.schema_version != EXPENSE_SCHEMA_VERSION {
        return Err(format!(
            "unsupported expense schema_version: {}",
            line.schema_version
        ));
    }
    let client_tx_id = line.client_tx_id.trim();
    if client_tx_id.is_empty() || client_tx_id.len() > 128 {
        return Err("invalid client_tx_id".to_string());
    }
    if let Some(device) = &line.device_id {
        if device != manifest_device {
            return Err(format!(
                "expense device_id {device} does not match manifest {manifest_device}"
            ));
        }
    }
    let kind = line.kind.as_str();
    if kind != "expense" && kind != "income" {
        return Err(format!("unsupported expense type: {kind}"));
    }
    if !line.amount.is_finite() || line.amount <= 0.0 {
        return Err("amount must be finite and positive".to_string());
    }
    let currency = line.currency.trim().to_ascii_uppercase();
    if currency.len() != 3 || !currency.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(format!("invalid currency: {}", line.currency));
    }
    // 0.001 RUB после округления даёт 0.00 — такую позицию импортировать нельзя.
    let amount = money::round_amount(line.amount, &currency);
    if amount <= 0.0 {
        return Err(format!(
            "amount {} rounds to zero in {currency} minor units",
            line.amount
        ));
    }
    let date = normalize_date(&line.date)?;
    Ok(NormalizedExpense {
        client_tx_id: client_tx_id.to_string(),
        kind: kind.to_string(),
        amount,
        currency,
        date,
        category_hint: capped(line.category_hint.as_deref(), 200),
        payee_hint: capped(line.payee_hint.as_deref(), 200),
        comment: capped(line.comment.as_deref(), 2000),
    })
}

fn normalize_note_document(line: &NoteDocumentLine) -> Result<NormalizedNoteDocument, String> {
    if line.schema_version != NOTE_SCHEMA_VERSION {
        return Err(format!(
            "unsupported note schema_version: {}",
            line.schema_version
        ));
    }
    let doc_id = line.doc_id.trim();
    if doc_id.is_empty()
        || doc_id.len() > 128
        || doc_id.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("invalid note doc_id".to_string());
    }
    let kind = line.kind.as_str();
    if kind != "purchase" && kind != "correction" {
        return Err(format!("unsupported note document type: {kind}"));
    }
    let parent_id = line
        .parent_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    if kind == "purchase" && parent_id.is_some() {
        return Err("note purchase must not have parent_id".to_string());
    }
    if kind == "correction" {
        let Some(parent) = parent_id.as_deref() else {
            return Err("note correction requires parent_id".to_string());
        };
        if parent == doc_id || parent.len() > 128 {
            return Err("invalid note correction parent_id".to_string());
        }
    }
    let currency = line.currency.trim().to_ascii_uppercase();
    if currency.len() != 3 || !currency.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(format!("invalid note currency: {}", line.currency));
    }
    if !line.amount.is_finite() {
        return Err("note amount must be finite".to_string());
    }
    let amount = money::round_amount(line.amount, &currency);
    if kind == "purchase" {
        if line.amount <= 0.0 || amount <= 0.0 {
            return Err("note purchase amount must be positive".to_string());
        }
    } else if line.amount < 0.0 || amount < 0.0 {
        return Err("note correction amount must not be negative".to_string());
    }
    let date = normalize_date(&line.date)?;
    let created_at = line
        .created_at
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.chars().take(64).collect::<String>())
        .unwrap_or_else(|| date.clone());

    let mut seen_tags: HashSet<String> = HashSet::new();
    let mut tags: Vec<String> = Vec::new();
    for raw in &line.tags {
        let clean: String = raw
            .trim()
            .trim_start_matches('#')
            .chars()
            .take(60)
            .collect();
        if clean.is_empty() {
            continue;
        }
        let key = clean.to_lowercase();
        if seen_tags.insert(key) {
            tags.push(clean);
        }
        if tags.len() >= 30 {
            break;
        }
    }
    let tags_json = serde_json::to_string(&tags).map_err(|error| error.to_string())?;

    let mut item_names: Vec<String> = Vec::new();
    if kind == "purchase" {
        if line.items.is_empty() {
            return Err("note purchase must contain at least one item".to_string());
        }
        if line.items.len() > MAX_BATCH_FILES {
            return Err("note purchase has too many items".to_string());
        }
        for item in &line.items {
            let name = item.name.trim();
            if name.is_empty() {
                return Err("note item name is empty".to_string());
            }
            if name.chars().count() > 200 {
                return Err("note item name is too long".to_string());
            }
            item_names.push(name.to_string());
        }
    }
    let items_json = serde_json::to_string(&item_names).map_err(|error| error.to_string())?;
    Ok(NormalizedNoteDocument {
        doc_id: doc_id.to_string(),
        kind: kind.to_string(),
        parent_id,
        note_id: capped(line.note_id.as_deref(), 128),
        note_title: capped(line.note_title.as_deref(), 200),
        amount,
        currency,
        date,
        created_at,
        group_name: capped(line.group.as_deref(), 80),
        tags_json,
        items_json,
        item_names,
    })
}

fn note_document_comment(doc: &NormalizedNoteDocument) -> String {
    let mut comment = format!(
        "Заметка «{}»",
        doc.note_title.as_deref().unwrap_or("Без названия")
    );
    if let Some(group) = &doc.group_name {
        comment.push_str(&format!(" · группа: {group}"));
    }
    let tags: Vec<String> = serde_json::from_str(&doc.tags_json).unwrap_or_default();
    if !tags.is_empty() {
        comment.push_str(&format!(
            " · теги: {}",
            tags.iter()
                .map(|tag| format!("#{tag}"))
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    if !doc.item_names.is_empty() {
        comment.push_str(&format!(" · пункты: {}", doc.item_names.join(", ")));
    }
    comment.chars().take(2000).collect()
}

fn normalize_date(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if let Ok(timestamp) = DateTime::parse_from_rfc3339(value) {
        return Ok(timestamp.date_naive().to_string());
    }
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return Ok(date.to_string());
    }
    Err(format!("invalid date: {value}"))
}

fn capped(value: Option<&str>, max_chars: usize) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.chars().take(max_chars).collect())
}

async fn resolve_account(
    pool: &SqlitePool,
    configured: Option<&str>,
    currency: &str,
) -> Result<Option<String>, String> {
    if let Some(id) = configured {
        let account = accounts::get(pool, id)
            .await
            .map_err(|error| format!("configured account error: {error}"))?;
        if account.is_archived {
            return Err(format!("configured account is archived: {id}"));
        }
        if account.currency != currency {
            return Err(format!(
                "configured account currency {} != expense currency {currency}",
                account.currency
            ));
        }
        return Ok(Some(id.to_string()));
    }
    sqlx::query_scalar(
        "SELECT id FROM accounts WHERE is_archived = 0 AND currency = ?1 ORDER BY name, id LIMIT 1",
    )
    .bind(currency)
    .fetch_optional(pool)
    .await
    .map_err(|error| error.to_string())
}

async fn resolve_category(
    pool: &SqlitePool,
    kind: &str,
    hint: Option<&str>,
) -> Result<Option<String>, sqlx::Error> {
    let Some(hint) = hint else {
        return Ok(None);
    };
    // SQLite lower() не знает Unicode (кириллицу), поэтому сравниваем в Rust.
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT id, name FROM categories WHERE type = ?1")
            .bind(kind)
            .fetch_all(pool)
            .await?;
    let target = hint.to_lowercase();
    Ok(rows
        .into_iter()
        .find(|(_, name)| name.to_lowercase() == target)
        .map(|(id, _)| id))
}

async fn resolve_payee(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    hint: &str,
) -> Result<Option<String>, sqlx::Error> {
    let normalized = payees::normalize_name(hint);
    if normalized.is_empty() {
        return Ok(None);
    }
    if let Some(id) =
        sqlx::query_scalar::<_, String>("SELECT id FROM payees WHERE name_normalized = ?1 LIMIT 1")
            .bind(&normalized)
            .fetch_optional(&mut **tx)
            .await?
    {
        return Ok(Some(id));
    }
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO payees (id, household_id, name, name_normalized, inn) VALUES (?1, ?2, ?3, ?4, NULL)",
    )
    .bind(&id)
    .bind(accounts::HOUSEHOLD_ID)
    .bind(hint)
    .bind(&normalized)
    .execute(&mut **tx)
    .await?;
    Ok(Some(id))
}

async fn transaction_exists(
    pool: &SqlitePool,
    device: &str,
    client_tx_id: &str,
) -> Result<bool, sqlx::Error> {
    let exists: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM transactions WHERE source_device = ?1 AND client_tx_id = ?2 LIMIT 1",
    )
    .bind(device)
    .bind(client_tx_id)
    .fetch_optional(pool)
    .await?;
    Ok(exists.is_some())
}

async fn fetch_batch(pool: &SqlitePool, batch: &str) -> Result<Option<BatchRow>, sqlx::Error> {
    sqlx::query_as::<_, BatchRow>(
        "SELECT device_id, status, manifest_sha, attempts, error FROM import_batches WHERE batch_id = ?1",
    )
    .bind(batch)
    .fetch_optional(pool)
    .await
}

#[allow(clippy::too_many_arguments)]
async fn upsert_batch(
    pool: &SqlitePool,
    batch: &str,
    device: &str,
    status: &str,
    manifest_sha: &str,
    error: Option<&str>,
    attempts: i64,
    manifest: Option<&Manifest>,
) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO import_batches (batch_id, device_id, received_at, status, manifest_sha, updated_at, error, attempts, member_id, app_version, manifest_created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) ON CONFLICT(batch_id) DO UPDATE SET status = excluded.status, manifest_sha = excluded.manifest_sha, updated_at = excluded.updated_at, error = excluded.error, attempts = excluded.attempts, member_id = COALESCE(excluded.member_id, import_batches.member_id), app_version = COALESCE(excluded.app_version, import_batches.app_version), manifest_created_at = COALESCE(excluded.manifest_created_at, import_batches.manifest_created_at)",
    )
    .bind(batch)
    .bind(device)
    .bind(&now)
    .bind(status)
    .bind(manifest_sha)
    .bind(&now)
    .bind(error)
    .bind(attempts)
    .bind(manifest.and_then(|manifest| manifest.member_id.as_deref()))
    .bind(manifest.and_then(|manifest| manifest.app_version.as_deref()))
    .bind(manifest.and_then(|manifest| manifest.created_at.as_deref()))
    .execute(pool)
    .await?;
    Ok(())
}

async fn mark_retry(
    pool: &SqlitePool,
    batch: &str,
    device: &str,
    manifest_sha: &str,
    message: &str,
    attempts: i64,
) -> Result<(), sqlx::Error> {
    upsert_batch(
        pool,
        batch,
        device,
        STATUS_RETRY_QUEUE,
        manifest_sha,
        Some(message),
        attempts,
        None,
    )
    .await
}

async fn mark_manual(
    pool: &SqlitePool,
    batch: &str,
    device: &str,
    manifest_sha: &str,
    message: &str,
    attempts: i64,
) -> Result<(), sqlx::Error> {
    upsert_batch(
        pool,
        batch,
        device,
        STATUS_MANUAL_ENTRY,
        manifest_sha,
        Some(message),
        attempts,
        None,
    )
    .await
}

async fn update_batch_error(
    pool: &SqlitePool,
    batch: &str,
    status: &str,
    message: &str,
    attempts: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE import_batches SET status = ?1, error = ?2, attempts = ?3, updated_at = ?4 WHERE batch_id = ?5",
    )
    .bind(status)
    .bind(message)
    .bind(attempts)
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(batch)
    .execute(pool)
    .await?;
    Ok(())
}

async fn upsert_import_file(
    pool: &SqlitePool,
    batch: &str,
    item: &ManifestItem,
    local_path: Option<&str>,
    status: &str,
    error: Option<&str>,
) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO import_files (id, batch_id, filename, sha256, status, error, kind, size, mime, local_path, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) ON CONFLICT(batch_id, filename) DO UPDATE SET sha256 = excluded.sha256, status = excluded.status, error = excluded.error, kind = excluded.kind, size = excluded.size, mime = excluded.mime, local_path = COALESCE(excluded.local_path, import_files.local_path), updated_at = excluded.updated_at",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(batch)
    .bind(&item.file)
    .bind(&item.sha256)
    .bind(status)
    .bind(error)
    .bind(&item.kind)
    .bind(item.size as i64)
    .bind(&item.mime)
    .bind(local_path)
    .bind(&now)
    .execute(pool)
    .await?;
    Ok(())
}

async fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), std::io::Error> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp = target.with_extension("part");
    tokio::fs::write(&tmp, bytes).await?;
    if target.exists() {
        tokio::fs::remove_file(target).await?;
    }
    tokio::fs::rename(&tmp, target).await
}

fn cloud_path(device: &str, batch: &str, file: &str) -> String {
    format!("{CLOUD_ROOT}/{INBOX_DIR}/{device}/{batch}/{file}")
}

fn local_batch_dir(data_dir: &Path, device: &str, batch: &str) -> PathBuf {
    data_dir.join(INBOX_DIR).join(device).join(batch)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn manifest_sha_matches(bytes: &[u8], expected: &str) -> bool {
    sha256_hex(bytes) == expected.to_ascii_lowercase()
}

/// Сводка состояния импорта для doctor/CLI (без секретов).
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ImportBatchRow {
    pub batch_id: String,
    pub device_id: String,
    pub status: String,
    pub received_at: String,
    pub updated_at: Option<String>,
    pub attempts: i64,
    pub error: Option<String>,
}

pub async fn list_batches(pool: &SqlitePool) -> Result<Vec<ImportBatchRow>, sqlx::Error> {
    sqlx::query_as::<_, ImportBatchRow>(
        "SELECT batch_id, device_id, status, received_at, updated_at, attempts, error FROM import_batches ORDER BY received_at DESC",
    )
    .fetch_all(pool)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::local::LocalProvider;
    use crate::cloud::CloudProvider;

    fn prefs() -> Config {
        let mut prefs = Config::default();
        prefs.general.base_currency = "RUB".to_string();
        prefs.import.max_attempts = 3;
        prefs
    }

    fn manifest_json(batch: &str, device: &str, items: &[(&str, &str, &str, &[u8])]) -> String {
        let items: Vec<serde_json::Value> = items
            .iter()
            .map(|(kind, file, mime, bytes)| {
                serde_json::json!({
                    "type": kind,
                    "file": file,
                    "sha256": sha256_hex(bytes),
                    "size": bytes.len(),
                    "mime": mime,
                })
            })
            .collect();
        serde_json::json!({
            "schema_version": 1,
            "batch_id": batch,
            "device_id": device,
            "member_id": "member-default",
            "created_at": "2026-12-08T20:00:00Z",
            "app_version": "test",
            "items": items,
        })
        .to_string()
    }

    fn expense_line(client: &str, amount: f64, date: &str) -> String {
        serde_json::json!({
            "schema_version": 1,
            "client_tx_id": client,
            "member_id": "member-default",
            "device_id": "dev-1",
            "type": "expense",
            "amount": amount,
            "currency": "RUB",
            "date": date,
            "category_hint": "Продукты",
            "payee_hint": "ООО «Магнит»",
            "comment": "test",
            "created_at": "2026-12-08T20:00:00Z",
        })
        .to_string()
    }

    async fn setup() -> (
        tempfile::TempDir,
        SqlitePool,
        LocalProvider,
        std::path::PathBuf,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("data");
        let cloud_dir = dir.path().join("cloud");
        std::fs::create_dir_all(&cloud_dir).unwrap();
        let pool = crate::db::open(&data_dir).await.unwrap();
        accounts::ensure_household(&pool, "RUB").await.unwrap();
        accounts::add(&pool, "Наличные", "cash", "RUB", 0.0)
            .await
            .unwrap();
        crate::categories::add(&pool, "Продукты", "expense", None, None)
            .await
            .unwrap();
        let provider = LocalProvider::new(cloud_dir.to_str().unwrap(), "");
        (dir, pool, provider, data_dir)
    }

    #[tokio::test]
    async fn imports_expenses_and_creates_category_link_and_payee() {
        let (dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-1";
        let line = expense_line("client-1", 123.456, "2026-12-08");
        let jsonl = line.as_bytes();
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl)
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-1",
            "dev-1",
            &[("expense", EXPENSES_FILE, "application/jsonl", jsonl)],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();

        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 1, "{report:?}");
        assert_eq!(report.deleted_batches, 1);
        assert!(
            !dir.path().join("cloud/home-finance/inbox").exists(),
            "empty batch/device/inbox dirs must be removed after cloud delete"
        );
        assert!(dir.path().join("cloud/home-finance").is_dir());
        let row: (f64, String, Option<String>, Option<String>) = sqlx::query_as(
            "SELECT amount, type, category_id, payee_id FROM transactions WHERE client_tx_id = 'client-1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(row.0, 123.46);
        assert_eq!(row.1, "expense");
        assert!(row.2.is_some());
        assert!(row.3.is_some());
        let payee: String = sqlx::query_scalar("SELECT name_normalized FROM payees LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(payee, "магнит");
        // фаза 2: облачные файлы удалены
        assert!(provider.list(base).await.unwrap().is_empty());
        let status: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = 'batch-1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, STATUS_CLOUD_DELETED);
    }

    #[tokio::test]
    async fn category_hint_is_case_insensitive_for_cyrillic() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-cyr";
        let line =
            expense_line("client-cyr", 10.0, "2026-12-08").replace("\"Продукты\"", "\"продукты\"");
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), line.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-cyr",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                line.as_bytes(),
            )],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 1, "{report:?}");
        let category: Option<String> =
            sqlx::query_scalar("SELECT category_id FROM transactions LIMIT 1")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(category.is_some(), "category hint was not matched");
    }

    #[tokio::test]
    async fn second_run_is_idempotent() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-1";
        let jsonl = expense_line("client-1", 10.0, "2026-12-08");
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-1",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                jsonl.as_bytes(),
            )],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let prefs = prefs();
        run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 0);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn recognized_and_needs_review_batches_are_terminal_for_import() {
        let (_dir, pool, provider, data_dir) = setup().await;
        for (batch, status) in [
            ("batch-recognized", STATUS_RECOGNIZED),
            ("batch-review", STATUS_NEEDS_REVIEW),
        ] {
            let base = format!("home-finance/inbox/dev-1/{batch}");
            let jsonl = expense_line("client-terminal", 10.0, "2026-12-08");
            provider
                .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
                .await
                .unwrap();
            let manifest = manifest_json(
                batch,
                "dev-1",
                &[(
                    "expense",
                    EXPENSES_FILE,
                    "application/jsonl",
                    jsonl.as_bytes(),
                )],
            );
            provider
                .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO import_batches (batch_id, device_id, received_at, status, manifest_sha) VALUES (?1, 'dev-1', '2026-12-08T20:00:00Z', ?2, 'sha')",
            )
            .bind(batch)
            .bind(status)
            .execute(&pool)
            .await
            .unwrap();
        }
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.skipped_batches, 2);
        assert_eq!(report.imported_transactions, 0);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn photo_batch_is_deferred_until_ocr() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-photo";
        let photo = b"fake-jpeg";
        let jsonl = "";
        provider
            .put(&format!("{base}/img_001.jpg"), photo)
            .await
            .unwrap();
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-photo",
            "dev-1",
            &[
                ("photo", "img_001.jpg", "image/jpeg", photo),
                (
                    "expense",
                    EXPENSES_FILE,
                    "application/jsonl",
                    jsonl.as_bytes(),
                ),
            ],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.deferred_photos, 1);
        assert_eq!(report.deleted_batches, 0);
        let status: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = 'batch-photo'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, STATUS_OCR_PENDING);
        let receipt: (String, String) =
            sqlx::query_as("SELECT status, image_path FROM receipts LIMIT 1")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(receipt.0, STATUS_DOWNLOADED);
        assert!(std::path::Path::new(&receipt.1).exists());
        // облако не тронуто — OCR Спринта 5
        assert!(!provider.list(base).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn tampered_sha_is_manual_entry_without_transactions() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-bad";
        let jsonl = expense_line("client-1", 10.0, "2026-12-08");
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let mut manifest: serde_json::Value = serde_json::from_str(&manifest_json(
            "batch-bad",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                b"other-bytes",
            )],
        ))
        .unwrap();
        manifest["items"][0]["sha256"] = serde_json::json!(sha256_hex(jsonl.as_bytes()));
        manifest["items"][0]["size"] = serde_json::json!(jsonl.len());
        provider
            .put(
                &format!("{base}/{MANIFEST_FILE}"),
                manifest.to_string().as_bytes(),
            )
            .await
            .unwrap();
        // ломаем содержимое после манифеста
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), b"{\"broken\":true}")
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.errors, 1);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        let status: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = 'batch-bad'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, STATUS_MANUAL_ENTRY);
        assert!(!provider.list(base).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn traversal_in_manifest_is_rejected() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-evil";
        let jsonl = expense_line("client-1", 10.0, "2026-12-08");
        let mut manifest: serde_json::Value = serde_json::from_str(&manifest_json(
            "batch-evil",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                jsonl.as_bytes(),
            )],
        ))
        .unwrap();
        manifest["items"][0]["file"] = serde_json::json!("../escape.jsonl");
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        provider
            .put(
                &format!("{base}/{MANIFEST_FILE}"),
                manifest.to_string().as_bytes(),
            )
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.errors, 1);
        assert!(!data_dir
            .join("inbox/dev-1/batch-evil/../escape.jsonl")
            .exists());
        assert!(!data_dir.join("escape.jsonl").exists());
    }

    #[tokio::test]
    async fn duplicate_client_tx_across_batches_is_not_inserted_twice() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let prefs = prefs();
        for batch in ["batch-a", "batch-b"] {
            let base = format!("home-finance/inbox/dev-1/{batch}");
            let jsonl = expense_line("client-shared", 10.0, "2026-12-08");
            provider
                .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
                .await
                .unwrap();
            let manifest = manifest_json(
                batch,
                "dev-1",
                &[(
                    "expense",
                    EXPENSES_FILE,
                    "application/jsonl",
                    jsonl.as_bytes(),
                )],
            );
            provider
                .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
                .await
                .unwrap();
        }
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 1);
        assert_eq!(report.duplicates, 1);
    }

    #[tokio::test]
    async fn missing_file_goes_to_retry_queue_then_succeeds() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-retry";
        let jsonl = expense_line("client-retry", 10.0, "2026-12-08");
        let manifest = manifest_json(
            "batch-retry",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                jsonl.as_bytes(),
            )],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let prefs = prefs();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.errors, 1);
        let status: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = 'batch-retry'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, STATUS_RETRY_QUEUE);
        // файл появился — следующий проход импортирует
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 1, "{report:?}");
    }

    #[tokio::test]
    async fn invalid_line_goes_manual_entry_but_valid_lines_commit() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-mixed";
        let jsonl = format!(
            "{}\n{}",
            expense_line("client-good", 10.0, "2026-12-08"),
            expense_line("client-bad", -5.0, "2026-12-08")
        );
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-mixed",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                jsonl.as_bytes(),
            )],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 1);
        assert_eq!(report.errors, 1);
        let status: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = 'batch-mixed'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, STATUS_MANUAL_ENTRY);
        // облако не удалено — есть что править вручную
        assert!(!provider.list(base).await.unwrap().is_empty());
    }

    struct DeleteFailing<'a> {
        inner: &'a LocalProvider,
        failures: std::sync::atomic::AtomicUsize,
    }

    #[async_trait::async_trait]
    impl CloudProvider for DeleteFailing<'_> {
        fn kind(&self) -> &'static str {
            "local"
        }

        async fn test(&self) -> Result<(), cloud::CloudError> {
            self.inner.test().await
        }

        async fn list(&self, path: &str) -> Result<Vec<cloud::ListEntry>, cloud::CloudError> {
            self.inner.list(path).await
        }

        async fn put(&self, path: &str, data: &[u8]) -> Result<(), cloud::CloudError> {
            self.inner.put(path, data).await
        }

        async fn get(&self, path: &str) -> Result<Vec<u8>, cloud::CloudError> {
            self.inner.get(path).await
        }

        async fn delete(&self, path: &str) -> Result<(), cloud::CloudError> {
            if self.failures.load(std::sync::atomic::Ordering::SeqCst) > 0 {
                self.failures
                    .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                return Err(cloud::CloudError::Remote {
                    status: 503,
                    message: "injected delete failure".to_string(),
                });
            }
            self.inner.delete(path).await
        }

        async fn delete_empty_dir(&self, path: &str) -> Result<bool, cloud::CloudError> {
            self.inner.delete_empty_dir(path).await
        }

        async fn mkdir_p(&self, path: &str) -> Result<(), cloud::CloudError> {
            self.inner.mkdir_p(path).await
        }
    }

    #[tokio::test]
    async fn delete_failure_keeps_committed_and_retries_without_duplicates() {
        let (_dir, pool, local, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-delete";
        let jsonl = expense_line("client-delete", 10.0, "2026-12-08");
        local
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-delete",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                jsonl.as_bytes(),
            )],
        );
        local
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let flaky = DeleteFailing {
            inner: &local,
            failures: std::sync::atomic::AtomicUsize::new(1),
        };
        let prefs = prefs();
        let report = run_once(&pool, &flaky, &data_dir, &prefs, &ImportOptions::default())
            .await
            .unwrap();
        assert_eq!(report.imported_transactions, 1);
        assert_eq!(report.deleted_batches, 0);
        assert_eq!(report.errors, 1);
        let status: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = 'batch-delete'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, STATUS_COMMITTED);
        assert!(!local.list(base).await.unwrap().is_empty());

        // повторный проход завершает удаление, транзакция не дублируется
        flaky.failures.store(0, std::sync::atomic::Ordering::SeqCst);
        let report = run_once(&pool, &flaky, &data_dir, &prefs, &ImportOptions::default())
            .await
            .unwrap();
        assert_eq!(report.deleted_batches, 1);
        assert_eq!(report.imported_transactions, 0);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        let status: String =
            sqlx::query_scalar("SELECT status FROM import_batches WHERE batch_id = 'batch-delete'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, STATUS_CLOUD_DELETED);
    }

    struct EmptyDirFailing<'a> {
        inner: &'a LocalProvider,
        failures: std::sync::atomic::AtomicUsize,
    }

    #[async_trait::async_trait]
    impl CloudProvider for EmptyDirFailing<'_> {
        fn kind(&self) -> &'static str {
            "local"
        }

        async fn test(&self) -> Result<(), cloud::CloudError> {
            self.inner.test().await
        }

        async fn list(&self, path: &str) -> Result<Vec<cloud::ListEntry>, cloud::CloudError> {
            self.inner.list(path).await
        }

        async fn put(&self, path: &str, data: &[u8]) -> Result<(), cloud::CloudError> {
            self.inner.put(path, data).await
        }

        async fn get(&self, path: &str) -> Result<Vec<u8>, cloud::CloudError> {
            self.inner.get(path).await
        }

        async fn delete(&self, path: &str) -> Result<(), cloud::CloudError> {
            self.inner.delete(path).await
        }

        async fn delete_empty_dir(&self, path: &str) -> Result<bool, cloud::CloudError> {
            if self.failures.load(std::sync::atomic::Ordering::SeqCst) > 0 {
                self.failures
                    .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                return Err(cloud::CloudError::Remote {
                    status: 503,
                    message: "injected directory cleanup failure".to_string(),
                });
            }
            self.inner.delete_empty_dir(path).await
        }

        async fn mkdir_p(&self, path: &str) -> Result<(), cloud::CloudError> {
            self.inner.mkdir_p(path).await
        }
    }

    #[tokio::test]
    async fn directory_cleanup_failure_retries_without_reimporting() {
        let (dir, pool, local, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-dir-retry";
        let jsonl = expense_line("client-dir-retry", 11.0, "2026-12-08");
        local
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-dir-retry",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                jsonl.as_bytes(),
            )],
        );
        local
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let flaky = EmptyDirFailing {
            inner: &local,
            failures: std::sync::atomic::AtomicUsize::new(1),
        };
        let report = run_once(
            &pool,
            &flaky,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 1);
        assert_eq!(report.deleted_batches, 0);
        assert_eq!(report.errors, 1);
        let status: String = sqlx::query_scalar(
            "SELECT status FROM import_batches WHERE batch_id = 'batch-dir-retry'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(status, STATUS_COMMITTED);
        assert!(dir
            .path()
            .join("cloud/home-finance/inbox/dev-1/batch-dir-retry")
            .is_dir());

        flaky.failures.store(0, std::sync::atomic::Ordering::SeqCst);
        let report = run_once(
            &pool,
            &flaky,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 0);
        assert_eq!(report.deleted_batches, 1);
        assert_eq!(report.errors, 0);
        let status: String = sqlx::query_scalar(
            "SELECT status FROM import_batches WHERE batch_id = 'batch-dir-retry'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(status, STATUS_CLOUD_DELETED);
        assert!(!dir.path().join("cloud/home-finance/inbox").exists());
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn empty_dirs_are_removed_legacy_cleanup_keeps_non_empty() {
        let (dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-clean";
        let jsonl = expense_line("client-clean", 15.0, "2026-12-08");
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-clean",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                jsonl.as_bytes(),
            )],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.deleted_batches, 1);
        assert!(!dir.path().join("cloud/home-finance/inbox").exists());

        // Старый проход оставил пустой каталог батча с уже удалённым облачным
        // статусом — следующий импорт должен подчистить его.
        provider.mkdir_p(base).await.unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 0);
        assert!(
            !dir.path().join("cloud/home-finance/inbox").exists(),
            "legacy empty dirs must be removed on the next import"
        );

        // Непустой каталог (например, с чужим файлом) не удаляется.
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), b"not a completed batch")
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 0);
        assert!(dir
            .path()
            .join("cloud/home-finance/inbox/dev-1/batch-clean")
            .is_dir());
    }

    #[tokio::test]
    async fn encrypted_local_cloud_is_imported_and_deleted() {
        let (_dir, pool, _local, data_dir) = setup().await;
        let mut prefs = prefs();
        prefs.cloud.encrypt = true;
        let cloud_dir = data_dir.parent().unwrap().join("cloud");
        let config_row = cloud::CloudConfigRow {
            id: "cloud-enc".to_string(),
            provider: "local".to_string(),
            url: cloud_dir.to_string_lossy().to_string(),
            root: String::new(),
            token_ref: None,
        };
        let secrets = cloud::MemoryStore::default();
        let provider = cloud::build_provider(&config_row, &secrets, &prefs).unwrap();
        let base = "home-finance/inbox/dev-1/batch-enc";
        let jsonl = expense_line("client-enc", 10.0, "2026-12-08");
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-enc",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                jsonl.as_bytes(),
            )],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let report = run_once(
            &pool,
            provider.as_ref(),
            &data_dir,
            &prefs,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 1, "{report:?}");
        assert_eq!(report.deleted_batches, 1);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn date_normalization_accepts_rfc3339_and_date_only() {
        assert_eq!(
            normalize_date("2026-12-08T23:30:00Z").unwrap(),
            "2026-12-08"
        );
        assert_eq!(normalize_date("2026-12-08").unwrap(), "2026-12-08");
        // offset-aware timestamp: берём локальную дату самого offset, не UTC
        assert_eq!(
            normalize_date("2026-12-09T00:30:00+03:00").unwrap(),
            "2026-12-09"
        );
        assert!(normalize_date("08.12.2026").is_err());
    }

    #[tokio::test]
    async fn retry_exhaustion_marks_manual_entry() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-exhaust";
        let jsonl = expense_line("client-exhaust", 10.0, "2026-12-08");
        let manifest = manifest_json(
            "batch-exhaust",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                jsonl.as_bytes(),
            )],
        );
        // манифест есть, expenses.jsonl отсутствует
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let options = ImportOptions {
            account_id: None,
            max_attempts: 1,
        };
        let first = run_once(&pool, &provider, &data_dir, &prefs(), &options)
            .await
            .unwrap();
        assert_eq!(first.errors, 1);
        let second = run_once(&pool, &provider, &data_dir, &prefs(), &options)
            .await
            .unwrap();
        let batch = &second.batches[0];
        assert_eq!(batch.status, STATUS_MANUAL_ENTRY, "{second:?}");
        assert!(
            batch.error.as_deref().unwrap_or("").contains("exhausted"),
            "unexpected error: {:?}",
            batch.error
        );
    }

    #[tokio::test]
    async fn delete_exhaustion_marks_manual_entry() {
        let (_dir, pool, local, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-del-exhaust";
        let jsonl = expense_line("client-del-exhaust", 10.0, "2026-12-08");
        local
            .put(&format!("{base}/{EXPENSES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-del-exhaust",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                jsonl.as_bytes(),
            )],
        );
        local
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let flaky = DeleteFailing {
            inner: &local,
            failures: std::sync::atomic::AtomicUsize::new(10),
        };
        let options = ImportOptions {
            account_id: None,
            max_attempts: 1,
        };
        run_once(&pool, &flaky, &data_dir, &prefs(), &options)
            .await
            .unwrap();
        let report = run_once(&pool, &flaky, &data_dir, &prefs(), &options)
            .await
            .unwrap();
        let batch = &report.batches[0];
        assert_eq!(batch.status, STATUS_MANUAL_ENTRY, "{report:?}");
        let status: String = sqlx::query_scalar(
            "SELECT status FROM import_batches WHERE batch_id = 'batch-del-exhaust'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(status, STATUS_MANUAL_ENTRY);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn manual_entry_batch_is_not_reimported_after_fix() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-manual";
        let bad = expense_line("client-manual", -5.0, "2026-12-08");
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), bad.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-manual",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                bad.as_bytes(),
            )],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let prefs = prefs();
        let first = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(first.errors, 1);
        // «исправляем» облачный файл — терминальный manual_entry не должен переимпортироваться
        let good = expense_line("client-manual", 10.0, "2026-12-08");
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), good.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-manual",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                good.as_bytes(),
            )],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let second = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(second.imported_transactions, 0);
        assert_eq!(second.skipped_batches, 1);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn mixed_photo_and_bad_line_stays_ocr_pending() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-mixed-photo";
        let photo = b"photo-bytes";
        let bad = expense_line("client-bad-photo", -1.0, "2026-12-08");
        provider
            .put(&format!("{base}/img_001.jpg"), photo)
            .await
            .unwrap();
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), bad.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-mixed-photo",
            "dev-1",
            &[
                ("photo", "img_001.jpg", "image/jpeg", photo),
                (
                    "expense",
                    EXPENSES_FILE,
                    "application/jsonl",
                    bad.as_bytes(),
                ),
            ],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.errors, 1);
        assert_eq!(report.deferred_photos, 1);
        let batch = &report.batches[0];
        assert_eq!(batch.status, STATUS_OCR_PENDING, "{report:?}");
        assert!(batch.error.is_some());
        let receipts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM receipts")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(receipts, 1);
        // фото-батч не удаляется до OCR
        assert!(!provider.list(base).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn same_client_tx_on_another_device_is_imported() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let prefs = prefs();
        for device in ["dev-1", "dev-2"] {
            let base = format!("home-finance/inbox/{device}/batch-{device}");
            let line = expense_line("client-shared-device", 10.0, "2026-12-08").replace(
                "\"device_id\":\"dev-1\"",
                &format!("\"device_id\":\"{device}\""),
            );
            provider
                .put(&format!("{base}/{EXPENSES_FILE}"), line.as_bytes())
                .await
                .unwrap();
            let manifest = manifest_json(
                &format!("batch-{device}"),
                device,
                &[(
                    "expense",
                    EXPENSES_FILE,
                    "application/jsonl",
                    line.as_bytes(),
                )],
            );
            provider
                .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
                .await
                .unwrap();
        }
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 2, "{report:?}");
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 2);
    }

    #[tokio::test]
    async fn amount_rounding_to_zero_is_rejected() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-zero";
        let line = expense_line("client-zero", 0.001, "2026-12-08");
        provider
            .put(&format!("{base}/{EXPENSES_FILE}"), line.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-zero",
            "dev-1",
            &[(
                "expense",
                EXPENSES_FILE,
                "application/jsonl",
                line.as_bytes(),
            )],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 0);
        assert_eq!(report.batches[0].status, STATUS_MANUAL_ENTRY);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn manifest_validation_rejects_unsafe_items() {
        let manifest = Manifest {
            schema_version: 1,
            batch_id: "b".to_string(),
            device_id: "d".to_string(),
            member_id: None,
            created_at: None,
            app_version: None,
            items: vec![ManifestItem {
                kind: "photo".to_string(),
                file: "a.jpg".to_string(),
                sha256: "0".repeat(64),
                size: 1,
                mime: Some("image/jpeg".to_string()),
            }],
        };
        assert!(validate_manifest(&manifest, "d", "b").is_ok());
        let mut unsafe_name = manifest.clone();
        unsafe_name.items[0].file = "../x".to_string();
        assert!(validate_manifest(&unsafe_name, "d", "b").is_err());
        let mut bad_kind = manifest.clone();
        bad_kind.items[0].kind = "video".to_string();
        assert!(validate_manifest(&bad_kind, "d", "b").is_err());
        let mut empty_photo = manifest.clone();
        empty_photo.items[0].size = 0;
        assert!(validate_manifest(&empty_photo, "d", "b").is_err());
        let mut manifest_item = manifest.clone();
        manifest_item.items[0].file = MANIFEST_FILE.to_string();
        assert!(validate_manifest(&manifest_item, "d", "b").is_err());
        let mut wrong_expense_name = manifest.clone();
        wrong_expense_name.items[0].kind = "expense".to_string();
        wrong_expense_name.items[0].file = "other.jsonl".to_string();
        assert!(validate_manifest(&wrong_expense_name, "d", "b").is_err());
        let mut photo_as_expenses = manifest.clone();
        photo_as_expenses.items[0].file = EXPENSES_FILE.to_string();
        assert!(validate_manifest(&photo_as_expenses, "d", "b").is_err());
    }

    #[tokio::test]
    async fn note_purchase_and_correction_import_as_adjustment() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-notes";
        let purchase = serde_json::json!({
            "schema_version": NOTE_SCHEMA_VERSION,
            "type": "purchase",
            "doc_id": "note-purchase-1",
            "note_id": "note-1",
            "note_title": "Продукты на неделю",
            "amount": 1250.0,
            "currency": "RUB",
            "date": "2026-12-20",
            "created_at": "2026-12-20T19:42:00Z",
            "group": "Продукты",
            "tags": ["пятёрочка", "#неделя", "пятёрочка"],
            "items": [{"name": "Молоко 2,5%"}, {"name": "Хлеб бородинский"}],
        });
        let correction = serde_json::json!({
            "schema_version": NOTE_SCHEMA_VERSION,
            "type": "correction",
            "doc_id": "note-corr-1",
            "parent_id": "note-purchase-1",
            "amount": 1180.0,
            "currency": "RUB",
            "date": "2026-12-20",
            "created_at": "2026-12-20T20:14:00Z",
        });
        let jsonl = format!("{purchase}\n{correction}");
        provider
            .put(&format!("{base}/{NOTES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-notes",
            "dev-1",
            &[("note", NOTES_FILE, "application/jsonl", jsonl.as_bytes())],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();

        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 1, "{report:?}");
        assert_eq!(report.errors, 0, "{report:?}");
        assert_eq!(report.deleted_batches, 1, "{report:?}");

        let transaction: (String, f64, String, Option<String>, Option<String>, String) =
            sqlx::query_as(
                "SELECT id, amount, type, category_id, payee_id, comment FROM transactions",
            )
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(transaction.1, 1180.0);
        assert_eq!(transaction.2, "expense");
        assert!(transaction.3.is_none());
        assert!(transaction.4.is_none());
        assert!(transaction.5.contains("Заметка «Продукты на неделю»"));
        assert!(transaction.5.contains("группа: Продукты"));
        assert!(transaction.5.contains("#неделя"));
        assert!(transaction.5.contains("Молоко 2,5%"));

        let purchase_row: (String, String, f64, Option<String>, Option<String>, Option<String>) =
            sqlx::query_as(
                "SELECT kind, currency, amount, group_name, tags_json, items_json FROM note_documents WHERE doc_id = 'note-purchase-1'",
            )
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(purchase_row.0, "purchase");
        assert_eq!(purchase_row.1, "RUB");
        assert_eq!(purchase_row.2, 1250.0);
        assert_eq!(purchase_row.3.as_deref(), Some("Продукты"));
        assert_eq!(
            serde_json::from_str::<Vec<String>>(purchase_row.4.as_deref().unwrap()).unwrap(),
            vec!["пятёрочка".to_string(), "неделя".to_string()]
        );
        assert!(purchase_row.5.unwrap().contains("Хлеб бородинский"));

        let correction_row: (String, f64, Option<f64>, Option<f64>, String) =
            sqlx::query_as(
                "SELECT parent_doc_id, amount, previous_amount, delta, transaction_id FROM note_documents WHERE doc_id = 'note-corr-1'",
            )
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(correction_row.0, "note-purchase-1");
        assert_eq!(correction_row.1, 1180.0);
        assert_eq!(correction_row.2, Some(1250.0));
        assert_eq!(correction_row.3, Some(-70.0));
        assert_eq!(correction_row.4, transaction.0);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM note_documents")
                .fetch_one(&pool)
                .await
                .unwrap(),
            2
        );

        // Повторная доставка тех же документов в другом батче не создаёт
        // вторую покупку и не применяет корректировку повторно.
        let base2 = "home-finance/inbox/dev-1/batch-notes-repeat";
        provider
            .put(&format!("{base2}/{NOTES_FILE}"), jsonl.as_bytes())
            .await
            .unwrap();
        let manifest2 = manifest_json(
            "batch-notes-repeat",
            "dev-1",
            &[("note", NOTES_FILE, "application/jsonl", jsonl.as_bytes())],
        );
        provider
            .put(&format!("{base2}/{MANIFEST_FILE}"), manifest2.as_bytes())
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 0, "{report:?}");
        assert_eq!(report.duplicates, 2, "{report:?}");
        assert_eq!(report.errors, 0, "{report:?}");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM transactions")
                .fetch_one(&pool)
                .await
                .unwrap(),
            1
        );
        let amount: f64 = sqlx::query_scalar("SELECT amount FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(amount, 1180.0);
    }

    #[tokio::test]
    async fn note_correction_without_parent_is_manual_entry() {
        let (_dir, pool, provider, data_dir) = setup().await;
        let base = "home-finance/inbox/dev-1/batch-notes-orphan";
        let correction = serde_json::json!({
            "schema_version": NOTE_SCHEMA_VERSION,
            "type": "correction",
            "doc_id": "note-corr-orphan",
            "parent_id": "missing-purchase",
            "amount": 900.0,
            "currency": "RUB",
            "date": "2026-12-20",
            "created_at": "2026-12-20T20:14:00Z",
        })
        .to_string();
        provider
            .put(&format!("{base}/{NOTES_FILE}"), correction.as_bytes())
            .await
            .unwrap();
        let manifest = manifest_json(
            "batch-notes-orphan",
            "dev-1",
            &[(
                "note",
                NOTES_FILE,
                "application/jsonl",
                correction.as_bytes(),
            )],
        );
        provider
            .put(&format!("{base}/{MANIFEST_FILE}"), manifest.as_bytes())
            .await
            .unwrap();
        let report = run_once(
            &pool,
            &provider,
            &data_dir,
            &prefs(),
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(report.imported_transactions, 0, "{report:?}");
        assert_eq!(report.errors, 1, "{report:?}");
        assert_eq!(
            report.batches.first().map(|batch| batch.status.as_str()),
            Some(STATUS_MANUAL_ENTRY)
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM note_documents")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
        assert!(!provider.list(base).await.unwrap().is_empty());
    }
}
