-- Спринт 4: состояние PC-импорта (FR-IMP-01..03, FR-CLD-06/07).
-- import_batches.status — state machine §8.4 (см. core/src/import.rs):
-- discovered → downloaded → validated → [ocr_pending] → committed → cloud_deleted;
-- ошибки: retry_queue (транспорт) / manual_entry (валидация, лимит попыток).

ALTER TABLE import_batches ADD COLUMN updated_at TEXT;
ALTER TABLE import_batches ADD COLUMN error TEXT;
ALTER TABLE import_batches ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE import_batches ADD COLUMN member_id TEXT;
ALTER TABLE import_batches ADD COLUMN app_version TEXT;
ALTER TABLE import_batches ADD COLUMN manifest_created_at TEXT;

ALTER TABLE import_files ADD COLUMN kind TEXT;
ALTER TABLE import_files ADD COLUMN size INTEGER;
ALTER TABLE import_files ADD COLUMN mime TEXT;
ALTER TABLE import_files ADD COLUMN local_path TEXT;
ALTER TABLE import_files ADD COLUMN updated_at TEXT;

-- Локальная копия фото до OCR (Спринт 5): receipts.status = 'downloaded'.
ALTER TABLE receipts ADD COLUMN image_path TEXT;

CREATE UNIQUE INDEX idx_import_files_unique ON import_files(batch_id, filename);
CREATE INDEX idx_txn_source_client ON transactions(source_device, client_tx_id)
    WHERE client_tx_id IS NOT NULL;
CREATE UNIQUE INDEX idx_receipts_batch_image ON receipts(batch_id, image_path)
    WHERE image_path IS NOT NULL;
