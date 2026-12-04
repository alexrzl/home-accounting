-- Спринт 1: поиск пары перевода по transfer_id (ревью finding 27).
CREATE INDEX idx_txn_transfer ON transactions(transfer_id);