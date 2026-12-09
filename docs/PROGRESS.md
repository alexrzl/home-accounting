# PROGRESS — Finance

Обновлено: 2026-12-08 (Спринт 5: OCR закрыт).
Источники истины: `docs/AI_SPEC.md` v2.1 (требования), `docs/DECISIONS.md` (согласованные решения и disposition ревью), `CHANGELOG.md` (история версий).

## Текущий статус (2026-12-08)

| Область | Статус |
|---------|--------|
| Спринты 0–2 | ✅ закрыты (v0.1.0–0.3.0), HEAD `e6f1ef6` |
| Спринт 3 (Android MVP) | ✅ закрыт; тесты 28/28 ✅ |
| Спринт 4 (PC-импорт) | ✅ закрыт (v0.4.0): download/validate/dedup/state machine/2-phase delete/retry/headless CLI; Rust-тесты 84/84 |
| Спринт 5 (OCR) | ✅ закрыт (v0.5.0): OpenCV preprocess, QR ФНС, Tesseract rus+eng, PyO3-worker, RecognizedReceipt; Rust 100/100, Python 9/9 |
| Спринты 6–8 | ⏸ не начаты (матчинг → бюджеты/отчёты → packaging) |
| Верификация | ✅ Rust: fmt / clippy -D warnings / test 100/100; Python: pytest 9/9, ruff, mypy; реальный OCR-тест + e2e import+OCR; Android `assembleDebug`; GUI build без OCR |
| Linux / CI | ✅ CI (windows+ubuntu) пройден 2026-12-07; job `ocr-python`; **Kubuntu 26.04 VM** (2026-12-09): fmt/clippy 0, `cargo test --workspace` 100/100, real OCR, Python 9/9, CLI e2e, Tauri build + Xvfb-старт ✅; CI С4/С5 — после push |
| Живые WebDAV/S3 | ❌ нет endpoint'ов — DoD «только шифротекст» проверен лишь на local-folder |
| Окружение С3 | ✅ Android SDK (platform 37.1, build-tools 37, cmdline-tools), `JAVA_HOME`=JDK 17, VirtualBox 7.2.22 |
| Окружение С5 | ✅ Tesseract 5.4.0 (eng/rus/osd) в `%LOCALAPPDATA%\Tesseract-OCR`; Python 3.13 + OpenCV/numpy/Pillow/pyzbar/pytesseract; PyO3 0.30 (`PYO3_PYTHON=py`) |
| Модели | qwen исключены (DECISIONS §2/§9): lead — Flash, сложная логика/ревью — deepseek-v4-pro, журналист — локальная 9B |

## Чек-лист фаз (roadmap ТЗ §14)

