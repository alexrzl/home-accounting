-- Спринт 0: базовая схема по эскизу раздела 9 ТЗ.
-- Уточнения эскиза (docs/DECISIONS.md): явные PK/FK/NOT NULL/CHECK,
-- transactions.transfer_id для связки пары перевода (FR-TXN-02),
-- частичный UNIQUE(batch_id, client_tx_id) для идемпотентности (FR-CLD-06).
-- Деньги: REAL + округление на границах (утверждено 2026-12-04).

CREATE TABLE households (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    base_currency TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE members (
    id TEXT PRIMARY KEY,
    household_id TEXT NOT NULL REFERENCES households(id),
    name TEXT NOT NULL,
    role TEXT NOT NULL
);

CREATE TABLE devices (
    id TEXT PRIMARY KEY,
    member_id TEXT NOT NULL REFERENCES members(id),
    platform TEXT NOT NULL,
    name TEXT NOT NULL,
    paired_at TEXT
);

CREATE TABLE accounts (
    id TEXT PRIMARY KEY,
    household_id TEXT NOT NULL REFERENCES households(id),
    name TEXT NOT NULL,
    type TEXT NOT NULL,
    currency TEXT NOT NULL,
    initial_balance REAL NOT NULL DEFAULT 0,
    is_archived INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE categories (
    id TEXT PRIMARY KEY,
    household_id TEXT NOT NULL REFERENCES households(id),
    name TEXT NOT NULL,
    type TEXT NOT NULL CHECK (type IN ('income', 'expense')),
    parent_id TEXT REFERENCES categories(id),
    color TEXT
);

CREATE TABLE payees (
    id TEXT PRIMARY KEY,
    household_id TEXT NOT NULL REFERENCES households(id),
    name TEXT NOT NULL,
    name_normalized TEXT NOT NULL,
    inn TEXT
);

CREATE TABLE tags (
    id TEXT PRIMARY KEY,
    household_id TEXT NOT NULL REFERENCES households(id),
    name TEXT NOT NULL,
    UNIQUE (household_id, name)
);

CREATE TABLE transactions (
    id TEXT PRIMARY KEY,
    household_id TEXT NOT NULL REFERENCES households(id),
    account_id TEXT NOT NULL REFERENCES accounts(id),
    category_id TEXT REFERENCES categories(id),
    payee_id TEXT REFERENCES payees(id),
    type TEXT NOT NULL CHECK (type IN ('income', 'expense', 'transfer')),
    amount REAL NOT NULL,
    currency TEXT NOT NULL,
    fx_rate REAL,
    date TEXT NOT NULL,
    comment TEXT,
    transfer_id TEXT,
    receipt_id TEXT,
    receipt_item_id TEXT,
    source_device TEXT,
    batch_id TEXT,
    client_tx_id TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE transaction_tags (
    transaction_id TEXT NOT NULL REFERENCES transactions(id),
    tag_id TEXT NOT NULL REFERENCES tags(id),
    PRIMARY KEY (transaction_id, tag_id)
);

CREATE TABLE currencies (
    code TEXT PRIMARY KEY,
    name TEXT NOT NULL
);

CREATE TABLE exchange_rates (
    date TEXT NOT NULL,
    base TEXT NOT NULL,
    quote TEXT NOT NULL,
    rate REAL NOT NULL,
    source TEXT NOT NULL,
    PRIMARY KEY (date, base, quote)
);

CREATE TABLE receipts (
    id TEXT PRIMARY KEY,
    image_sha256 TEXT,
    image_phash TEXT,
    qr_fn TEXT,
    qr_i TEXT,
    qr_fp TEXT,
    merchant TEXT,
    inn TEXT,
    purchased_at TEXT,
    total REAL,
    currency TEXT,
    status TEXT NOT NULL,
    source_device TEXT,
    batch_id TEXT,
    confidence REAL,
    created_at TEXT NOT NULL
);

CREATE TABLE receipt_items (
    id TEXT PRIMARY KEY,
    receipt_id TEXT NOT NULL REFERENCES receipts(id),
    name_raw TEXT,
    name_normalized TEXT,
    qty REAL,
    price REAL,
    sum REAL,
    category_id TEXT REFERENCES categories(id),
    confidence REAL,
    matched_transaction_id TEXT
);

CREATE TABLE matching_rules (
    id TEXT PRIMARY KEY,
    pattern TEXT NOT NULL,
    match_type TEXT NOT NULL CHECK (match_type IN ('fuzzy', 'regex', 'exact')),
    category_id TEXT REFERENCES categories(id),
    account_id TEXT,
    priority INTEGER NOT NULL DEFAULT 10,
    created_from TEXT
);

CREATE TABLE import_batches (
    batch_id TEXT PRIMARY KEY,
    device_id TEXT NOT NULL,
    received_at TEXT NOT NULL,
    status TEXT NOT NULL,
    manifest_sha TEXT NOT NULL
);

CREATE TABLE import_files (
    id TEXT PRIMARY KEY,
    batch_id TEXT NOT NULL REFERENCES import_batches(batch_id),
    filename TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    status TEXT NOT NULL,
    error TEXT
);

CREATE TABLE budgets (
    id TEXT PRIMARY KEY,
    household_id TEXT NOT NULL REFERENCES households(id),
    category_id TEXT REFERENCES categories(id),
    limit_amount REAL NOT NULL,
    period TEXT NOT NULL
);

CREATE TABLE cloud_config (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    url TEXT,
    root TEXT,
    token_ref TEXT
);

CREATE INDEX idx_txn_date ON transactions(date);
CREATE INDEX idx_txn_account ON transactions(account_id);
CREATE INDEX idx_receipt_qr ON receipts(qr_fn, qr_i, qr_fp);
CREATE INDEX idx_receipt_batch ON receipts(batch_id);
CREATE INDEX idx_rules_priority ON matching_rules(priority DESC);
CREATE UNIQUE INDEX idx_txn_client_tx ON transactions(batch_id, client_tx_id)
    WHERE client_tx_id IS NOT NULL;