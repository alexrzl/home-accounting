# DECISIONS.md — реестр решений проекта «Finance»

Источник истины по требованиям: `docs/AI_SPEC.md` v2.1. Этот файл фиксирует согласованные отклонения/уточнения и технические решения исполнителя. Дата основания: 2026-12-04.

## 1. Решения пользователя (утверждены 2026-12-04)

| # | Вопрос | Решение |
|---|--------|---------|
| 1 | Режим исполнения | Оркестратор (основная сессия) + субагенты по ролям |
| 2 | Раскладка моделей | Оркестрация/Rust core/release — DeepSeek Flash (основная сессия); deepseek-v4-pro — Android/OCR/сложная логика и ревью; deepseek-flash — рутина/UI/QA; промежуточное и финальное ревью — deepseek-v4-pro (изменено 2026-12-05: qwen-модели исключены по требованию пользователя; ранее оркестрация Qwen 3.8 max, финальное ревью qwen4-max). Переключение модели основной сессии выполняет пользователь в хосте. Открытый вопрос (2026-12-05): доля Android/OCR-задач, доступных flash-моделям, — решается capability-probe перед С3/С5 |
| 3 | Локальная 9B (LM Studio) | Только роль «Журналист» (CHANGELOG/журналы), данные малыми порциями |
| 4 | 18.1 Деньги | REAL + фиксированное округление (правила ниже) |
| 5 | FR-MAT-02 допуск сумм | `|Δ| ≤ 0.01` в валюте транзакции при совпадении валют; настройка `matching.amount_tolerance`; дата ±3 дня по ТЗ |
| 6 | 18.3 E2E | WebDAV/S3 — шифрование всегда, без отключения; local-folder — plaintext по умолчанию, флаг `cloud.encrypt=true` включает E2E |
| 7 | 18.4 Outbox | Только `categories.json`, `rules.json`, `status/<batch_id>.json`; отчёты/бюджеты на Android — backlog |
| 8 | Тулчейн | rustup ставит исполнитель (per-user); C++ workload VS 18 — вручную пользователем (auto-policy блокирует запуск VS Installer исполнителем) |

## 2. Правила округления (утверждены, обязательные unit-тесты)

1. Точность = минорные единицы валюты (ISO 4217): default 2; JPY 0; KWD/BHD 3.
2. ROUND_HALF_UP с epsilon-коррекцией ~1e-9 в единицах валюты (в scaled-домене 1e-7 при exp=2). Контрольный кейс: `2.675 → 2.68`.
3. Округление один раз на границах ввода/коммита (ручной ввод, OCR, импорт, конвертация).
4. Агрегаты: SUM хранимых округлённых значений + повторное округление результата.
5. Конвертация: `round(amount * rate, exp)`; `fx_rate` хранится с 8 знаками; курс НА ДАТУ транзакции (FR-CUR-03).
6. Переводы: две записи с одной округлённой суммой; инвариант «сумма переводов по всем счетам = 0» (тесты Спринта 1).
7. ПРОВЕРЕНО вживую 2026-12-04 (Спринт 1, CLI rates fetch): ЦБ РФ публикует курсы за номинал (JPY — за 100); нормализация `rate = value / nominal` подтверждена (live JPY ≈ 0.5152 RUB за 1 JPY, source=cbr).

## 3. Технические решения исполнителя (Спринт 0)

