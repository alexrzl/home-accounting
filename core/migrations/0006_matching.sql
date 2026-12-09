-- Спринт 6: матчинг чеков (FR-MAT-01..09).
-- receipts: ключ дедупа, связь с каноническим чеком/транзакцией, результат матчинга.
ALTER TABLE receipts ADD COLUMN dedup_key TEXT;
ALTER TABLE receipts ADD COLUMN duplicate_of TEXT REFERENCES receipts(id) ON DELETE SET NULL;
ALTER TABLE receipts ADD COLUMN transaction_id TEXT REFERENCES transactions(id) ON DELETE SET NULL;
ALTER TABLE receipts ADD COLUMN match_json TEXT;
ALTER TABLE receipts ADD COLUMN matched_at TEXT;

CREATE INDEX idx_receipts_dedup ON receipts(dedup_key);
CREATE INDEX idx_receipts_phash ON receipts(image_phash);
CREATE INDEX idx_txn_receipt ON transactions(receipt_id);

-- FR-MAT-03: правило может назначать теги. Отдельная таблица вместо JSON —
-- целостность FK и совместимость с outbox rules.json Спринта 7 (теги аддитивны).
CREATE TABLE matching_rule_tags (
    rule_id TEXT NOT NULL REFERENCES matching_rules(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id),
    PRIMARY KEY (rule_id, tag_id)
);
CREATE INDEX idx_rules_pattern ON matching_rules(pattern);