- [x] **Спринт 0** — workspace core/gui/cli/xtask, Tauri+Vue3/TS+PrimeVue shell, SQLite-миграции, config + resolve_data_dir, UpdateProvider stub, wizard skeleton. v0.1.0. Коммиты: `09cb3e0`, `132620f`, `208f24c`.
- [x] **Спринт 1** — CRUD accounts/categories/transactions/tags/payees, курсы ЦБ РФ + fallback + кэш по датам, переводы (в т.ч. cross-currency), фильтры, массовые операции, CSV-экспорт. v0.2.0. Коммиты: `ae47f56`, `a4a4fd7`.
- [x] **Спринт 2** — CloudProvider (WebDAV/S3/MinIO/local), конфиг облака UI+CLI, pairing QR, E2E-шифрование; структура папок (`CLOUD_ROOT`) заложена, manifest-last — Спринт 4. v0.3.0. Коммит: единый закрывающий коммит Спринта 2.
- [x] **Спринт 3** — Android MVP: Room-очередь + CameraX + WorkManager upload + pairing QR/E2E + **autocrop/многостраничность** (ML Kit Document Scanner), `assembleDebug` и тесты 24/24 (после ревью — 28/28) ✅. DoD «PC видит батч» закрыт в Спринте 4 (PC-импорт).
- [x] **Спринт 4** — PC-импорт: download, validation, dedup, state machine, двухфазное удаление, retry, headless CLI. v0.4.0. DoD: идемпотентность ✅, двухфазное удаление ✅ (в т.ч. инъекция сбоя удаления), headless CLI ✅; фото-батчи — `ocr_pending` до Спринта 5. Коммит: `afc4b49`.
- [x] **Спринт 5** — Python OCR через PyO3: OpenCV preprocess, QR ФНС, Tesseract rus+eng, парсинг, confidence, worker. v0.5.0. DoD: RecognizedReceipt §7.3 ✅ (аддитивные поля), QR даёт сумму/дату/ключ ✅, worker `spawn_blocking` не блокирует реактор ✅; фото-батчи после OCR → `recognized`/`needs_review`, удаление из облака — после матчинга С6. Коммит: `fdc4698`.
- [ ] **Спринт 6** — матчинг: dedup, fuzzy vs transactions/rules, статусы, мастер «Новая позиция», обучение правилам.
- [ ] **Спринт 7** — бюджеты/отчёты, outbox (categories/rules/status), статусы Android, полировка UI, Excel-экспорт (FR-EXP-01).
- [ ] **Спринт 8** — packaging: NSIS+WebView2 offline, deb/AppImage, updater mirrors+signature, xtask release, doctor, backup, Android APK-канал.

Оговорки к закрытым фазам: Linux-сборка подтверждена CI (ubuntu-latest, 2026-12-07); VM-smoke (deb/AppImage) — Спринт 8. UI-операции в Tauri-режиме не автоматизированы (проверен только старт приложения).

## Что сделано (по областям и файлам)