- Корень репозитория = рабочая папка проекта; структура по разделу 11 ТЗ (docs/, core/, gui/, cli/, android/, ocr/, xtask/, .github/).
- sqlx: только runtime-запросы (`sqlx::query`), БЕЗ compile-time макросов `query!` — не требует DATABASE_URL/.sqlx offline-кэша в CI.
- Бэкап перед миграцией: `VACUUM INTO` в `backups/finance-<timestamp>.db` при наличии pending-миграций (FR-DEP-06).
- Инфраструктурные crate-зависимости сверх перечисленных в ТЗ (не бизнес-логика): clap (CLI), thiserror, tracing/tracing-subscriber (FR-DEP-07), uuid, chrono (ISO8601), dirs-логика реализована вручную в `resolve_data_dir`.
- `resolve_data_dir(override)`: override > env `FINANCE_DATA_DIR` > %APPDATA%/Finance (Win) / XDG data (Linux). Крючок под portable (backlog).
- Приоритет настроек: flags > env(FINANCE_*) > config.toml > defaults (FR-DEP-04). Env-ключи: FINANCE_LANGUAGE, FINANCE_THEME, FINANCE_BASE_CURRENCY, FINANCE_UPDATE_AUTO, FINANCE_UPDATE_CHECK_INTERVAL_HOURS, FINANCE_MATCHING_AMOUNT_TOLERANCE, FINANCE_DATA_DIR.
- Exit codes CLI: 0 — успех; 1 — runtime-ошибка; 2 — ошибка использования (clap).
- UpdateProvider (Спринт 0): trait + типы провайдеров; LocalFile читает и парсит манифест (контракт 7.6), остальные — stub `NotImplemented` до Спринта 8.
- GUI-контракт Tauri-команд Спринта 0: `get_config() -> {language, theme, base_currency, first_run_done}`, `set_config(key, value)`. UI-prefs (тема/сайдбар) персистентны в localStorage (NFR-06).
- Сборка Linux проверяется CI (ubuntu-latest) и позже VM; локально доступна только Windows-сборка.

## 4. Аудит окружения (2026-12-04, проверено командами)

| Компонент | Статус |
|---|---|
| Node 26.13.0 / npm 10.9.2 | ✅ |
| git 2.56.0.windows.4, identity настроен | ✅ |
| WebView2 158.0.4370.45 (HKLM) | ✅ |
| rustc 1.100.1 stable-x86_64-pc-windows-msvc (rustup, per-user) | ✅ установлен исполнителем |
| Python 3.13 через `py -3.13` (`python` в PATH = 3.5, не использовать) | ✅ |
| JDK 17.0.12 в PATH; JAVA_HOME = LibericaJDK-11 | ⚠️ поправить до Спринта 3 |
| Android SDK / adb | ❌ отсутствует, нужно до Спринта 3 |
| MSVC C++ tools + Windows SDK | ✅ установлены пользователем вручную 2026-12-04: MSVC 14.52.37025 + Windows SDK 10.0.26100.0 (проверены файлы на диске, не только реестр) |

## 5. Статус спринтов

- Спринт 0: ЗАКРЫТ 2026-12-04. Коммиты 09cb3e0 (docs+frontend), 132620f (Rust+CI), закрывающий коммит (CHANGELOG+DECISIONS). DoD: Windows-сборка ✅ (cargo build --workspace), темы/сайдбар персистентны ✅ (stores + browser-smoke), CLI config работает ✅ (smoke incl env/exit codes); тесты 19/19, clippy -D warnings ✅, fmt ✅. Linux-сборка — НЕ проверена (CI/VM, git remote нет); GUI runtime локально не запускался.
- Спринт 1: ЗАКРЫТ 2026-12-04. DoD: CRUD accounts/categories/transactions/tags/payees ✅ (core+CLI+GUI), курсы ЦБ+fallback+кэш ✅ (live smoke, nominal проверен), unit-тесты денег/курсов/переводов ✅ 39/39, фильтры ✅, экспорт CSV ✅ (BOM, formula-injection protection). clippy -D warnings/fmt ✅; frontend vue-tsc+vite ✅; browser-smoke CRUD/wizard/знаки ✅; Tauri-режим: старт проверен (изолированный data-dir), UI-операции в Tauri-режиме не автоматизированы. Linux — по-прежнему отложен.
- Linux-верификация отложена пользователем 2026-12-04 (VM позже). Окружение проверено: Win10 Pro, Hyper-V включён (vmms Running), VirtualBox 7.1.6 установлен. Рекомендация: VirtualBox-гость Ubuntu 24.04 LTS (4 vCPU/8GB/64GB, Guest Additions) только для install/smoke по ТЗ 12.3; Linux-сборки — CI; Hyper-V не отключать. libfuse2 для AppImage на 24.04 — непроверено, проверить при smoke.

## 6. Решения Спринта 1 (утверждены пользователем 2026-12-04)

