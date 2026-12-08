-- Спринт 5: OCR-результаты чеков (FR-OCR-05/06, контракт RecognizedReceipt §7.3).
ALTER TABLE receipts ADD COLUMN payment_type TEXT;
ALTER TABLE receipts ADD COLUMN ocr_json TEXT;
ALTER TABLE receipts ADD COLUMN error TEXT;
ALTER TABLE receipts ADD COLUMN updated_at TEXT;
ALTER TABLE receipts ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0;

CREATE INDEX idx_receipts_status ON receipts(status);
