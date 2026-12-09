-- Спринт 7: бюджеты, отчёты и outbox (FR-BUD-01/02, FR-RPT-01..03, FR-CLD-09).
-- Бюджеты: period = 'YYYY-MM'; category_id NULL — общий лимит на месяц.
-- Уникальность: один лимит на категорию в периоде и один общий лимит.
ALTER TABLE budgets ADD COLUMN created_at TEXT;
ALTER TABLE budgets ADD COLUMN updated_at TEXT;
CREATE UNIQUE INDEX idx_budgets_category_period ON budgets(category_id, period)
    WHERE category_id IS NOT NULL;
CREATE UNIQUE INDEX idx_budgets_overall_period ON budgets(period)
    WHERE category_id IS NULL;

-- Outbox: последний опубликованный статус/хэш батча (пропуск неизменившихся).
ALTER TABLE import_batches ADD COLUMN outbox_status TEXT;
ALTER TABLE import_batches ADD COLUMN outbox_hash TEXT;
ALTER TABLE import_batches ADD COLUMN outbox_published_at TEXT;

-- Хэши categories.json/rules.json — не переписывать неизменившиеся справочники.
CREATE TABLE outbox_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