- Переводы разных валют: две связанные записи (transfer_id); target-сумма = round(X * курс A→B на дату, exp); fx_rate хранится в обеих записях; инвариант общего баланса — в тестах (same- и cross-currency).
- Вложения транзакций (FR-TXN-01): отложены до чеков (Sprint 5–6); в Спринте 1 транзакции без вложений (в эскизе DDL колонки нет).
- FR-EXP-01: CSV в Спринте 1 (DoD), Excel (.xlsx) в Спринте 7; новая crate-зависимость под Excel не добавляется сейчас.
- Курсы (техническое решение исполнителя): primary — cbr.ru XML_daily.asp?date_req=DD/MM/YYYY (поддерживает историю); fallback — open.er-api.com/v6/latest/<base> (только сегодня); ручной ввод — на любую дату. Кэш exchange_rates(date,base,quote). Конвенция: rate = единиц base за 1 quote; amount_base = round(amount * rate). ЦБ: rate = Value/Nominal (запятая→точка); er-api: инверсия rates[quote]. Cross-base через RUB: rate_B_per_Q = (RUB per Q)/(RUB per B).
- Инфраструктурные зависимости сверх ТЗ: reqwest (rustls-tls, json) для HTTP курсов/облака, quick-xml (serde) для XML ЦБ.
- Один household по умолчанию: id 'household-default', создаётся при init (FK схемы раздела 9); имя/валюта из config.
- CLI/GUI контракт Спринта 1: команды accounts_*/categories_*/tags_*/payees_*/transactions_*/transfer_add/rates_*/rate_set/export_csv/balances (DTO kind вместо type).

## 7. Disposition кросс-ревью Спринта 0 (deepseek-v4-pro, 2026-12-04)

- F1/F2 (blocker/major, sqlx): исправлено — feature `macros`+`migrate` (проверено по docs.rs и исходникам sqlx-core 0.8.6 локально); `ensure_migrations_table()` перед `list_applied_migrations()` (в 0.8.6 без аргументов); detection первого запуска по существованию файла ДО connect; тест бэкапа проверяет pre-migration snapshot.
- F3/F4 (major, config-пути): исправлено — GUI set_config вызывает cli_logic::config_set и перечитывает state; init персистит только config+flags, env не записывается.
- F5 (major, wizard-ключи): частично отклонено — ключи frontend совпадают с whitelist core; реально исправлено: тема wizard теперь пишется в config (паритет CLI).
- F6 (clippy): исправлено (derivable Default и пр. по фактическому выводу clippy).
- F7 (VACUUM INTO injection): исправлено экранированием одинарных кавычек.
- F8 (env race в тестах): mutex ENV_LOCK в env-тесте.
- F9 (xtask npm cwd): исправлено current_dir("gui").
- F10 (tauri beforeDevCommand cwd): отклонено как непроверенное — стандартный шаблон Tauri 2 исполняет beforeDevCommand из gui/; проверить при первом `tauri dev`.
- F11 (CSP null): принято как осознанный риск спринта 0 (dev-shell); ужесточение CSP — спринт 8.
- F12 (favicon): неактуально — inline data-URI в index.html.

## 9. Пилот «офисной» схемы делегирования — Спринт 2 (решение пользователя 2026-12-05)

- Мелкие изолированные блоки (CLI-обвязка, UI-экраны по готовым DTO, mock, fixtures) — flash-моделям; критерий приёмки блока = механические проверки, субагент обязан прислать хвост вывода команд.
- Связная и рискованная логика (крипто E2E, CloudProvider trait, manifest-порядок, ключи) — оркестратор или deepseek-v4-pro.
- Ревью каждого блока — модель ≠ автор; итоговое ревью спринта — по раскладке (промежуточное и финальное — deepseek-v4-pro).
- Метрики пилота (фиксировать в отчёте спринта): итерации на блок, время оркестратора на доводку, findings на блок, wall-time. Протокол расхождений: 2+ итерации или спор автор↔ревьюер → оркестратор; систематический паттерн 3+ → обсуждение с пользователем.
- Решение о масштабировании на С3+ — по итогам пилота.

## 10. Решения Спринта 2 (утверждены пользователем 2026-12-05)

