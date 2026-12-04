# PROGRESS — Finance

Обновлено: 2026-12-05 (рабочая сессия 2026-12-04).
Источники истины: `docs/AI_SPEC.md` v2.1 (требования), `docs/DECISIONS.md` (согласованные решения и disposition ревью), `CHANGELOG.md` (история версий).

## Чек-лист фаз (roadmap ТЗ §14)

- [x] **Спринт 0** — workspace core/gui/cli/xtask, Tauri+Vue3/TS/PrimeVue shell, SQLite-миграции, config + resolve_data_dir, UpdateProvider stub, wizard skeleton. v0.1.0. Коммиты: `09cb3e0`, `132620f`, `208f24c`.
- [x] **Спринт 1** — CRUD accounts/categories/transactions/tags/payees, курсы ЦБ РФ + fallback + кэш по датам, переводы (в т.ч. cross-currency), фильтры, массовые операции, CSV-экспорт. v0.2.0. Коммиты: `ae47f56`, `a4a4fd7`.
- [ ] **Спринт 2** — CloudProvider (WebDAV/S3/MinIO/local), конфиг облака UI+CLI, pairing QR, E2E-шифрование, структура inbox/outbox (manifest last).
- [ ] **Спринт 3** — Android MVP: CameraX, ручные позиции, Room-очередь, WorkManager upload, pairing.
- [ ] **Спринт 4** — PC-импорт: download, validation, dedup, state machine, двухфазное удаление, retry, headless CLI.
- [ ] **Спринт 5** — Python OCR через PyO3: OpenCV preprocess, QR ФНС, Tesseract rus+eng, парсинг, confidence, worker.
- [ ] **Спринт 6** — матчинг: dedup, fuzzy vs transactions/rules, статусы, мастер «Новая позиция», обучение правилам.
- [ ] **Спринт 7** — бюджеты/отчёты, outbox (categories/rules/status), статусы Android, полировка UI, Excel-экспорт (FR-EXP-01).
- [ ] **Спринт 8** — packaging: NSIS+WebView2 offline, deb/AppImage, updater mirrors+signature, xtask release, doctor, backup, Android APK-канал.

Оговорки к закрытым фазам: Linux-сборка (пункт DoD С0/С1) НЕ проверена — отложена пользователем, закрывается CI/VM; UI-операции в Tauri-режиме не автоматизированы (проверен только старт приложения).

## Что сделано (по областям и файлам)

