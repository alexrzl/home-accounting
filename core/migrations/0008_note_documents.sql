-- Заметки Android: отправки покупок и корректировки суммы.
-- Исходная покупка хранит исходную сумму; корректировка — новую сумму, предыдущую
-- действующую сумму и разницу (delta). Транзакция purchase обновляется до
-- действующей суммы; history остаётся в note_documents.
CREATE TABLE note_documents (
    doc_id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('purchase', 'correction')),
    parent_doc_id TEXT REFERENCES note_documents(doc_id),
    transaction_id TEXT NOT NULL REFERENCES transactions(id),
    note_id TEXT,
    note_title TEXT,
    amount REAL NOT NULL,
    previous_amount REAL,
    delta REAL,
    currency TEXT NOT NULL,
    date TEXT NOT NULL,
    group_name TEXT,
    tags_json TEXT NOT NULL DEFAULT '[]',
    items_json TEXT NOT NULL DEFAULT '[]',
    source_device TEXT NOT NULL,
    batch_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    imported_at TEXT NOT NULL
);

CREATE INDEX idx_note_documents_parent ON note_documents(parent_doc_id);
CREATE INDEX idx_note_documents_transaction ON note_documents(transaction_id);
CREATE INDEX idx_note_documents_note ON note_documents(source_device, note_id);