- Старт по декомпозиции B1–B9 (пилот §9): связное ядро — оркестратор/v4-pro; B6 CLI-обвязка, B8 GUI-экран облака, B9 mock — flash-блоки.
- E2E-формат (п.1–4 утверждены): контейнер `HFE1`(4B magic) + nonce(24B) + XChaCha20-Poly1305 ciphertext; AAD = относительный путь файла внутри батча (UTF-8); имена файлов открытые (структура §8.1 ТЗ); manifest тоже шифруется; sha256 в manifest — от plaintext; семейный ключ 32B random в OS keychain (keyring, service "finance"); QR payload = {schema_version, provider, url, root, token?, family_key_b64} — секретный, показ только внутри приложений; токены провайдеров — только keychain, в cloud_config хранится token_ref.
- Политика шифрования: WebDAV/S3 — всегда (без отключения); local-folder — plaintext по умолчанию, флаг config `cloud.encrypt=true` включает E2E (решение 18.3).
- S3/MinIO: crate `rust-s3` (tokio-rustls) — согласованное отклонение от фиксированного стека ТЗ.
- Конвенции аутентификации: WebDAV token = "user:password"; S3 url = endpoint, root = "bucket/prefix", token = "access_key:secret_key".
- QR: CLI — ASCII-рендер (crate qrcode); GUI — SVG-base64 рендерится В CORE (render_svg_base64), клиент показывает data-URI. Уточнение 2026-12-05: npm-зависимость qrcode не нужна и не добавлялась.
- DoD-проверка «в облаке только шифротекст»: полный цикл (test/pairing/шифротекст) на local-folder с encrypt=true; WebDAV/S3 — при наличии реального endpoint от пользователя, иначе помечается unverified.

## 11. Disposition промежуточного ревью Спринта 2 (deepseek-v4-pro, 2026-12-05)

