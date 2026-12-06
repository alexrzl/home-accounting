# CHANGELOG — Finance

## [0.3.0] - 2026-12-06 — Спринт 2

Коммит: единый закрывающий коммит Спринта 2 (код + docs).

### Added
- `CloudProvider` trait + провайдеры `local`, `webdav`, `s3` (rust-s3, path-style для MinIO).
- E2E-шифрование: контейнер `HFE1` + nonce(24B) + XChaCha20-Poly1305, AAD = нормализованный путь; policy WebDAV/S3 — всегда, local — по флагу `cloud.encrypt`.
- Секреты: keyring (service `finance`: семейный ключ + токены провайдеров), в `cloud_config` — только `token_ref`.
- Pairing: QR payload `{schema_version, provider, url, root, token?, family_key_b64}`; CLI — ASCII, GUI — SVG-base64 из core.
- CLI `cloud add|list|test|remove|pair --qr`; Tauri-команды `cloud_*`; экран `CloudView.vue`.
- Конфиг `cloud.encrypt` + env `FINANCE_CLOUD_ENCRYPT`.
- Валидация url/root (https; http только localhost; s3 root с bucket), `normalize_aad`, path-traversal guard в `LocalProvider`.

### Verified
- cargo fmt / clippy -D warnings / test 57/57 / build workspace.
- Frontend: vue-tsc strict + vite build.
- local-folder DoD: при `encrypt=true` на диске только шифротекст; по умолчанию — plaintext.
- SMOKE S2: CLI cloud CRUD/test/pair --qr, lifecycle keyring, exit-коды.

### Fixed (финальное ревью deepseek-v4-pro, PASS WITH MINOR)
- `add_config`: очистка осиротевшего секрета при сбое INSERT; пустой token трактуется как отсутствие.
- `remove_config`: сначала DELETE строки, затем секрет (не оставляем висячий `token_ref`).
- Disposition остальных находок — `docs/DECISIONS.md` §12.

### Unverified
- Живые WebDAV (Яндекс.Диск/Nextcloud/Mail.ru) и S3/MinIO: `cloud test` и «только шифротекст» в реальном облаке — нет endpoint'ов.
- Linux keyring на headless-Linux.
- Контракт AAD с Android (Спринт 3).

## [0.2.0] - 2026-12-04 — Спринт 1

Коммит: ae47f56.

### Added
- CRUD accounts/categories/tags/payees/transactions в core+CLI+GUI; иерархия категорий с защитой от циклов; нормализация payees.
- Переводы парой записей с cross-currency конвертацией по курсу на дату; знаковая конвенция expense (хранение +, отображение −).
- Фильтры операций (период/счёт/категория/тег/тип); массовые удаление и смена категории.
- Курсы: ЦБ РФ XML (история) + fallback open.er-api.com + ручной ввод; кэш по датам; нормализация номинала.
- Экспорт CSV с BOM и защитой от formula-injection.
- GUI CRUD-экраны PrimeVue: DataTable/Dialog/фильтры/FAB mobile/экспорт blob/раздел курсов.
- Миграция 0002: индекс transfer_id, WAL + busy_timeout.

### Verified
- cargo fmt / clippy -D warnings / test 39/39 / build workspace.
- CLI e2e smoke, включая живые курсы ЦБ (JPY nominal нормализован, source=cbr).
- Frontend: vue-tsc strict + vite build.
- Browser-smoke: CRUD / wizard / знаки расходов.
- Старт Tauri-приложения в изолированном data-dir.

### Fixed
По кросс-ревью deepseek-v4-pro (30 findings):
- Blockers: balance в accounts_list; знаковая конвенция expense в UI/mock.
- SQL-транзакции многошаговых операций (transfer/add/delete).
- Валидация: isFinite/positive; запрет ';' в тегах; запрет смены валюты счёта и типа категории при использовании.
- Cross-currency: допуск дрейфа 0.5·10^-exp(to)·rate_to + тест; fx_rate 8 знаков.
- Курсы: er-api fallback при отсутствии валюты у ЦБ; HTTP timeout 10с.
- CLI: export format value_enum (exit 2); --archived Option; BOM; tags rename; init/config без pool; base_currency uppercase.
- Редактирование перевода — обе ноги; OFFSET только с LIMIT.
- Индекс transfer_id + WAL; экспоненты валют в UI.

### Unverified
- Linux-сборка (отложена пользователем, VM позже).
- UI-операции в Tauri-режиме не автоматизированы (только старт).
- Excel-экспорт — Спринт 7.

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