- **Документы:** `docs/AI_SPEC.md` (копия ТЗ), `docs/DECISIONS.md` (§1 решения пользователя, §2 правила денег, §3 техрешения С0, §4 аудит окружения, §5 статусы, §6 решения С1, §7–8 disposition ревью, §9–12 С2, §13–14 С3, §15–16 С4, §17–18 С5), `CHANGELOG.md` (0.1.0–0.5.0), `docs/PROGRESS.md` (этот файл), `docs/LINUX_VM.md` (контур Kubuntu 26.04: SSH, toolchain, проверки).
- **Core (Rust):** `core/src/config.rs` (приоритет flags>env>config>defaults, resolve_data_dir, нормализация base_currency), `core/src/money.rs` (REAL + ROUND_HALF_UP epsilon, ISO-экспоненты, round_rate 8 знаков), `core/src/db.rs` (миграции + VACUUM INTO бэкап, WAL, busy_timeout), `core/migrations/0001_init.sql`, `0002_transfer_index.sql`, `core/src/update.rs` (UpdateProvider trait + LocalFile, stubs), `core/src/cli_logic.rs`, `core/src/accounts.rs` (CRUD/архив/балансы/list_with_balances), `core/src/categories.rs` (иерархия, guards), `core/src/tags.rs` (CRUD incl rename), `core/src/payees.rs` (нормализация), `core/src/transactions.rs` (income/expense/transfer парой, фильтры, bulk, SQL-транзакции), `core/src/rates.rs` (ЦБ XML + er-api fallback + manual, кэш, nominal, timeout 10с), `core/src/export.rs` (CSV, BOM-паритет, formula-injection protection).
- **Cloud (Спринт 2):** `core/src/cloud/{mod,crypto,local,webdav,s3,pairing}.rs` — CloudProvider trait, EncryptedProvider (HFE1+XChaCha20-Poly1305), keyring-секреты, cloud_config CRUD, pairing QR (ASCII/SVG); CLI `cloud add|list|test|remove|pair`; Tauri `cloud_*`; `gui/src/views/CloudView.vue`; `config.rs` — `cloud.encrypt` + `FINANCE_CLOUD_ENCRYPT`.
- **Импорт (Спринт 4):** `core/src/import.rs` — обнаружение `home-finance/inbox/<device>/<batch>`, чтение/валидация manifest (§7.1), скачивание и sha256/size-проверка файлов в `<data_dir>/inbox/...`, импорт `expenses.jsonl` (§7.2) с округлением/курсом/категорией/продавцом, `receipts.status='downloaded'` для фото, state machine `downloaded→validated→ocr_pending/committed→cloud_deleted`, `retry_queue`/`manual_entry`, двухфазное удаление (файлы→manifest последним), `ImportReport`; миграции `0003_import.sql`/`0004_import_dedup_unique.sql`; конфиг `import.{account_id,cloud_id,interval_secs,max_attempts}` + env `FINANCE_IMPORT_*`; CLI `import --once|--watch|--headless --cloud --account --interval`; hardening — `cloud::validate_path/validate_entry_name/validate_token`, WebDAV absolute/percent href, S3-диагностика ответов.
- **OCR (Спринт 5):** `ocr/finance_ocr/{preprocess,qr,parse,pipeline}.py` — OpenCV (perspective/deskew/denoise/CLAHE), QR ФНС (pyzbar+OpenCV, `t/s/fn/i/fp/n`), Tesseract rus+eng, парсинг позиций/итога/даты/продавца/ИНН/оплаты, confidence; `ocr/tests` 9/9 + `fixtures/receipt.jpg`. Rust: `core/src/ocr/mod.rs` (PyO3-мост, spawn_blocking, валидация контракта), `core/src/ocr/receipts.rs` (downloaded→recognized/needs_review, receipt_items, OCR-статусы батча); миграция `0005_ocr.sql`; конфиг `ocr.{enabled,tesseract_cmd,lang,psm,min_confidence,currency}` + env `FINANCE_OCR_*`; CLI `ocr`, `receipts list|ocr`, `import --no-ocr`; feature `ocr` у CLI, GUI без PyO3.
- **CLI:** `cli/src/main.rs` — init, config, accounts, categories, tags, payees, transactions, rates, export, balances, cloud, import, ocr, receipts; exit codes 0/1/2.
- **GUI shell:** `gui/src-tauri/src/lib.rs` (28 Tauri-команд контракта), `tauri.conf.json`, `capabilities/default.json`, `icons/`.
- **Frontend:** `gui/src/` — shell (App.vue, navigation, router, stores ui/config/finance), CRUD-экраны `views/{Accounts,Categories,Directory,Transactions,Rates,Dashboard}View.vue`, wizard `components/FirstRunWizard.vue`, сервисы `services/{backend,mock,types}.ts`, `utils/{format,money}.ts`; персистентные тема/сайдбар, FAB mobile, фильтры, массовые операции, экспорт blob.
- **Инфраструктура:** `xtask/src/main.rs` (check), `.github/workflows/ci.yml` (matrix windows/ubuntu), `Cargo.toml`/`Cargo.lock`, `.gitignore`.
- **Android (Спринт 3):** `android/` — Gradle 9.9.3 wrapper, AGP 9.5.3 (built-in Kotlin, Compose-plugin 2.5.0), compileSdk 37.1 (new DSL), minSdk 26, JDK 17; **Room-очередь** `data/{PendingExpense,PendingExpenseDao,CaptureDatabase,ExpenseQueueRepository}.kt`; **CameraX-скан** `ui/CameraCapture.kt` + `media/ReceiptCompressor.kt`; **авто-обрезка/многостраничность** `ui/DocumentScanner.kt` (ML Kit Document Scanner 16.0.0) + `media/ReceiptImporter.kt`; **WorkManager upload** `cloud/{CloudSettings,CloudClient,LocalFolderClient,WebDavClient,CloudClientFactory,BatchUploader,UploadWorker,UploadScheduler}.kt`; **pairing QR/E2E** `ui/QrScanner.kt` (ML Kit barcode), `cloud/{PairingPayload,FamilyKey,Hfe1,EncryptedCloudClient}.kt` (BouncyCastle XChaCha20-Poly1305, `HFE1`), секреты в `EncryptedSharedPreferences` (Keystore); **instrumented-тесты** 28/28 (вкл. кросс-языковой HFE1-вектор); `assembleDebug` → APK ~13 МБ; `local.properties`/`.gradle`/`build` в `.gitignore`.
- **Ревью Спринта 3 (deepseek-v4-pro):** FAIL → исправлены B1 (WebDAV MKCOL по уровням), M1 (s3 отвергается), M2 (batchId переиспользуется) + minors; кросс-языковой вектор HFE1 (Rust↔Kotlin) — Rust 58/58, Android 28/28 — см. `docs/DECISIONS.md` §14.
- **Ревью Спринта 4:** см. `docs/DECISIONS.md` §16 (disposition deepseek-v4-pro).
- **Ревью Спринта 5 (deepseek-v4-pro):** PASS WITH MINOR → исправлены F1–F10 (приоритет итога, маскирование QR, qr_mismatch→review, лимит OCR-попыток, валидация контракта/env, CI-тест PyO3, покрытие тестами, `finance ocr` до init); F11–F13 приняты — см. `docs/DECISIONS.md` §18.
- **Верификация (выполнена и подтверждена выводом):** Windows — cargo fmt/clippy -D warnings/test **100/100**/build --workspace; Python pytest **9/9**, ruff 0, mypy 0; реальный PyO3-OCR-тест (`FINANCE_OCR_TEST=1`) + `finance ocr` на синтетическом чеке (QR fn, total 250.00, 2 позиции); CLI e2e импорта+OCR (фото-батч → `recognized`, confidence 0.9493, items milk/bread, облако не удалено); CLI e2e импорта С4 (3 батча, 5 транзакций, удаление expense-батча); vue-tsc strict + vite build; browser-smoke; старт Tauri-приложения; Android `assembleDebug`. **Linux (Kubuntu 26.04 VM):** fmt/clippy 0, `cargo test --workspace` 100/100, real PyO3 OCR, Python 9/9, CLI import+OCR (0.9507), `npm ci/build`, `cargo build -p finance-gui`, Xvfb/dbus-старт GUI — см. `docs/LINUX_VM.md`.
- **Окружение:** rustup 1.100.1 (per-user), MSVC 14.52.37025 + Windows SDK 10.0.26100.0, Node 26.13/npm 10.9, WebView2 158, Python 3.13 (py -3.13), git identity; **Android SDK** `C:\Users\Orphen\AppData\Local\Android\Sdk` (platform 37.1, build-tools 37.0.0, cmdline-tools 17093898, AVD `Medium_Phone_API_37.0`), **JDK 17** + `JAVA_HOME` исправлен, **VirtualBox 7.2.22**.