- Blocker (S3 virtual-hosted → MinIO недоступен): исправлено — `Bucket::new(..).with_path_style()` (path-style всегда).
- M1 AAD не нормализован: исправлено — `normalize_aad` (схлопывание '/', без ведущего/trailing); EncryptedProvider использует нормализованный AAD; `LocalProvider::resolve` нормализует сегменты идентично (ведущий '/' больше не ломает Windows-join); контракт для Android (S3/S5) — та же нормализация.
- M2 webdav test() ложный успех при 404: исправлено — `mkdir_p("")` теперь делает MKCOL корня; ошибка создания → ошибка test.
- M3 ensure_family_key при выключенном шифровании: исправлено — ключ читается/создаётся только при enabled; disabled+контейнер → ошибка PlaintextMode.
- M4 10с total-timeout для WebDAV: исправлено — отдельный клиент (connect_timeout 15 с, без total-timeout).
- M5 Debug печатал секреты pairing: исправлено — ручной Debug с [redacted] + тест на неутечку token/ключа.
- M6 тавтологичный тест политики: заменён на encryption_enabled-тесты + реальный тест EncryptedProvider (контейнер на диске, PlaintextMode, эквивалентность форм пути AAD).
- M7 нет валидации url/root: исправлено — validate_config (scheme http/https; http только localhost/127.*; s3 root содержит bucket), ошибка InvalidUrl + тесты.
- Отклонение от реестра (QR рендерится в core, а не на клиенте): синхронизировано в §10; npm qrcode не добавлялся.
- Верификация после фиксов: cargo fmt/clippy -D warnings/test 57/57, npm run build, SMOKE S2 PASS (CLI cloud CRUD/test/pair --qr, keyring lifecycle, exit-коды). Живые WebDAV/S3 — unverified (нет endpoint'ов).

## 8. Disposition кросс-ревью Спринта 1 (deepseek-v4-pro, 30 findings, 2026-12-04)

- Blocker 1 (balance в accounts_list): исправлено — accounts::list_with_balances (serde flatten), GUI/CLI используют его.
- Blocker 2 (знак расхода): исправлено — конвенция «expense хранится положительным, знак только при отображении»; UI/mock/оптимистичная строка/редактирование выровнены (txnDisplayAmount, Math.abs в формах).
- Major 3 (атомарность): все многошаговые операции обёрнуты в sqlx::Transaction (add/transfer/update/delete/set_category/tags::delete); сетевые rate_on — до транзакции.
- Major 4 (конечность/положительность): is_finite+>0 на границах amount/rate; GUI min>0 и isFinite.
- Major 5/6 (смена валюты счёта / типа категории при использовании): запрещены (CurrencyInUse / InUse+HasChildren).
- Major 7 (cross-currency дрейф): допуск = 0.5 * 10^-exp(to) * rate_to; тест inexact_cross_currency_drift_within_tolerance (1000 RUB @ 92.3456); doc-комментарий исправлен.
- Major 8 (mock): выровнен с core (знаки, cross-currency через mock-курсы).
- Minor 9–23: исправлены (OFFSET только с LIMIT/LIMIT -1; запрет ';' в тегах; fx_rate round_rate до 8 знаков; HTTP timeout 10 с; er-api fallback при отсутствии валюты в списке ЦБ; семантика balances задокументирована + date в GUI; редактирование перевода обновляет обе ноги; init/config без pool; export --format value_enum (exit 2); --archived Option<bool>; tags::update + UI; экспоненты валют в UI; CSV formula-injection protect; base_currency uppercase+3 буквы; visited/depth-limit в validate_parent + UNIQUE→Duplicate).
- Nit 24–29: исправлены (нейтральный текст InvalidAmount; BOM в CLI-экспорте; print_json через ?; индекс transfer_id (миграция 0002) + WAL + busy_timeout 5 с; pool только для DB-команд; оптимистичная строка только при прохождении фильтра).
- Nit 30 (имя household «Дом» захардкожено): ПРИНЯТО как отклонение — ключа имени в config нет; зафиксировано здесь, изменение не требуется.

## 12. Disposition финального ревью Спринта 2 (deepseek-v4-pro, 2026-12-06)

Вердикт ревью: PASS WITH MINOR (blockers/majors нет).

- **Fixed:** `add_config` — очистка осиротевшего секрета при сбое INSERT; пустой token трактуется как отсутствие. `remove_config` — сначала DELETE строки, затем секрет (не оставляем висячий `token_ref`).
- **Отклонено как некорректное:** «`validate_config` для local принимает пустой url» — пустой url отвергается общей проверкой (`core/src/cloud/mod.rs:268–270`) для всех провайдеров.
- **Отложено на Спринт 4 (hardening импорт-конвейера):** санитизация `..`/`\` в путях webdav/s3; `percent_decode` в WebDAV `list`; диагностика/атомарность S3 `get/put` (re-verify по rust-s3 0.35); валидация формата токенов (`user:pass`, `access:secret`) — проверить на первом реальном endpoint.
- **Принято осознанно:** `build_payload` генерирует семейный ключ и для `local`+`encrypt=false` (pairing plaintext-папки — dev-only, не production-путь); `CloudError::Secret` переиспользуется для несекретных ошибок рендера (косметика); формат `DEMO_FAMILY_KEY` в mock — только демонстрация.
- **Unverified:** живые WebDAV/S3 (нет endpoint'ов), Linux keyring на headless-Linux, AAD-контракт с Android (Спринт 3).

## 13. Спринт 3 — Android окружение и каркас (2026-12-07)

- **Окружение:** Android SDK `C:\Users\Orphen\AppData\Local\Android\Sdk`; `ANDROID_HOME`/`ANDROID_SDK_ROOT` заданы (User), PATH += `platform-tools`/`emulator`; `JAVA_HOME` → `C:\Program Files\Java\jdk-17` (был JDK 11); VirtualBox 7.2.22; cmdline-tools 17093898; установлены platform `android-37.1` + build-tools `37.0.0`.
- **Стек Android:** Gradle 9.9.3 (wrapper), AGP 9.5.3 (built-in Kotlin — `org.jetbrains.kotlin.android` не применяется), Compose-plugin 2.5.0 (задаёт KGP), `compileSdk` 37.1 через new DSL `compileSdk { version = release(37) { minorApiLevel = 1 } }`, `minSdk` 26, JDK 17.
- **Почему 37.1:** Compose 1.13.1 (BOM 2026.12.00) требует API 37.1+; android-37.0/compileSdk=37 недостаточно.
- **Каркас:** `android/` — `settings.gradle.kts`, корневой и `app/build.gradle.kts`, Gradle wrapper, `AndroidManifest.xml`, `MainActivity.kt` (Compose-экран захвата); `assembleDebug` → APK ~13 МБ. `local.properties`, `.gradle`, `build` — в `.gitignore`.
- **Ограничения:** runtime на эмуляторе/устройстве не проверялся; CameraX/WorkManager/pairing QR — следующие инкременты Спринта 3.
- **Room-очередь:** `data/PendingExpense` (контракт expenses.jsonl §7.2 + `status`/`batchId`/`attempts`), `PendingExpenseDao`, `CaptureDatabase` (`capture.db`), `ExpenseQueueRepository`. Codegen — `com.android.legacy-kapt` 9.5.3 (обычный kapt несовместим с built-in Kotlin; KSP 2.3.x на AGP 9.5 ещё не разрешён). Room 2.8.5 не читает Kotlin-metadata 2.5.0 — на kapt-классpath добавлен `org.jetbrains.kotlin:kotlin-metadata-jvm:2.5.0` (по подсказке компилятора).
- **Тесты DAO:** instrumented `androidTest/.../PendingExpenseDaoTest.kt` (Room in-memory, 5 тестов: insert/pending, markStatus, failAttempt, deleteByStatus, replace по client_tx_id) — 5/5 на `Medium_Phone_API_37.0`; запуск `gradlew :app:connectedDebugAndroidTest`.
- **Runtime-проверка:** эмулятор API 37 — установка APK, запуск, добавление позиции (123.45), persistence после `force-stop` (счётчик остался 1); FATAL в logcat нет.
- **CameraX-скан:** camera-core/camera2/lifecycle/view 1.7.0 + `androidx.lifecycle:lifecycle-runtime-compose`; `ui/CameraCapture.kt` (PreviewView через AndroidView, runtime-разрешение CAMERA, `takePicture` → `ReceiptCompressor` downscale≤2000/JPEG85); `data/PendingPhoto(+Dao)` и миграция БД v1→v2 (`capture.db`); `ReceiptRepository` (sha256/размеры/дата). Проверено на эмуляторе: превью, фото (~100 КБ), счётчик «фото 1».
- **WorkManager upload:** `cloud/{CloudSettings,CloudClient,LocalFolderClient,WebDavClient,CloudClientFactory,BatchUploader,UploadWorker,UploadScheduler}.kt`. Локальный dev-провайдер пишет в `files/cloud-sim` (формат идентичен WebDAV/S3); WebDAV — OkHttp, Basic `user:pass`, MKCOL/PUT. Батч `home-finance/inbox/<device>/<batch>/`: фото `img_NNN.jpg`, `expenses.jsonl`, `manifest.json` **последним** (sha256/size/mime в items). Строки → `uploaded` только после успешной записи манифеста; `assignPendingBatch` до отправки (retry переиспользует batch). WorkManager: unique work `receipt-upload`, constraint CONNECTED, backoff 30с, до 5 попыток; UI-счётчики обновляются через `getWorkInfosForUniqueWorkFlow`. `device_id`/`member_id` берутся из `CloudSettings` (исправлено расхождение `device-local` vs UUID). E2E (`HFE1`) — следующий increment (pairing).
- **Проверка upload:** эмулятор API 37 — добавление позиции → WorkManager `Worker result SUCCESS`; в `files/cloud-sim/home-finance/inbox/<device>/<batch>/` появились `expenses.jsonl` + `manifest.json` с корректным `device_id`; счётчик UI вернулся к 0. Инструментальные тесты: `BatchUploaderTest` (структура/манифест/sha256/статусы) — итого 10/10.
- **Pairing + E2E:** ML Kit `barcode-scanning` 17.3.0 (QR-скан), BouncyCastle `bcprov-jdk18on` 1.87 (`XChaCha20Poly1305`, совместим с Rust `chacha20poly1305`), `androidx.security:security-crypto` 1.1.0 — token и семейный ключ в `EncryptedSharedPreferences` (master key в Android Keystore). `PairingPayload.parse` валидирует `schema_version=1`, provider, 32B key; `toSettings` → `encrypt=true` + сохранение `device_id`. `Hfe1` — magic `HFE1` + nonce24 + tag16. **Уточнение AAD:** нормализованный **полный** путь относительно корня облака (`home-finance/inbox/<device>/<batch>/<file>`), как у PC `EncryptedProvider` (формулировку §10 «внутри батча» понимать как путь без ведущего/замыкающего '/'). `CloudClientFactory` оборачивает в `EncryptedCloudClient` при `provider!=local || encrypt`; отсутствие ключа — ошибка (не отправляем plaintext в remote).
- **Проверка pairing/E2E:** QR-экран камеры открывается (ML Kit-сканер запущен, камера привязана); `QrDecodeTest` (ZXing→ML Kit→payload), `Hfe1Test` (roundtrip/AAD/подлог), `PairingPayloadTest`, `CloudSettingsStoreTest` (Keystore roundtrip), `E2eUploadTest` (store+factory→HFE1 в `cloud-sim`, манифест зашифрован) — итого **24/24**. Живое сканирование QR камерой эмулятора не автоматизировано (виртуальная сцена). `EncryptedSharedPreferences` помечен deprecated в 1.1.0 — принято; пересмотреть при обновлении.
- **Авто-обрезка + многостраничность (FR-AND-01):** ML Kit Document Scanner `play-services-mlkit-document-scanner:16.0.0` — штатный GMS-сканер даёт autocrop/perspective/multi-page (`pageLimit=10`, JPEG). `ui/DocumentScanner.kt` запускает через `StartIntentSenderForResult`; результат — `GmsDocumentScanningResult.fromActivityResultIntent` (фактическая сигнатура; не `fromActivityResult`), `pages[].imageUri`. `media/ReceiptImporter.kt` копирует content-URI в app-private файл и сжимает. При первом запуске Play Services докачивает модуль `mlkit.docscan.*` на Play Store AVD. Runtime: сцена авто-обрезана (perspective поправлен), страница импортирована → Room → WorkManager `SUCCESS`; две сессии → два файла; многостраничный review-UI и импорт `pages.map` присутствуют.

## 14. Disposition финального ревью Спринта 3 (deepseek-v4-pro, 2026-12-07)

Вердикт до фиксов: **FAIL** (Blocker B1 + Majors M1/M2).

- **B1 (Blocker, WebDAV):** `mkdir` слал один MKCOL на вложенный путь → 409 на чистом аккаунте (родители отсутствуют). Исправлено: `WebDavClient.levels()` + MKCOL по каждому уровню, 301/405/409 = «уже существует»; тест `WebDavClientTest`. Живой WebDAV всё ещё unverified (нет endpoint).
- **M1 (Major, s3):** `s3` принимался при pairing и молча маршрутизировался в local-folder. Исправлено: `s3` явно отвергается в `PairingPayload.parse` и `CloudClientFactory` (ошибка «не поддерживается»); тест `rejectsS3Provider`.
- **M2 (Major, batchId):** retry генерировал новый `batch_id`. Исправлено: переиспользование назначенного (`knownBatchIds.singleOrNull()`), новый — только при отсутствии.
- **Minors исправлены:** camera unbind через `DisposableEffect` (CameraCapture/QrScanner); retry off-by-one (`runAttemptCount + 1 < MAX_ATTEMPTS`); логирование ошибок `UploadWorker`; фото с пропавшим файлом → `failed` (не висят pending); `CloudSettings.toString` редактирует секреты; `CONNECTED` только для remote (local работает офлайн); статус частичного импорта страниц; `mime` только у photo.
- **Принято/отложено:** `member_id` = `member-default` (FR-AND-06 частично, источник появится позже); `exportSchema=false`; `Base64.DEFAULT`; нет очистки uploaded-строк/файлов (Спринт 7/outbox); deprecated `EncryptedSharedPreferences` (§13).
- **Unverified:** живой WebDAV/S3; WorkManager retry/backoff на реальном сбое; `ReceiptCompressor`/`ReceiptImporter` edge-cases; `member_id` e2e.
- **Верификация после фиксов:** `assembleDebug` + `connectedDebugAndroidTest` — **27/27**.
- **Кросс-языковой вектор HFE1 (закрыт):** Rust `xchacha_vector_matches_android` ↔ Android `Hfe1VectorTest` — ключ `00..1f`, nonce `40..57`, AAD `home-finance/inbox/dev/batch/receipt.jpg`, plaintext `finance-receipt-vector`; обе реализации дают ciphertext `b2506b11…1d39`. Rust **58/58**, Android **28/28** — совместимость BC XChaCha20Poly1305 с Rust `chacha20poly1305` доказана тестом.