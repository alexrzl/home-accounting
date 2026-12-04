# CHANGELOG — Finance

## [0.1.0] - 2026-12-04 — Спринт 0

Коммиты: 09cb3e0, 132620f.

### Added
- docs/AI_SPEC.md v2.1 и docs/DECISIONS.md (реестр решений).
- Cargo workspace: core / cli / gui / src-tauri / xtask; CI GitHub Actions matrix windows/ubuntu.
- core config: приоритет flags > env (FINANCE_*) > config.toml > defaults, крючок resolve_data_dir.
- core money: REAL + ROUND_HALF_UP с epsilon-коррекцией, ISO-экспоненты валют.
- SQLite миграция 0001 (схема раздела 9 ТЗ + transfer_id + частичный UNIQUE client_tx_id); бэкап VACUUM INTO перед pending-миграциями.
- UpdateProvider trait + LocalFile (контракт 7.6); остальные провайдеры — stub до спринта 8.
- CLI finance init / config get|set (exit codes 0/1/2).
- Tauri 2 shell + Vue3/TS strict/PrimeVue 4/Pinia: персистентные тема и сайдбар, mobile drawer, skeleton first-run wizard, lazy-load разделов; иконки Tauri.

### Verified
- cargo fmt --check.
- cargo clippy --workspace --all-targets -D warnings.
- cargo test --workspace: 19/19.
- cargo build --workspace (Windows).
- CLI smoke: init / config get/set, приоритет FINANCE_THEME над config, exit 1 на неизвестном ключе.
- Frontend: vue-tsc strict + vite build.
- Playwright smoke wizard (консоль чистая).

### Fixed
По кросс-ревью deepseek-v4-pro:
- sqlx feature macros для migrate!.
- ensure_migrations_table перед list_applied_migrations.
- Detection первого запуска до connect.
- Единый cli_logic::config_set для GUI и CLI.
- Env-слой не персистентится в config.toml.
- Экранирование кавычек в VACUUM INTO.
- xtask npm build с cwd gui.
- Тема wizard пишется в config; derivable Default; import tauri::Manager.

### Unverified
- Linux-сборка (CI/VM, git remote ещё нет).
- GUI runtime локально не запускался (только compile и browser-smoke frontend).
- Номинал ЦБ РФ (rate=value/nominal) — проверка в спринте 1.