- **Документы:** `docs/AI_SPEC.md` (копия ТЗ), `docs/DECISIONS.md` (§1 решения пользователя, §2 правила денег, §3 техрешения С0, §4 аудит окружения, §5 статусы, §6 решения С1, §7–8 disposition ревью), `CHANGELOG.md` (0.1.0, 0.2.0), `docs/PROGRESS.md` (этот файл).
- **Core (Rust):** `core/src/config.rs` (приоритет flags>env>config>defaults, resolve_data_dir, нормализация base_currency), `core/src/money.rs` (REAL + ROUND_HALF_UP epsilon, ISO-экспоненты, round_rate 8 знаков), `core/src/db.rs` (миграции + VACUUM INTO бэкап, WAL, busy_timeout), `core/migrations/0001_init.sql`, `0002_transfer_index.sql`, `core/src/update.rs` (UpdateProvider trait + LocalFile, stubs), `core/src/cli_logic.rs`, `core/src/accounts.rs` (CRUD/архив/балансы/list_with_balances), `core/src/categories.rs` (иерархия, guards), `core/src/tags.rs` (CRUD incl rename), `core/src/payees.rs` (нормализация), `core/src/transactions.rs` (income/expense/transfer парой, фильтры, bulk, SQL-транзакции), `core/src/rates.rs` (ЦБ XML + er-api fallback + manual, кэш, nominal, timeout 10с), `core/src/export.rs` (CSV, BOM-паритет, formula-injection protection).
- **CLI:** `cli/src/main.rs` — init, config, accounts, categories, tags, payees, transactions, rates, export, balances; exit codes 0/1/2.
- **GUI shell:** `gui/src-tauri/src/lib.rs` (28 Tauri-команд контракта), `tauri.conf.json`, `capabilities/default.json`, `icons/`.
- **Frontend:** `gui/src/` — shell (App.vue, navigation, router, stores ui/config/finance), CRUD-экраны `views/{Accounts,Categories,Directory,Transactions,Rates,Dashboard}View.vue`, wizard `components/FirstRunWizard.vue`, сервисы `services/{backend,mock,types}.ts`, `utils/{format,money}.ts`; персистентные тема/сайдбар, FAB mobile, фильтры, массовые операции, экспорт blob.
- **Инфраструктура:** `xtask/src/main.rs` (check), `.github/workflows/ci.yml` (matrix windows/ubuntu; remote ещё нет — CI не запускался), `Cargo.toml`/`Cargo.lock`, `.gitignore`.
- **Верификация (выполнена и подтверждена выводом):** cargo fmt/clippy -D warnings/test 39/39/build --workspace (Windows); CLI e2e smoke с живыми курсами ЦБ; vue-tsc strict + vite build; browser-smoke (wizard, CRUD, знаки расходов); старт Tauri-приложения в изолированном data-dir.
- **Окружение:** rustup 1.100.1 (per-user), MSVC 14.52.37025 + Windows SDK 10.0.26100.0 (установлены пользователем вручную), Node 26.13/npm 10.9, WebView2 158, Python 3.13 через `py -3.13`, git identity настроен.

## В работе / открытые хвосты

- Активных незавершённых код-задач нет: Спринт 1 закрыт, рабочее дерево чистое (кроме этого файла).
- **Linux-контур:** отложен пользователем; план — CI (нужен GitHub-remote) + VirtualBox-гость Ubuntu 24.04 LTS (4 vCPU/8GB/64GB) для smoke по ТЗ 12.3; Hyper-V не отключать. Файлы: `.github/workflows/ci.yml` (готов, не запускался).
- **Tauri runtime UI:** операции внутри окна не автоматизированы; ручная проверка или будущий e2e-инструмент. Файлы: `gui/src-tauri/src/lib.rs`, `gui/src/views/*`.
- **Окружение Спринта 3:** Android SDK/adb отсутствуют; JAVA_HOME указывает на JDK 11 при JDK 17 в PATH — поправить до С3.
- **Excel-экспорт:** FR-EXP-01 закрыт частично (CSV); .xlsx — Спринт 7.
- **Внешние остатки:** dev-server Vite на порту 5199 от завершённой frontend-сессии может быть ещё жив (порт 5173 занят посторонним Laravel-проектом — не трогать); мой сервер на 5200 остановлен.
- **Промежуточные файлы вне репозитория:** `.qwen/tmp/smoke_s1.py` (e2e smoke CLI) — игнорируется git; при желании перенести в репозиторий как постоянный тест-скрипт (решение не принято).

## Следующие шаги

1. Подтверждение пользователя на **Спринт 2**; перед кодингом — дизайн E2E-формата (шифрование содержимого включая manifest, имена файлов открытые, sha256 от plaintext, nonce на файл) и pairing QR payload.
2. GitHub-remote + первый прогон CI → закрыть Linux-пункт DoD С0/С1.
3. До Спринта 3: установить Android SDK, поправить JAVA_HOME на 17.
4. Спринт 8: VirtualBox-гость для Linux smoke (deb/AppImage), NSIS offline-инсталлятор.

## Что закоммитить

- **Единственный незакоммиченный файл: `docs/PROGRESS.md`** (этот итог). Рекомендуемое сообщение: `docs: PROGRESS — итог сессии 2026-12-04, чек-лист фаз и следующие шаги`.
- Всё остальное уже в истории: `09cb3e0`, `132620f`, `208f24c`, `4865fef`, `ae47f56`, `a4a4fd7` (ветка main, дерево чистое).