## В работе / открытые хвосты

- Спринты 0–5 закрыты; Спринт 6 (матчинг) не начат. Ветка `main`, origin `alexrzl/home-accounting`.
- **Спринт 2/4/5 unverified:** живые WebDAV (Яндекс.Диск/Nextcloud/Mail.ru) и S3/MinIO — нет endpoint'ов; Linux keyring; `finance import` на реальном WebDAV/S3, watch под нагрузкой; реальные фото чеков и качество Tesseract rus+eng; Linux runtime PyO3 (CI-job `ocr-python` добавлен, локально не запускался).
- **OCR-обработанные фото:** батчи после OCR — `recognized`/`needs_review`; локальные копии и `receipts`/`receipt_items` в БД. Облако НЕ удаляется до матчинга/коммита С6; затем тот же `committed→cloud_deleted`-путь.
- **OCR-хвосты:** GUI-OCR не подключён (`finance-gui` собирается без PyO3; включение — С7/S8 после упаковки Python); упаковка Python/Tesseract/`tessdata` в инсталлятор — С8; `ocr_failed` ограничен `MAX_OCR_ATTEMPTS=3` (после — needs_review/ручной разбор); `finance-core` feature `ocr` включён у CLI, `cargo build --workspace` линкует PyO3 через CLI.
- **Дата из Android:** фикс M1 — `date = LocalDate.now()` (локальный день), `created_at = Instant`; PC принимает date-only и offset-aware RFC3339. Старые строки очереди, уже загруженные с UTC-датой, могут быть на день раньше — ретроспективно не исправляются.
- **Hardening §12 Спринта 2:** санитизация `..`/`\` в webdav/s3 путях, WebDAV percent-encoded/absolute href, диагностика S3 get/put, валидация формата токенов — реализовано в С4 (`validate_path`, `validate_entry_name`, `validate_token`), см. `docs/DECISIONS.md` §15; живая проверка — на первом endpoint.
- **Linux-контур:** CI (windows+ubuntu) пройден 2026-12-07; добавлена job `ocr-python` (Tesseract+rus, ruff/mypy/pytest); CI С4/С5 — после push. **Kubuntu 26.04 VM** настроена (SSH 2222, Rust/Node/Python/Tesseract/WebKitGTK, диск 50 ГБ) и проверена: fmt/clippy 0, `cargo test --workspace` 100/100, real PyO3 OCR, CLI import+OCR, `npm ci/build`, Tauri build + Xvfb-старт; см. `docs/LINUX_VM.md`. VM-smoke deb/AppImage — Спринт 8; Hyper-V не отключать.
- **Tauri runtime UI:** операции внутри окна не автоматизированы; ручная проверка или будущий e2e-инструмент. Файлы: `gui/src-tauri/src/lib.rs`, `gui/src/views/*`.
- **Android runtime:** ✅ проверен на эмуляторе `Medium_Phone_API_37.0` (API 37): запуск, добавление позиции, persistence, CameraX, WorkManager upload (`SUCCESS`), QR-экран pairing, **ML Kit Document Scanner** (autocrop сработал, модуль GMS докачался, страница импортирована; 2 сессии → 2 файла), E2E `HFE1` в тестах; тесты **28/28**. Живое сканирование QR камерой эмулятора не автоматизировано (виртуальная сцена); многостраничный поток проверен UI-сессиями по одной странице.
- **Excel-экспорт:** FR-EXP-01 закрыт частично (CSV); .xlsx — Спринт 7.
- **Внешние остатки:** dev-server Vite на порту 5199 от завершённой frontend-сессии может быть ещё жив (порт 5173 занят посторонним Laravel-проектом — не трогать); мой сервер на 5200 остановлен.
- **Промежуточные файлы вне репозитория:** `.qwen/tmp/smoke_s1.py` (e2e smoke CLI) — игнорируется git; при желании перенести в репозиторий как постоянный тест-скрипт (решение не принято).

## Следующие шаги

1. **Спринт 6 (матчинг):** дедуп чеков (`sha256(fn+i+fp)`, image_phash), fuzzy vs transactions/rules, статусы, мастер «Новая позиция», обучение правилам; затем `committed→cloud_deleted` для OCR-батчей.
2. Живые endpoint'ы WebDAV/S3 от пользователя → снять unverified Спринта 2/4/5.
3. GUI-OCR/statusы чеков и outbox (categories/rules/status) — Спринт 7.
4. Спринт 8: упаковка Python/Tesseract, VirtualBox-гость для Linux smoke (deb/AppImage), NSIS offline-инсталлятор.

## Что закоммитить

- **Дерево чистое:** Спринт 5 закрыт коммитом `fdc4698` (29 файлов; ocr/, core/src/ocr, migration 0005, config, CLI, CI, docs/CHANGELOG). Push не выполнялся — по запросу пользователя.
- История: `09cb3e0`, `132620f`, `208f24c`, `4865fef`, `ae47f56`, `a4a4fd7`, `63e1f46`, `668522e`, `e6f1ef6`, `3e29835`, `afc4b49`, `fdc4698` (ветка main, origin `alexrzl/home-accounting`).
