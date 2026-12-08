-- Спринт 4 (ревью m2): дедуп импортированных позиций защищаем уникальным
-- индексом, а не только SELECT-then-INSERT. GUI-транзакции имеют
-- source_device IS NULL и под частичный индекс не попадают.
DROP INDEX IF EXISTS idx_txn_source_client;
CREATE UNIQUE INDEX idx_txn_source_client ON transactions(source_device, client_tx_id)
    WHERE source_device IS NOT NULL AND client_tx_id IS NOT NULL;
