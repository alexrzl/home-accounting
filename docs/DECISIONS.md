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
- F11 (CSP null): принято как осознанный риск спринта 0 (dev-shell); CSP ужесточён в Спринте 8 (`default-src 'self'; script-src 'self'; ...`).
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

## 15. Спринт 4 — PC-импорт (2026-12-08)

Решения пользователя (вопросы заданы перед реализацией):
- **Счёт импортированных расходов:** `import.account_id` (или флаг `--account`); если не задан — первый активный счёт в валюте расхода (сортировка по имени); если счёта нет — позиция уходит в `manual_entry`, а не угадывается.
- **Фото чеков:** скачиваются в `<data_dir>/inbox/<device>/<batch>/`, в БД создаётся `receipts.status='downloaded'`; облачные файлы фото-батча НЕ удаляются до OCR-коммита (Спринт 5). Батчи без фото проходят двухфазное удаление целиком.
- **Выбор облака:** `--cloud <id>` → `import.cloud_id` → единственный конфиг; при 0 или >1 конфигах без явного выбора — ошибка `ConfigSelection` (exit 1).
- **Объём Спринта 4:** только core + CLI; GUI-экран импорта/статусы — Спринт 7.

Технические решения:
- **State machine (`import_batches.status`):** `downloaded` → `validated` → (`ocr_pending` при наличии фото) → `committed` → `cloud_deleted`; транспортные ошибки — `retry_queue` (attempts++, лимит `import.max_attempts`, default 5), ошибки валидации/исчерпание попыток — `manual_entry`. `discovered` не персистится (манифест читается до записи). `committed` — фаза 2 удаления; повторный проход видит её и только доудаляет, не импортируя заново.
- **Идемпотентность:** PK `import_batches.batch_id`; существующий `UNIQUE(batch_id, client_tx_id)` в transactions + **UNIQUE** `(source_device, client_tx_id)` (миграция 0004); повторный `client_tx_id` в другом батче того же устройства → `duplicates`, транзакция не создаётся. `import_files` upsert по `(batch_id, filename)`.
- **Двухфазное удаление:** сначала все файлы, `manifest.json` — последним (прерванное удаление не оставляет валидный полу-батч); ошибка → статус остаётся `committed` с error/attempts, следующий проход повторяет. Если `import_files` пуст (crash), удаление идёт по листингу каталога.
- **Даты:** `expenses.jsonl.date` — ISO8601 дата или timestamp; в `transactions.date` пишется `YYYY-MM-DD`. Android пишет локальный `LocalDate.now()`, `created_at` — `Instant` (фикс M1); для offset-aware timestamp берётся календарная дата в offset самого timestamp (тест `+03:00`).
- **Деньги:** `money::round_amount` на границе импорта, `fx_rate` = `rates::rate_on` на дату транзакции с `round_rate` (8 знаков). Для не-base валюты без курса (офлайн) позиция уходит в `manual_entry`; RUB-импорт офлайн работает.
- **Категории/продавцы:** `category_hint` ищется по имени без учёта регистра (сравнение в Rust, чтобы работала кириллица), категория не создаётся автоматически; `payee_hint` нормализуется (`payees::normalize_name`) и при отсутствии создаётся справочник.
- **Валидация manifest:** schema_version=1, batch_id/device_id совпадают с папкой, items непусты, имена — один безопасный сегмент (запрет `..`, `\`, `:`, NUL, percent-encoded обходов), sha256/размер каждого файла проверяются после скачивания, `manifest.json` не может быть item, expense-item обязан называться `expenses.jsonl`, лимиты 32 МБ/файл и 200 файлов/батч.
- **Hardening §12:** `cloud::validate_path`/`validate_entry_name` применяются в WebDAV (url/root) и S3 (prefix/key); WebDAV `list` понимает абсолютные и percent-encoded `href`, отбрасывает небезопасные имена; ошибки S3 PUT/GET/DELETE содержат статус и усечённое тело; токены новых конфигов валидируются (`user:password`, `access:secret`), старые конфиги не ломаются.
- **Headless CLI:** `finance import [--once|--watch] [--headless] [--cloud] [--account] [--interval]`; `--headless` печатает компактный JSON, `--watch` повторяет с `import.interval_secs` (default 60). Exit code 0, если проход выполнен (per-batch `retry_queue`/`manual_entry` — в отчёте и `errors`), 1 — фатальная ошибка (нет конфига/облака/БД).
- **Локальные копии:** после `cloud_deleted` локальный inbox не чистится (аудит/повторный OCR); чистка — при необходимости в Спринте 7.
- **Не входит в С4:** outbox `status/<batch_id>.json` (FR-CLD-09) — Спринт 7; GUI-экран импорта и статусы — Спринт 7; OCR/матчинг — Спринты 5–6. Для фото-батчей статус Android пока не публикуется.

Верификация Спринта 4 (2026-12-08): `cargo fmt`; `cargo clippy --workspace --all-targets -D warnings` — 0; `cargo test --workspace` — **84/84** core (включая 19+ импортных сценариев: идемпотентность, sha mismatch, traversal, retry/delete exhaustion, E2E encrypted local, смешанный фото-батч); Android `assembleDebug` после фикса даты ✅; CLI e2e smoke на local-folder: два батча (фото+расходы и расходы) → 4 транзакции, expense-батч удалён, photo-батч `ocr_pending` с локальным файлом и `receipts.downloaded`, повторный проход — 0 импортов.

Unverified Спринта 4: живые WebDAV/S3 (нет endpoint'ов); watch-режим под длительной нагрузкой; Android-батч с реального устройства; старые Android-очереди с `date = Instant.now()` (UTC) до фикса M1 — дата могла уехать на предыдущий день; смешанный батч до OCR Спринта 5 остаётся `ocr_pending`.

## 16. Disposition финального ревью Спринта 4 (deepseek-v4-pro, 2026-12-08)

Вердикт: **PASS WITH MINOR** (Blockers нет; 1 Major, 3 Minor, 7 Nit). Все замечания рассмотрены.

- **M1 (Major, дата из `Instant`):** исправлено на Android — `ExpenseQueueRepository` пишет `date = LocalDate.now()` (локальный день), `created_at` остаётся `Instant`; импортёр принимает date-only и offset-aware RFC3339 (тест `2026-12-09T00:30:00+03:00 → 2026-12-09`). Старые строки, уже загруженные с UTC-датой, ретроспективно не исправляются — зафиксировано в unverified.
- **m1 (attempts сбрасывался при resume):** исправлено — `downloaded/validated` сохраняют `attempts` из существующей строки; успешный импорт сбрасывает счётчик в 0 перед фазой удаления. Добавлен тест исчерпания retry → `manual_entry`.
- **m2 (дедуп только в приложении):** исправлено — миграция `0004_import_dedup_unique.sql` заменяет индекс на **UNIQUE** `(source_device, client_tx_id) WHERE source_device IS NOT NULL AND client_tx_id IS NOT NULL` (GUI-транзакции с NULL не затрагиваются). Приложение по-прежнему считает duplicate, а не падает на constraint.
- **m3 (смешанный фото-батч с плохой строкой → manual_entry):** исправлено — приоритет у `ocr_pending` при наличии фото; ошибки строк остаются в `error`/отчёте, receipts создаются. Тест `mixed_photo_and_bad_line_stays_ocr_pending`.
- **n1 (лимит после буферизации):** принято как ограничение threat model (family cloud); item.size проверяется до скачивания, manifest ограничен 32 МБ после чтения. Зафиксировано здесь.
- **n2 (URL-reserved символы в именах):** исправлено — `validate_entry_name` отвергает `?`, `#`, `%` (Android-имена их не содержат); тест.
- **n3 (магические строки статусов файлов):** исправлено — константы `FILE_STATUS_IMPORTED`/`FILE_STATUS_DELETED`.
- **n4 (`list_batches` не используется):** принято — публичный API для GUI/статусов Спринта 7, в CLI не выводится.
- **n5 (0.001 RUB → 0.00):** исправлено — округление до проверки `> 0`; тест `amount_rounding_to_zero_is_rejected`.
- **n6 (граница S3-префикса):** исправлено — `strip_prefix` требует `/` после префикса; тест `home-financeX` не срезается.
- **n7 (`--once` no-op):** исправлено — `watch = watch && !once` (флаг остаётся в контракте и конфликтует с `--watch`).
- **Добавлены тесты по рекомендациям ревью:** offset-дата, запрет `manifest.json`-как-item/неверного expense-имени/photo=`expenses.jsonl`, исчерпание retry и delete, терминальный `manual_entry` не переимпортируется, смешанный фото-батч, кросс-девайсный одинаковый `client_tx_id`, округление в ноль. Итог: Rust **84/84**, clippy 0; Android `assembleDebug` ✅.

Unverified после фиксов: те же живые WebDAV/S3, watch под нагрузкой, Android-устройство; старые UTC-даты в уже загруженных очередях.

## 17. Спринт 5 — OCR (2026-12-08)

Окружение (установлено исполнителем, без admin):
- **Tesseract 5.4.0.20240606** — NSIS-инсталлятор извлечён 7-Zip в `%LOCALAPPDATA%\Tesseract-OCR` (UAC не требовался); языки `eng`, `osd`, `rus` (`rus.traineddata` из `tessdata_fast`, 3.86 МБ). Поиск: `ocr.tesseract_cmd` → env `TESSERACT_CMD` → PATH → `%LOCALAPPDATA%` → `Program Files`.
- **Python 3.13** (`C:\Python313`, `py -3.13`): `opencv-python-headless 4.14`, numpy 2.5, Pillow 13, pyzbar 0.1.9, pytesseract 0.3.13, qrcode, pytest, ruff, mypy.
- **PyO3 0.30.1** (`auto-initialize`), Python dev headers/libs из `C:\Python313\libs`. `.cargo/config.toml` задаёт `PYO3_PYTHON=py` (Windows); env имеет приоритет, CI ставит `PYO3_PYTHON=python` + `LD_LIBRARY_PATH` на Linux.

Архитектура:
- **`ocr/finance_ocr/`** — Python-пакет: `preprocess.py` (perspective/deskew/denoise/CLAHE, FR-OCR-01), `qr.py` (pyzbar + OpenCV QRCodeDetector, разбор FNS `t/s/fn/i/fp/n`), `parse.py` (продавец/ИНН/дата/итог/позиции/оплата, confidence), `pipeline.py` (`recognize_receipt` → JSON), тесты. Сетевых вызовов нет.
- **`core/src/ocr/mod.rs`** — PyO3-мост: `sys.path.insert(ocr/)`, импорт `finance_ocr`, вызов в `spawn_blocking` (`recognize_async`), валидация контракта (schema_version, sha256 файла, конечность сумм/confidence, лимиты позиций). `OcrConfig::from_prefs`.
- **`core/src/ocr/receipts.rs`** — OCR-обработка `receipts.status='downloaded'/'ocr_failed'`: запись полей чека, `receipt_items`, `ocr_json`, `error`; статус `recognized` при confidence ≥ `ocr.min_confidence` и отсутствии критичных warnings, иначе `needs_review`; батч → `recognized`/`needs_review` (при наличии `import_batches.error` — `needs_review`). `PyReceiptRecognizer` + trait для тестов. `receipts.attempts` + `MAX_OCR_ATTEMPTS=3`: перманентно падающий чек перестаёт пере-OCR-иться.
- **Миграция `0005_ocr.sql`:** `receipts.payment_type/ocr_json/error/updated_at`, индекс статуса.
- **Импорт:** после `import::run_once` CLI запускает `receipts::process_pending` (если `ocr.enabled` и не `--no-ocr`); импорт пропускает терминальные для S5 статусы `recognized`/`needs_review`, не переимпортируя батч.
- **CLI:** `finance ocr <image>` (отладка, JSON RecognizedReceipt), `finance receipts list [--status]`, `finance receipts ocr [--limit]`; `finance import [--no-ocr]` — OCR автоматически. Headless-отчёт импорта дополняется `ocr`/`ocr_error`.

Контракт и решения:
- **RecognizedReceipt §7.3** сохранён; аддитивно добавлены `receipt.payment_type`, `receipt.field_confidence`, `receipt.preprocess_steps` (обязательные поля не менялись, schema_version=1). Потребители могут игнорировать новые поля.
- **QR ФНС:** `t` (YYYYMMDDTHHMM[SS] или ISO), `s` (decimal), `fn/i/fp/n`; QR-сумма/дата перекрывают OCR (field confidence 0.99), расхождение суммы → warning `qr_total_mismatch`; пустой QR → `qr_not_found`/`qr_not_fns`. Ключ дедупа `sha256(fn+i+fp)` формируется в Спринте 6.
- **Дата:** `purchased_at` — ISO8601 без timezone, как в QR/чеке; локальная семантика. `expenses.jsonl.date` из С4 остаётся date-only.
- **Overall confidence:** среднее word-confidence Tesseract; порог `ocr.min_confidence` (0.6). `needs_review` также при `total_missing`/`date_missing`/`items_missing`/`low_confidence_*`. Field confidence используется для warnings, в БД хранится overall.
- **Позиции:** эвристика «имя до первой суммы + до трёх чисел» (устойчива к мусору OCR в конце строки), qty `N x`, price/sum; имена нормализуются lowercase. Итог — по меткам ИТОГ/ИТОГО/TOTAL/…; fallback — сумма позиций с warning.
- **Валютa:** `ocr.currency` → иначе базовая валюта household.
- **Feature `ocr`:** включён у CLI; GUI собирается без PyO3 (`finance-core` workspace dep `default-features=false`; cli добавляет `features=["ocr"]`), чтобы desktop-приложение не требовало Python DLL до С7/S8. `cargo build --workspace` объединяет фичи и линкует PyO3 через CLI — для чистой GUI-сборки использовать `-p finance-gui`.
- **Runtime:** CLI/тесты требуют `python313.dll` в PATH (локально `C:\Python313`); упаковка Python/Tesseract — Спринт 8. CI ставит Python 3.13 и Tesseract/рус и гоняет отдельную `ocr-python` job (ruff/mypy/pytest).

Верификация Спринта 5 (2026-12-08): Python `pytest` — **9/9**, `ruff check` — 0, `mypy --config-file ocr/pyproject.toml` — 0; Rust `cargo fmt`, `cargo clippy --workspace --all-targets -D warnings` — 0, `cargo test --workspace` — **100/100** (включая receipts-тесты с fake-распознавателем); реальный PyO3-тест `FINANCE_OCR_TEST=1` — PASS; `finance ocr` на синтетическом чеке: QR `fn=9289000100123456`, total 250.00, дата 2026-12-08T20:30, 2 позиции; e2e `finance import` фото-батча: receipt `recognized` (confidence 0.9493), batch `recognized`, items milk/bread, облако не удалено (С6).

Unverified Спринта 5: реальные фото чеков (камеры/эмулятора) и качество Tesseract rus+eng; GUI-OCR (не подключён); упаковка Python/Tesseract в инсталлятор (С8); матчинг/commit чеков — Спринт 6. **Linux runtime PyO3 проверен в Kubuntu 26.04 VM** (см. `docs/LINUX_VM.md`); pyzbar на Linux проверен через pytest/OCR-тест.

## 18. Disposition финального ревью Спринта 5 (deepseek-v4-pro, 2026-12-08)

Вердикт: **PASS WITH MINOR** (Blockers/Majors нет; 13 findings: 7 Minor, 6 Nit). Все рассмотрены.

- **F1 (Minor, total брал последнее совпадение):** исправлено — `STRONG_TOTAL_RE` (ИТОГО/ИТОГ/К ОПЛАТЕ/TOTAL/AMOUNT DUE, с исключением НДС/VAT) приоритетнее `WEAK_TOTAL_RE` (СУММА/ВСЕГО/SUBTOTAL), возвращается первый сильный итог; регрессионный тест «ИТОГО 250 / СУММА НДС 25».
- **F2 (Minor, QR-шум занижал overall):** исправлено — QR-detector возвращает bounding-box; перед Tesseract QR закрашивается белым (`_mask_qr`) на prepared-изображении. E2E confidence вырос 0.5787 → **0.9493**, receipt/batch стали `recognized`; INN/мерчант/позиции распознаются заметно лучше.
- **F3 (Minor, qr_total_mismatch не вёл в ревью):** исправлено — `qr_total_mismatch` и `qr_incomplete` добавлены в триггеры `needs_review`; тест.
- **F4 (Minor, нет лимита OCR-повторов):** исправлено — `receipts.attempts` + `MAX_OCR_ATTEMPTS=3`; после лимита чек остаётся `ocr_failed`/`needs_review` и не пере-OCR-ится; тест.
- **F5 (Minor, неполная валидация контракта):** исправлено — проверки `image_phash` (16 hex), длин merchant/inn/purchased_at/payment_type/qr-полей, конечности `qr.s`, неотрицательности `qr.n`, диапазона `field_confidence`, лимитов warnings/preprocess_steps; тесты.
- **F6 (Minor, env-ключи OCR без guard'ов):** исправлено — `FINANCE_OCR_*` проверяют psm ≤ 13, min_confidence 0..1, 3-буквенную валюту, непустой lang; тест.
- **F7 (Minor, PyO3-мост не в CI):** исправлено — в job `ocr-python` добавлены Rust toolchain и реальный `FINANCE_OCR_TEST=1` тест с `LD_LIBRARY_PATH`; CI теперь проверяет Rust↔Python контракт.
- **F8 (Minor, непокрытые ветки):** добавлены тесты контракта (sha mismatch, phash, total, confidence, длины), missing image, идемпотентность, лимит повторов, batch error → needs_review, несколько чеков в батче, qr mismatch. Итог Rust **100/100**, Python **9/9**.
- **F9 (Nit, doc↔код warning/счёт):** исправлено — DECISIONS §17 использует `qr_not_found`/`qr_not_fns`, счёт pytest 9/9.
- **F10 (Nit, `finance ocr` требовал init):** исправлено — команда обрабатывается в `run_no_db` (config без БД), работает до init.
- **F11 (Nit, merchant_missing/n не триггеры):** принято осознанно — merchant нужен для fallback-ключа С6, но его отсутствие не должно блокировать OCR-статус; сверка `n` с числом OCR-позиций даст ложные срабатывания при потере строк. Вернуться в С6.
- **F12 (Nit, аддитивные поля без schema_version):** принято/задокументировано — обязательные поля §7.3 не менялись; аддитивные поля игнорируются старыми потребителями, потребителей ещё нет.
- **F13 (Nit, последовательный OCR):** принято для MVP; `spawn_blocking` не блокирует реактор, параллелизм/пул — при необходимости в С6–С7.

Верификация после фиксов: Rust **100/100**, clippy 0, fmt 0; Python **9/9**, ruff/mypy 0; реальный PyO3-тест PASS; e2e import+OCR — receipt/batch `recognized` (0.9493), 2 позиции, облако не удалено (С6).

Unverified после фиксов: реальные фото/чеки; CI-job `ocr-python` с PyO3 на Ubuntu — после push; GUI-OCR/упаковка — С7/С8; матчинг/коммит чеков — С6. Linux runtime PyO3 проверен в Kubuntu 26.04 VM 2026-12-09 (`cargo test --workspace` 100/100 + real OCR; `docs/LINUX_VM.md`).

## 19. Спринт 6 — матчинг (2026-12-09)

Решения пользователя (вопросы заданы перед реализацией):
- **GUI в С6:** да — экран «Чеки» и мастер «Новая позиция» (DoD §14 и §13 ТЗ), core+CLI+GUI.
- **Авто-коммит:** только «правило + высокая уверенность OCR» (FR-MAT-05); без правила — `new_item`, при неоднозначности — `needs_review`.
- **Дубликаты:** статус `duplicate`, связь `duplicate_of` с каноническим чеком, транзакция не создаётся; батч считается завершённым и удаляется из облака.
- **Мастер:** расход/доход + сплит по позициям + перевод парой (полный FR-MAT-06).

Технические решения:
- **Миграция `0006_matching.sql`:** аддитивные `receipts.dedup_key/duplicate_of/transaction_id/match_json/matched_at`; таблица `matching_rule_tags(rule_id,tag_id)` для тегов правил (FR-MAT-03; в эскизе §9 колонки тегов нет); индексы `receipts(dedup_key)`, `receipts(image_phash)`, `transactions(receipt_id)`, `matching_rules(pattern)`. JSON-контракты §7 не менялись, `schema_version` не повышался.
- **Дедуп (FR-MAT-01):** приоритет QR-ключа `sha256("fns|fn|i|fp")`; fallback `sha256("fallback|normalized_merchant|YYYY-MM-DD|total.2dp")`; `image_phash` (dHash 64 бита из OCR-контракта §7.3) сравнивается по Хэммингу (порог `matching.phash_distance`, default 8) только при совпадении календарного дня и суммы (±допуск). Если у обоих чеков есть **разные** QR-ключи — phash-дубликат запрещён: два разных фискальных чека с одинаковыми магазином/суммой/днём не должны склеиваться. Fallback-ключ сам по себе **не** делает чек дубликатом: при совпадении продавец+день+сумма требуется подтверждение повтором фото (dHash ≤ порога), иначе чек уходит в `needs_review` (`possible_duplicate` с `duplicate_of`) — это защита от тихой потери второго расхода. Канонический чек — самый ранний не-`duplicate`/не-`rejected`; дубликат наследует `transaction_id` каноника (в т.ч. обновляется, если каноник проведён позже).
- **Матчинг с транзакциями (FR-MAT-02):** кандидаты — `expense`, та же валюта, `|amount-total| ≤ matching.amount_tolerance` (default 0.01), дата ±3 дня (фиксировано ТЗ), только транзакции без `receipt_id`. Продавец — Jaro-Winkler между нормализованными именами (`payees::normalize_name`). Авто-связывание только при **единственном** кандидате с similarity ≥ `matching.fuzzy_threshold`; иначе `needs_review` со списком кандидатов в `match_json`. Любые кандидаты блокируют авто-коммит (защита от дубля расхода); пользователь связывает вручную (`receipts link`/кнопка «Связать»).
- **Правила (FR-MAT-03/07):** `match_type` `exact`/`fuzzy`/`regex`; сравнение с нормализованным текстом (lowercase, без кавычек/орг-форм), regex компилируется с `case_insensitive` (crate `regex`, линейное время); сортировка `priority DESC, rowid`, первое совпадение; валидация при создании (regex компилируется, категория/счёт/теги существуют, priority 0..=1000). Правила применяются к продавцу чека (авто-коммит) и к названиям позиций (заполняют `receipt_items.category_id` как подсказку мастеру/сплиту).
- **Авто-коммит (FR-MAT-05):** только для `recognized` (высокая уверенность OCR и нет критичных warnings), `matching.auto_commit=true`, правило обязано дать существующую **expense**-категорию; счёт — правило → `import.account_id` → первый активный счёт валюты; курс на дату чека; payee создаётся/находится по нормализованному имени; теги правила; вставка транзакции + обновление чека/позиций — одной SQL-транзакцией; статус `auto_committed`.
- **Мастер (FR-MAT-06):** `commit(kind=expense|income|transfer)`; сплит — отдельная транзакция на строку с `receipt_item_id` (FR-MAT-09), сумма строк = итог чека ± `amount_tolerance × кол-во строк`; перевод — связанная пара (`transfer_id`) с `receipt_id` на обеих ногах, без категории/сплита; допускаются существующая или новая категория (в т.ч. общая для сплита, создаётся в той же SQL-транзакции), дата (правится вручную), продавец, комментарий, теги; `amount` позволяет ручной ввод/коррекцию (FR-MAT-08). Создание правила из мастера: pattern = `rule_pattern` или нормализованный продавец, `fuzzy` по умолчанию, category/account/tags из формы, `created_from = receipt_id`, priority 10.
- **Привязка к существующей операции:** `commit::link_existing` проверяет тип `expense`, валюту, допуск суммы, окно ±3 дня и отсутствие другой привязки; выставляет `transactions.receipt_id`, `receipts.transaction_id`, `receipt_items.matched_transaction_id`.
- **Статусы (FR-MAT-04):** чек — `new_item`, `needs_review`, `auto_committed`, `committed`, `duplicate`, `rejected` (+ OCR-статусы С5); неподтверждённый fallback-дубликат — `needs_review` с `match_json.reason=possible_duplicate`. Терминальные — `auto_committed/committed/duplicate/rejected`; батч становится `committed`, когда все его чеки терминальны, иначе `needs_review`. `new_item` не является статусом батча (только чека), чтобы не расширять state machine §8.4.
- **Завершение батча и облако:** после матчинга/ручного коммита/отклонения вызывается `import::finalize_committed` — тот же двухфазный путь файлы→manifest и retry `import.max_attempts`, что в С4. Если облако недоступно (GUI без конфига/keyring), батч остаётся `committed` и дочищается следующим `finance import` (код возврата не ломается).
- **Атомарность:** `transactions::prepare`/`insert` вынесены из `add`, чтобы матчинг вставлял подготовленные записи в свою SQL-транзакцию вместе с обновлением чека; денежные правила/курсы/валидация остаются в `transactions.rs` (без дублирования логики).
- **Зависимости:** добавлены `strsim 0.11` (Jaro-Winkler) и `regex 1` (тип `regex`); `imagehash` **не добавлен** — Python-пайплайн уже отдаёт dHash в `image_phash` по контракту §7.3, повторное хеширование в Rust не нужно (отклонение от перечня стека §3 задокументировано здесь).
- **CLI:** `finance receipts list|ocr|match|review|commit|reject|link` (`manual` — алиас `commit`), `finance rules list|add|remove`; `finance import` после OCR запускает матчинг и дополняет headless-отчёт блоком `matching` (ошибки — в `matching_error`, проход импорта не падает).
- **GUI:** `ReceiptsView.vue` (список/фильтр/правила), мастер с превью фото, позициями, кандидатами, сплитом и созданием правила; Tauri-команды `receipts_list`, `receipt_detail`, `receipt_commit`, `receipt_reject`, `receipt_link`, `receipt_image` (data-URI, лимит 12 МБ), `rules_list/rule_add/rule_delete`; mock-режим для browser-smoke. Экран импорта/статусы батчей — по-прежнему С7.

Unverified С6: живые WebDAV/S3 (нет endpoint'ов); GUI-операции в Tauri-режиме (проверена сборка и mock-логика; визуальный e2e — вручную); реальные фото/чеки и устойчивость dHash; Android-батчи с устройства; outbox статусов/правил — С7.

## 20. Disposition финального ревью Спринта 6 (deepseek-v4-pro, 2026-12-09)

Вердикт: **PASS WITH MINOR** (Blockers нет; 1 Major, 5 Minor, 6 Nit). Все замечания рассмотрены.

- **M1 (Major, fallback-дедуп мог потерять второй расход):** исправлено — fallback-ключ (продавец+день+сумма) больше не даёт `duplicate` сам по себе. Дубликат подтверждается повтором фото (dHash ≤ `matching.phash_distance`); при отсутствии/расхождении phash чек уходит в `needs_review` с `match_json.reason=possible_duplicate` и `duplicate_of`. QR-ключ остаётся сильным. Тесты: `fallback_key_with_matching_phash_is_duplicate`, `fallback_key_without_phash_confirmation_is_possible_duplicate`.
- **m2 (Minor, категории создавались вне SQL-транзакции):** исправлено — `create_category` пишет категорию в ту же `sqlx::Transaction`, что и коммит; проверка суммы сплита выполняется до создания категорий (нет осиротевших записей).
- **m3 (Minor, `link_existing` не проверял тип):** исправлено — SELECT требует `type='expense'`; доход/нога перевода не привязывается.
- **m4 (Minor, TOCTOU при CLI+GUI):** частично исправлено — `run_pending` перечитывает чек и пропускает терминальные/уже матчившиеся; `mark_duplicate` пишет с `AND matched_at IS NULL`. Остаточное окно гонки между перечитыванием и записью принято для single-user local-first (WAL, два процесса — редкий сценарий); полноценные optimistic-lock guards — при необходимости в С7.
- **m5 (Minor, GUI хардкодит допуск сплита 0.01):** принято/задокументировано — UI использует значение по умолчанию `matching.amount_tolerance`; конфиг не проброшен в GUI-DTO. При появлении настроек матчинга в GUI пробросить значение (С7).
- **m6 (Minor, `committed`-батч дочищается только импортом):** принято — повторная очистка идёт через `finance import` (`run_once` → `finalize_committed`); кнопка/статусы батчей в GUI — С7.
- **n7 (Nit, N+1 загрузка правил/перекомпиляция regex):** принято для MVP — правила малочисленны; кэш/`OnceLock` — при росте.
- **n8 (Nit, `transaction_id` дубликата не обновлялся):** исправлено — при коммите/связывании каноника `UPDATE receipts SET transaction_id = ? WHERE duplicate_of = ?` (auto-commit, link, мастер, link_existing).
- **n9 (Nit, `payees.name_normalized` без UNIQUE):** принято — миграция UNIQUE рискованна для существующих БД с дублями; конфликт возможен только при одновременных CLI+GUI, дубли справочника не влияют на деньги.
- **n10 (Nit, `matching_rules.account_id` без FK):** принято — схема §9 не предусматривает FK; при архивировании/удалении счёта `resolve_account` уходит в fallback (`import.account_id`/первый активный), что задокументировано.
- **n11 (Nit, счётчик тестов 131 vs 129):** исправлено — фактический прогон **133/133**, CHANGELOG/PROGRESS синхронизированы.
- **n12 (Nit, терялось время `purchased_at`):** исправлено — `preserved_purchased_at` сохраняет исходный timestamp, если календарная дата не менялась пользователем.
- **Дополнительно (найдено при фиксах):** `receipts.transaction_id/duplicate_of` получили `ON DELETE SET NULL`; удаление транзакции возвращает связанный чек в `new_item` и очищает `receipt_items.matched_transaction_id`; `tags::delete` снимает тег с `matching_rule_tags`; новые категории в мастере валидируются на пустое имя.

Верификация после фиксов: `cargo fmt`; `cargo clippy --workspace --all-targets -D warnings` — 0; `cargo test --workspace` — **133/133**; `npm run build` (vue-tsc strict + vite) — OK; CLI e2e (local-folder + Tesseract/PyO3) — авто-коммит по правилу, `new_item`, ручной коммит+правило, `duplicate`, все батчи `cloud_deleted`, облако пусто.

Unverified после фиксов: те же живые WebDAV/S3, GUI runtime, реальные фото/dHash, Android-батчи, outbox С7.

## 21. Спринт 7 — бюджеты, отчёты, Excel, outbox, Android-статусы (2026-12-09)

Решения пользователя (вопросы заданы перед реализацией):
- **Бюджеты:** лимиты по категориям **и** общий месячный лимит (FR-BUD-01/02).
- **Excel:** `rust_xlsxwriter 0.105`, FR-EXP-01 закрывается полностью.
- **Outbox:** публиковать автоматически на каждом переходе (best-effort), плюс явная CLI-команда.
- **Android:** чтение статусов + экран истории чеков (FR-AND-04).
- **GUI:** включить лёгкий экран импорта/батчей.

Технические решения:
- **Миграция `0007_budgets_outbox.sql`:** `budgets.created_at/updated_at`, частичные UNIQUE-индексы `(category_id, period)` и `(period)` для общего лимита; `import_batches.outbox_status/outbox_published_at`; `outbox_state(key,value,updated_at)` для хэшей справочников.
- **Бюджеты:** `period` строго `YYYY-MM` (7 символов), границы месяца включительно; лимиты хранятся в базовой валюте (`money::round_amount`); один лимит на категорию в периоде и один общий. Прогресс: категория включает всё поддерево (`WITH RECURSIVE`), общий — все расходы периода; конвертация каждой транзакции по `fx_rate` на дату, агрегат — `round_sum`. `warning` = `"80"`/`"100"`; `total_spent` считается один раз по общему факту, `total_limit` — сумма всех лимитов периода.
- **Отчёты:** `ReportFilter {from,to,account_id,category_id,tag_id}`; по умолчанию текущий локальный месяц (`chrono::Local`). Метрики доход/расход/сальдо, `by_category` (включая доходные категории; pie в GUI — только расход), `by_account` (income/expense/net, переводы исключены; суммы в базовой валюте, валюта счёта — справочно), `daily` — 31/30 точек: начальный остаток = initial счетов по курсу на `from` + операции до `from`, далее ежедневный кумулятив с учётом переводов (signed). Фильтр категории включает поддерево; фильтры категории/тега не влияют на график баланса (это поток, не остаток) — подпись в GUI.
- **Excel (FR-EXP-01):** `export::transactions_xlsx` — те же 11 колонок, что CSV; заголовок bold, ширины, денежный формат, freeze panes, autofilter; строки пишутся `write_string` (не формулы — formula injection невозможен). CLI: `finance export --format xlsx --out <file>` (без `--out` — ошибка использования); GUI: base64 + скачивание blob. CSV остаётся.
- **Outbox (FR-CLD-09):** пути `<root>/home-finance/outbox/{categories.json,rules.json,status/<batch_id>.json}`; запись через `CloudProvider` (значит WebDAV/S3 — HFE1, local — по флагу). `status` — контракт §7.4 + аддитивные `kind`/`receipt_id`/`error`; items = чеки батча (client_tx_id = receipt_id для фото) + импортированные транзакции без чека (`kind=transaction`, status `committed`). `categories.json`/`rules.json` — контракт §7.5 + аддитивные `tag_ids`/`created_from` у правил. Идемпотентность: `outbox_hash` (sha256 JSON статуса) и `outbox_state` (хэш данных справочников без `updated_at`); перепубликация также при изменении items (`matched_at/updated_at` чека или новая транзакция позже `outbox_published_at`). Публикация best-effort: после прохода `finance import` (включая промежуточную публикацию после OCR), после `receipts match/commit/reject/link` (CLI и GUI), после GUI-команд импорта; ошибка публикации не ломает импорт/матчинг (отчёт `outbox_error`).
- **Android:** `CloudClient.get` (local/WebDAV), `EncryptedCloudClient.get` → HFE1 decrypt; статусы читаются из `outbox/status/<batch_id>.json`, кэш в Room (`batch_statuses`, миграция v2→v3), экран «Мои чеки» со статусами на русском и кнопкой обновления; неизвестный статус показывается как есть.
- **GUI:** экраны «Бюджеты» (прогресс-бары 80/100), «Отчёты» (`chart.js` + PrimeVue Chart: pie расходов, line баланса), «Импорт» (батчи, запуск импорта без OCR, дочистка `committed`, публикация outbox); `matching_config` Tauri-команда — GUI-сплит использует `matching.amount_tolerance` (закрывает m5 §20). OCR в GUI недоступен (сборка без PyO3) — фото-батчи обрабатываются CLI и остаются `ocr_pending`.
- **Транзакции/бюджеты в разных валютах:** лимиты не пересчитываются при смене базовой валюты (лимит хранится числом в базовой); при смене `general.base_currency` лимиты нужно пересоздать — известное ограничение MVP (документировано).

Unverified С7: живые WebDAV/S3; GUI runtime (сборка/mock); Android на реальном устройстве/эмуляторе (сборка + тесты — по отчёту); повторная съёмка/dHash; outbox на реальном облаке с E2E; Excel открывается в Excel/LibreOffice (проверен openpyxl).

## 22. Disposition финального ревью Спринта 7 (deepseek-v4-pro, 2026-12-09)

Вердикт: **PASS WITH MINOR** (Blockers нет; 1 Major, 5 Minor, 4 Nit). Все замечания рассмотрены.

- **M1 (Major, GUI-решения по чеку не публиковали outbox):** исправлено — `receipt_commit/receipt_reject/receipt_link` Tauri-команды после успеха вызывают `outbox::publish_all` best-effort (как CLI-аналоги); Android получает обновлённый статус без ручной кнопки.
- **m1 (Minor, UTC vs локальные default-периоды):** исправлено — `budgets::current_period()` и default `from/to` отчётов используют `chrono::Local`; GUI и CLI согласованы.
- **m2 (Minor, Android `refresh()` молча глотал ошибки):** исправлено — возвращается `StatusRefreshResult {updated, failed, errors}`, экран истории показывает число ошибок и первую причину; отсутствующий файл по-прежнему не ошибка.
- **m3 (Minor, warning по неокруглённому проценту):** исправлено — процент округляется до 2 знаков до сравнения порогов 80/100.
- **m4 (Minor, график баланса без пояснения):** исправлено — подпись под line-графиком: баланс учитывает все категории/переводы, фильтры категории/тега влияют только на карточки/таблицы.
- **m5 (Minor, валюта счёта vs базовая в отчёте):** исправлено — колонка «Валюта счёта», суммы помечены как базовые (в `by_account` суммы в base, currency — справочно; §21).
- **n1 (Nit, `client_tx_id=receipt_id` для фото):** принято — контракт §7.4 не несёт photo-client-id из Android; item-level сопоставление на Android по receipt_id невозможно, задокументировано в §21.
- **n2 (Nit, произвольный диапазон года в `period_bounds`):** исправлено — диапазон года убран, валидируются формат/месяц и `NaiveDate`.
- **n3 (Nit, `retry_queue` без подписи):** исправлено — «Повтор» в Android-экране истории.
- **n4 (Nit/риск, `category_id` в Tauri invoke):** исправлено — `transactions_set_category` отправляет `categoryId` (camelCase по умолчанию Tauri v2); Tauri-runtime всё ещё unverified.
- **Дополнительно (найдено при фиксах):** outbox перепубликует статус по `outbox_hash` и при изменении items (`matched_at/updated_at` чека или новая транзакция позже `outbox_published_at`), а не только при смене статуса батча; `finance import` публикует промежуточный статус после OCR; `finance receipts ocr` публикует изменившиеся статусы.

Верификация после фиксов: `cargo fmt`; `cargo clippy --workspace --all-targets -D warnings` — 0; `cargo test --workspace` — **144/144**; `npm run build` (vue-tsc strict + vite) — OK; `cargo check -p finance-gui` — OK; Android `assembleDebug`/`assembleDebugAndroidTest` — OK, `testDebugUnitTest` 6/6, `connectedDebugAndroidTest` — **41/41**; CLI e2e local-folder (бюджеты/отчёты/xlsx/outbox/импорт) — PASS.

Unverified после фиксов: те же живые WebDAV/S3 и outbox с E2E, GUI runtime в Tauri (включая имена аргументов invoke), Android на реальном устройстве, Excel в Excel/LibreOffice, смена базовой валюты при существующих лимитах, офлайн-курс для `daily_series`.

## 23. Спринт 8 — packaging, updater, doctor, backup (2026-12-09)

Решения пользователя (вопросы заданы перед реализацией):
- **Python/Tesseract:** вшить portable Python + Tesseract + `tessdata` + OCR-пакет в Windows-инсталлятор.
- **WebView2:** offline installer (не загружать при установке).
- **Подпись:** сгенерировать Ed25519-ключ; приватный ключ вне репозитория, pubkey вшит.
- **Linux:** собрать deb/AppImage в Kubuntu VM и прогнать smoke.
- **Android:** реализовать in-app проверку APK (FR-AND-07).

Технические решения:
- **Версия:** workspace/tauri/Android — `0.8.0` (`versionCode 8`); updater сравнивает semver с `CARGO_PKG_VERSION`.
- **Ключ подписи:** `xtask keygen` → `~/.finance/keys/update-signing.key` (base64 seed 32B, вне git), pubkey hex вшит в `update::UPDATE_PUBKEY_HEX`. `xtask sign <file>` → `<file>.sig` (base64 Ed25519 над байтами). Приватный ключ не попадает в приложение/репозиторий.
- **Updater (FR-UPD-01..07):** `UpdateClient` c провайдерами `github` (`releases/latest/download/manifest.json`), `vps` (`{base_url}/manifest.json`), `s3` (`{endpoint}/{bucket}/manifest.json`), `manual` (локальный manifest). Источники перебираются в порядке `update.sources`; ошибка одного не блокирует следующий (санкционный fallback). Артефакт: кандидаты = `artifact.url` + siblings от `mirrors` (замена `manifest.json` на имя файла), проверка sha256 и Ed25519-подписи **до** запуска. Подпись привязана к версии: `Ed25519(version || '\n' || artifact_bytes)` — подмена версии в манифесте для старого установщика не проходит. Сам manifest не подписан: его `notes/mirrors` могут быть подменены MITM, но исполняемый код без валидной подписи не запускается (низкий риск, документировано). Default — notify-only: `apply` явно скачивает/проверяет и запускает штатный установщик (`launch_installer`), без тихой замены файлов. CLI `update check [--from-file] [--verify]`, `update apply [--from-file]`, `update set-source`; GUI — карточка «Обновления». Конфиг `update.s3.{endpoint,bucket}`, `update.sources`, `update.auto` (default false), env-слой сохраняется.
- **Doctor (FR-DEP-08):** `doctor::run` — integrity_check БД, data_dir/config, cloud-конфиги, OCR (enabled/feature/tesseract/ocr-пакет), курсы (ok, если нет валютных счетов), update-конфиг, backups. Сетевых запросов нет; CLI `finance doctor`, GUI-карточка.
- **Backup (FR-DEP-09):** `backup::create` = `VACUUM INTO`; `backup::restore` читает 16-байтовый SQLite-заголовок, делает safety-бэкап `backups/finance-pre-restore-*` (включая `-wal/-shm`), копирует источник (и его `-wal/-shm`, если это safety-бэкап) через temp+rename, чистит/восстанавливает sidecar'ы. CLI `backup create|restore`; restore выполняется до открытия пула. GUI: `backup_restore` кладёт `restore-pending.db`, восстановление применяется в `setup` до `db::open` при следующем запуске (предупреждение в UI). Восстановление требует закрытого приложения (межпроцессная блокировка не реализована — задокументировано).
- **Windows packaging:** Tauri NSIS per-user, WebView2 offlineInstaller, `bundle.resources` → `python/`, `tesseract/`, `ocr/`, `bin/finance.exe` в каталоге установки. Portable Python/Tesseract собираются `scripts/prepare-resources.ps1` (копия Python 3.13 + site-packages, Tesseract + rus/eng/osd, `ocr/finance_ocr`, release-CLI). `ocr::configure_bundled_runtime` до PyO3 выставляет PATH/PYTHONHOME/PYTHONPATH/FINANCE_OCR_DIR/TESSERACT_CMD; `ocr_dir` ищет `ocr/` и `resources/ocr/`; doctor ищет `tesseract/` и `resources/tesseract/`.
- **CLI в поставке:** `bin/finance.exe` в ресурсах; CLI-паритет без отдельного инсталлятора (путь в каталоге установки).
- **Linux packaging:** deb + AppImage собираются в Kubuntu VM; AppImage smoke под Xvfb (`APPIMAGE_EXTRACT_AND_RUN=1`), deb проверяется `dpkg-deb -c` (установка требует sudo-пароля пользователя).
- **xtask release:** собирает артефакты (NSIS/AppImage/deb/APK) из стандартных каталогов bundle, копирует в `dist/release/<version>/`, пишет `.sha256`/`.sig`, генерирует `manifest.json` (§7.6) с `version/pub_date/notes/platforms/mirrors`; base URL и GitHub-зеркало — env `FINANCE_RELEASE_BASE_URL`/`FINANCE_GITHUB_REPO`.
- **Android FR-AND-07:** `BuildConfig.UPDATE_MANIFEST_URL` (env `FINANCE_UPDATE_URL`) и `UPDATE_PUBKEY_HEX`; манифест парсится org.json, semver-сравнение, скачивание APK в `cacheDir/updates`, лимит 200 МБ, sha256 + Ed25519 (BouncyCastle) до установки; FileProvider + `ACTION_VIEW`/package-archive + `REQUEST_INSTALL_PACKAGES`; UI-диалог с notes/прогрессом. Пустой URL — «источник не настроен».
- **Артефакты ресурсов** (`gui/src-tauri/resources/{python,tesseract,ocr,bin}`, `webview2/`) — в `.gitignore`, собираются скриптом; итоговый NSIS ~300–400 МБ.

Верификация С8 (выполнена): Rust fmt/clippy 0, `cargo test --workspace` **150/150**; GUI build + `cargo check -p finance-gui`; Android JVM **23/23**, instrumented **42/42**; updater e2e (local HTTP, fallback github→vps, `--verify` sha256+Ed25519, подделка отклонена); Windows NSIS **473.6 MB** — тихая установка, `bin\finance.exe --version`, GUI 10 с, bundled OCR (QR/total/2 позиции) при пустом PATH; Linux VM deb **8.0 MB** + AppImage **87.3 MB**, `dpkg-deb` OK, AppImage 25 с под Xvfb без паник; `xtask release` → подписанный manifest windows/linux/android.

Unverified С8: установка на чистой машине без сети/WebView2 (offline installer вшит, проверен на машине с WebView2); Excel/LibreOffice; установка deb через sudo (нет пароля); Android install-prompt на устройстве и проверка подписи APK реальным ключом (в тестах — отказ чужой подписи); GUI-OCR-UI отсутствует; сборка `npx tauri build` требует сети для первого скачивания WebView2/NSIS (готовый installer — офлайн). Manifest обновлений не подписан: `notes/mirrors` могут быть подменены MITM, но артефакт без валидной version-bound подписи не запускается.

## 24. Disposition финального ревью Спринта 8 (deepseek-v4-pro, 2026-12-10)

Первичный вердикт: **FAIL** (1 Blocker, 2 Major). После фиксов повторная проверка: **B1/M1/M2 сняты, новых блокеров нет**; остаточные minors закрыты.

- **B1 (Blocker, правка применённой миграции 0007):** исправлено — 0007 возвращена в точное состояние коммита С7 (с `outbox_hash`), файл `0008_outbox_hash.sql` удалён. `git diff HEAD -- core/migrations/` пуст; свежие и С7-БД идут через одну миграцию (нет `VersionMismatch`).
- **M1 (Major, safety-бэкап без WAL):** исправлено — safety-бэкап сохраняет `-wal/-shm`; restore переносит sidecar'ы источника (если это safety-бэкап), затем чистит/восстанавливает целевые. Восстановление по-прежнему требует закрытого приложения (межпроцессная блокировка не реализована, §23).
- **M2 (Major, updater буферизовал артефакт):** исправлено — `Response::chunk()` с досрочным лимитом 2 ГБ (reqwest feature `stream`); sha256/подпись считаются по тем же байтам.
- **m1 (temp filename из URL):** исправлено — ASCII-санитизация, уникальный каталог с uuid, запрет `..`/`\`.
- **m2 (`xtask sign` без версии):** исправлено — `--version` обязателен, подпись `version\n+bytes`.
- **m3/m4 (release выбирал по mtime/debug APK/deb):** исправлено — desktop-артефакты фильтруются по версии, debug-APK исключён, deb копируется/подписывается, но не публикуется; Android release APK подписан отдельным release-ключом (env, ключ вне git, apksigner OK).
- **m5 (restore читал файл целиком):** исправлено — только 16-байтовый заголовок; integrity_check источника не делается (принято, safety-бэкап + размер).
- **m6 (doctor backups тавтологичен):** исправлено — число `.db`, 0 → `warn` (не влияет на `ok`); GUI показывает warn-строку.
- **m7 (manual/from-file):** исправлено — `manual` убран из `set-source` (CLI+GUI), `apply --from-file` предупреждает о непроверенном файле.
- **m8 (CSP null, F11):** исправлено — CSP Tauri (`default-src 'self'; script-src 'self' http://localhost:5173; style-src 'unsafe-inline'; img data/blob; connect ipc/http://ipc.localhost + dev ws`). Runtime-smoke CSP — после финальной пересборки; dev-HMR разрешён.
- **m9 (semver prerelease):** исправлено — политика только `x.y.z` в Rust/Android/xtask release.
- **n1–n7:** n1 текст GUI исправлен, n5 Android `canRequestPackageInstalls` + настройки; остальные приняты/задокументированы (manifest unsigned, deb не в platforms, sign читает файл в память).

Верификация после фиксов: Rust fmt/clippy 0, `cargo test --workspace` **150/150**; GUI `npm run build` + `cargo check -p finance-gui`; Android instrumented **42/42**, JVM **23/23**, release APK подписан release-ключом (37.3 MB); updater e2e version-bound (fallback/verify/tamper) — PASS; NSIS пересобран с CSP/portable Python; Linux deb/AppImage артефакты сохранены.

Unverified после фиксов: CSP в живом Tauri-окне (проверяется после пересборки установщика), чистая офлайн-машина, AppImage/deb install, Android install-prompt.

## 25. Пост-С8: GUI-OCR и slim-инсталлятор (2026-12-10)

- **GUI-OCR:** `ocr::available()` (cfg feature), Tauri `ocr_available` и `ocr_run(limit)`; `import_run` после импорта вызывает `receipts::process_pending` **до** матчинга. Ошибка OCR (нет Python/Tesseract) не срывает импорт — возвращается `ocr_error`, матчинг/outbox выполняются. Standalone `ocr_run` публикует outbox best-effort. GUI ImportView: кнопка «Распознать чеки» (только если `ocr_available`), счётчики scanned/recognized/needs_review/failed, таблица outcomes; в demo/Linux — предупреждение, OCR через CLI.
- **Slim Python:** `prepare-resources.ps1` больше не копирует `Lib/site-packages` целиком и не мержит user site-packages. Разрешённый набор: `cv2`, `numpy`, `numpy.libs`, `PIL`, `pytesseract`, `pyzbar`, `qrcode` + `packaging`, `typing_extensions`. PyQt6/openai/litellm/huggingface/mypy/pytest/pip/setuptools/PyInstaller не попадают.
- **Размер:** raw resources 679 → **415 MB**; NSIS 451.6 → **387.8 MiB** (406.6 MB). Остаток: WebView2 offline ~127 MB (несжимаем), Tesseract ~177 MB (libtesseract 97 + ICU 29 + DLL/tessdata), Python 212 MB (cv2 110 + numpy 51 + stdlib). Дальнейшее уменьшение — замена Tesseract-сборки/отдельный OCR-pack, не в этом инкременте.
- **Версия:** остаётся 0.8.0, релиз не публикуется; bump — при выпуске.
- **Проверено:** slim-бандл OCR (QR/total/2 позиции) и установленный инсталлятор при пустом PATH/PYTHONHOME; GUI стартует; Rust 150/150, GUI build/check. GUI-кнопка/`ocr_run` в живом окне не автоматизированы (тот же core-путь, что CLI).

## 26. CI release-workflow без публикации (2026-12-11)

- **Файл:** `.github/workflows/release.yml`, только `workflow_dispatch` (input `base_url`), права `contents: read` — нет `gh release`, нет upload на VPS/S3/GitHub Releases.
- **Jobs:** `windows` (setup-python 3.13, pip `--target` allowlist OCR-пакетов, choco Tesseract + `rus.traineddata`, `prepare-resources.ps1 -PythonHome ... -UserSite ... -TesseractRoot ...`, NSIS); `linux` (WebKitGTK, deb+AppImage); `android` (SDK 37.1/build-tools 37, release keystore из секретов, иначе debug); `manifest` (download artifacts, `xtask release`, проверка `manifest.json`).
- **Секреты:** `FINANCE_UPDATE_KEY` — inline base64 seed (xtask теперь принимает и путь, и содержимое); Android: `ANDROID_KEYSTORE_BASE64`/`ANDROID_STORE_PASSWORD`/`ANDROID_KEY_ALIAS`/`ANDROID_KEY_PASSWORD` (опционально). Без ключа workflow собирает `release-unsigned` и предупреждает.
- **Artifacts:** `windows-installer`, `linux-appimage`, `linux-deb`, `android-apk`, `release-signed` (manifest+sig+sha256); retention 7 дней. `base_url` — только URL в manifest, загрузки нет.
- **Ограничения:** сборка требует сеть (WebView2, choco, pip, linuxdeploy); версия не бампается; Tesseract-версия choco может отличаться; публикация — отдельный ручной шаг.
- **Проверка:** YAML/lint, локальный `xtask sign`/`release` с inline-ключом; unsigned run `48828665202` — 4/4 success (`release-unsigned` 525.6 MB); после настройки `FINANCE_UPDATE_KEY` — signed run `48835104081`, 4/4 success, `release-signed` 525.6 MB (manifest job: `Signed manifest` + `Verify manifest`). Android: `setup-android@v3` удалён (пакет `tools` больше не существует), используется предустановленный SDK + `sdkmanager`. Публикация отсутствует (`contents: read`).

## 27. UI: тёмная тема и гамбургер (2026-12-12)

- **Причина «тёмная не тёмная»:** кастомный `main.css` использовал палитру `--p-surface-0/100/200/300`. В PrimeVue 4 это статическая палитра (`--p-surface-0` = `#ffffff` в обоих режимах); dark-режим переопределяет **семантические** токены (`--p-content-background` = `#18181b`, `--p-content-border-color`, `--p-content-hover-background`, `--p-text-color`), а не саму палитру. Поэтому body/header/sidebar оставались белыми, а текст становился белым (белое на белом).
- **Фикс:** все фоновые/бордерные `--p-surface-*` заменены на `--p-content-background`, `--p-content-border-color`, `--p-content-hover-background`; проверено через headless Edge CDP: `.app-dark` → body/header `rgb(24,24,27)`, text `#ffffff`.
- **Гамбургер:** медиа-правило `.header-menu-button { display:none }` перебивалось `.p-button { display:inline-flex }` (одинаковая специфичность, PrimeVue-стили инжектятся позже). Исправлено на `.app-header .header-menu-button` (0,2,0). Теперь ≥768px гамбургер скрыт, sidebar виден; <768px sidebar скрыт, гамбургер открывает drawer; кнопка сворачивания sidebar скрыта на мобильном.
- **Проверка:** CDP 1200px → `menu:none`, `sidebar:block`; 600px → `menu:flex`, `sidebar:none`, `bottom-nav:flex`; dark-скриншот сохранён в `.qwen/tmp/dark-theme.png` (вне git).

## 28. 0.8.1 — шаги визарда «Валюта»/«Счета» и остатки палитры (2026-12-12)

- **Почему визард был заглушкой:** спринт 0 закрывал только skeleton (DoD: «темы/сайдбар персистентны, CLI config работает»), а FR-DEP-02 требует 7 шагов; ни один следующий спринт не включал onboarding, поэтому шаги 1 и 3–8 оставались `<Skeleton>`. Это не регресс 0.8.0, а невыполненный пункт ТЗ.
- **Сделано:** «Валюта» — запись `config.base_currency` через существующий `set_config` (backend/CLI уже поддерживали); «Счета» — `account_add` и список счетов с балансами, валюта счёта по умолчанию = базовая; общий список валют `gui/src/utils/currencies.ts`; «Настройки» → «Основные» с сохранением базовой валюты (раньше только конфиг/CLI/env).
- **Честные заглушки:** язык/облако/pairing/демо больше не рисуют скелетоны — сообщение «появится в следующих версиях», разделы доступны из меню. Язык остаётся нереализованным, пока нет i18n.
- **Тёмная тема — остатки:** в scoped-стилях 6 разделов оставались `--p-surface-50/100/200/300` (16 мест): настройки, импорт, чеки, отчёты, бюджеты, облако → заменены на `--p-content-background/--p-content-border-color/--p-content-hover-background`.
- **Версия 0.8.1:** `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 9` / `versionName = 0.8.1`, demo-версия mock. Причина бампа: установленный на машине `finance-gui.exe` был от 2026-12-10 21:12, а фикс темы — коммит `5cb9fea` от 2026-12-12 00:26; установщик 0.8.0 не содержал фикс. Разные версии нужны, чтобы отличить исправленный инсталлятор и чтобы updater видел обновление.
- **Проверка:** `npm run build` (vue-tsc strict + vite); Playwright по собранному `dist` — тёмная тема `#18181b` в визарде (в т.ч. после клика «Тёмная» и на шагах), USD сохраняется в `finance.config`, счёт создаётся и появляется в списке, «Настройки» с картой «Основные» и тёмными бордерами; `cargo test -p finance-core` **150/150**. **Живая проверка установленного 0.8.1** (12.12, 14:33, `%LOCALAPPDATA%\Finance`, exe 14:32): тема переключается «Светлая ↔ Тёмная» в реальном окне; список валют открывается и выбор сохраняется в конфиг (UAH, тост «Базовая валюта сохранена»); шаг «Счета» рендерится с формой. Создание счёта в живом окне автоматизацией кликов не удалось (позиционирование), но `account_add` проверен в браузерной сборке и в разделе «Счета». CI push — run `48968008877` success; release-workflow 0.8.1 — run `48970107407` **success 4/4** (`windows-installer` 381 MB, deb 8 MB, AppImage 87 MB, APK 25 MB, `release-signed` 501 MB; публикация по-прежнему отложена).
## 29. Иконки: утверждён набор B (2026-12-12)

- **Выбор:** владелец утвердил **вариант B** («скан чека»: рамка видоискателя + чек + линия скана) из набора `branding/icons/`; вариант A («чек с ₽») остаётся запасным макетом. Набор (мастера SVG, PNG 16…1024, ICO, `preview.html`, `README.md`) добавлен в репозиторий.
- **Desktop:** иконки пересобраны `npx tauri icon` из `png/B/tile/1024.png` (тайл 512, rx 112): `32x32/128x128/128x128@2x/icon.png(512)/icon.icns/icon.ico(16…256)` + Store-логотипы; `bundle.icon` расширен, NSIS — `installerIcon: icons/icon.ico` (без него установщик оставался с дефолтной иконкой NSIS — `INSTALLERICON` в сгенерированном `installer.nsi` был пуст).
- **Web:** favicon в `gui/index.html` — inline data-URI B-tile вместо изумрудной литеры «F».
- **Android:** `android/app/src/main/res/mipmap-*` (tile → `ic_launcher` 48…192, circle → `ic_launcher_round`), adaptive icon `mipmap-anydpi-v26/{ic_launcher,ic_launcher_round}.xml` с `drawable/ic_launcher_background.xml` (градиент #6366F1→#4338CA) и foreground из `B-mono/white` (белый силуэт на прозрачном, вписан в безопасную зону 108dp); в `AndroidManifest.xml` добавлены `android:icon`/`android:roundIcon` — до этого иконки у Android-приложения не было вовсе.
- **Ограничения:** в ICO 16–24 px элементы B сливаются (`branding/icons/README.md` §«Что видно на малых размерах»); для трея/16 px нужен упрощённый вариант — не делали. `mono`-SVG с `currentColor` вне CSS рисуется чёрным (в приложении не используется).
- **Версия:** 0.8.2 (Cargo workspace, `tauri.conf.json`, Android `10/0.8.2`, demo mock), чтобы иконки попали в установщик и апдейтер видел новую сборку.
- **Проверка:** `npm run build`; иконки `finance-gui.exe`, `Finance_0.8.2_x64-setup.exe` и установленного exe извлечены (`ExtractAssociatedIcon`) и совпадают с B; установлено 0.8.2 (exe 12.12 17:19), приложение запускается; Android — `assembleDebug` BUILD SUCCESSFUL (APK `versionCode=10`/`0.8.2`, `application-icon` → `mipmap-anydpi-v26/ic_launcher.xml`); NSIS `Finance_0.8.2_x64-setup.exe` 388.5 MiB; CI-release 0.8.2 — run `48985679271` success 4/4 (`windows-installer` 381 MB, deb 8 MB, AppImage 87 MB, APK 25 MB, `release-signed` 501 MB).
## 30. Иконки интерфейса: line 1.5 (2026-12-12)

- **Решение владельца:** стиль **line 1.5**; активный пункт — **line-иконка на подложке** `--p-primary-color` (duotone не используется, оставлен в наборе); размеры **20 px** — сайдбар и шапка, **18 px** — bottom-nav и мелкие действия.
- **Почему:** меню рисовалось юникод-глифами (`navigation.ts`, поле `symbol`): у них разные метрики и оптика, «Чеки» — цветное emoji, которое не перекрашивается в `--p-primary-contrast-color`, `☁`/`⚙` есть не в каждом шрифте, а ширина глифов ломает вертикальный ритм.
- **Как подставлено:** `branding/ui-icons/` (`sprite-line.svg` — 20 `fi-*`, `sprite-duotone.svg` — 20 `fd-*`, `preview.html`, README) добавлен в репозиторий; `AppSprite.vue` инлайнит line-спрайт в `App.vue` один раз (Tauri/CSP-safe, без внешних запросов); `AppIcon.vue` рисует `<svg width="size"><use href="#fi-name"/></svg>` с `currentColor`; `navigation.ts` — `symbol` → `icon`; `AppSidebar` — 20 px, `AppBottomNav` — 18 px, `AppHeader` — `fi-menu`, `fi-sidebar`, `fi-sun`/`fi-moon` вместо текстовых глифов.
- **Почему не duotone:** на цветной подложке активного пункта заливка 16 % не читается и не нужна; line-иконка в цвете `--p-primary-contrast-color` проще и чище. Duotone остаётся для случаев «активный без фона».
- **Открытый нюанс:** подложка активного — `--p-primary-color` темы Aura (**изумруд**), а макеты на согласовании показывали **индиго** бренда. Оставлено изумрудным для консистентности с кнопками; если владелец захочет — primary темы переводится на индиго `#6366F1` отдельным решением. Контраст белого на изумрудном (~2:1) невысокий; это было и до иконок (текст меню), варианты починки — `--p-primary-700` для подложки или смена палитры.
- **Проверка:** `npm run build` (vue-tsc strict + vite); скриншоты собранного `dist` в светлой и тёмной теме, 1200 и 375 px; установлен 0.8.3 — в живом окне сайдбар/шапка/bottom-nav с иконками (desktop и мобильная ширина); CI push — 48991670693 success; release-workflow 0.8.3 — 48991679593 success 4/4 (артефакты пересобраны).

## 31. Канал обновлений — GitHub Releases (2026-12-12, 0.8.4)

- **Решение владельца:** грузим и обновляемся **из GitHub Releases**, без своего VPS/S3. Репозиторий — `alexrzl/home-accounting` (публичный), тег `vX.Y.Z`, релиз помечается `latest`. Публикация на VPS/S3 остаётся опцией (`--base-url`), а не отдельным релизным путём.
- **Как работает:** `xtask release` без `--base-url` пинит артефакты к тегу (`https://github.com/<repo>/releases/download/v<version>/<file>`), а клиент читает манифест из `https://github.com/<repo>/releases/latest/download/manifest.json` — указатель на «последний» остаётся один, но содержимое манифеста ссылается на неизменяемый тег, поэтому манифест и файлы не разъезжаются при выпуске следующей версии. `mirrors` в манифесте — пин-тег и `latest` (взаимный fallback для артефактов; манифест качается только из `latest`).
- **Модель доверия (§7.6 ТЗ):** подписываются **артефакты** (Ed25519, payload = `version || '\n' || bytes`), pubkey вшит в приложение; `sha256`+`signature` лежат в `manifest.json` и проверяются до записи файла и до запуска установщика. Сам `manifest.json` не подписывается — его аутентичность держится на HTTPS к GitHub; подмена манифеста не даёт выполнить чужой код, а привязка подписи к версии ловит и подмену файла от другой версии. Это осознанно: подпись манифеста не защищает от replay старого манифеста, поэтому отдельный конверт не добавлял бы гарантий, но создавал бы иллюзию (формулировки в workflow/docs исправлены — раньше писали «манифест подписан»).
- **Почему версия 0.8.4:** в приложении поменялся дефолт источника (`update.github.repo`, Android `UPDATE_MANIFEST_URL`) и появилась миграция конфига — без нового билда установленный 0.8.3 не смог бы обновиться по GitHub.
- **Миграция:** `Config::load` подставляет `DEFAULT_GITHUB_REPO`, если `update.github.repo` пуст **и** `github` есть в `update.sources`; осознанный пустой репозиторий (github выключен из sources) не перетирается. У существующего `%APPDATA%\Finance\config.toml` поле было пустым.
- **Ревью (deepseek-v4-pro):** FAIL → исправлено: (1) `publish: false` мог публиковать релиз, т.к. булев вход workflow_dispatch может прийти строкой — условие `inputs.publish != false && inputs.publish != 'false'`; (2) формулировки «подписанный manifest» приведены к реальности (см. выше); (3) общий 30-секундный таймаут reqwest рвал скачивание 388 MiB установщика — отдельный клиент на 30 минут; (4) query-string в URL артефакта (подписанные S3-ссылки) ломал имя файла и зеркальный кандидат — срезается (Rust + Android, тесты); (5) `--latest` при повторном прогоне старой версии понижал `latest` — теперь ставится только новому релизу; (6) `mirrors` в манифесте необязателен при десериализации (паритет с Android). Принято без изменений: Authenticode-подпись установщика (SmartScreen «неизвестный издатель») — отдельная тема; GUI `update_apply(from_file)` без предупреждения — осознанный manual-путь.
- **Ограничения:** GitHub отдаёт `latest` с задержкой (publish-шаг делает до 6 попыток); CI-APK пока debug-подписан (нет `ANDROID_KEYSTORE_BASE64`); 388 MiB на релиз, лимит GitHub 2 GB на файл не близко; скачивание артефакта без retry/`Range`-докачки.
- **Проверка (0.8.5):** release-workflow `49008859149` **5/5** → релиз `v0.8.5` (13 assets, `--latest`); `releases/latest/download/manifest.json` = 0.8.5; установщик скачан из релиза (sha256 совпал с манифестом), `/S` → GUI/CLI 0.8.5, `doctor` ok, дашборд в живом окне; `update check` → `available: false`, `source: github`; на 0.8.3 (после установки `update.github.repo`) — `available: true`, `source: github`, пин-URL `v0.8.4`, а `--verify` упал на 30-с таймауте (подтверждение дефекта, закрытого в 0.8.4); `--verify` на 0.8.5 против локальной HTTP-копии релиза → `verified: true`. Прямое скачивание с GitHub на этой машине периодически рвётся провайдером — канал проверен, ограничение сети задокументировано в `PROGRESS.md`.

## 32. 0.8.5 — переводы строк миграций ломали БД между сборками (2026-12-12)

- **Что случилось:** после установки `v0.8.4` (сборка Windows-CI) `finance doctor` на этой машине упал: `migration error: migration 1 was previously applied but has been modified`, хотя миграции в 0.8.4 не менялись. БД при этом цела (`_sqlx_migrations` содержит корректные записи).
- **Причина:** sqlx считает checksum миграции как sha384 от **байтов файла**, вшитого `sqlx::migrate!` при компиляции. Рабочее дерево на Windows с `core.autocrlf=true` отдаёт CI CRLF, локальные сборки — LF, поэтому тот же коммит даёт разные checksum, а существующая БД помнит прежний. Проверено сравнением: sha384 LF-файла `0001_init.sql` = `D12DFD97…`, совпадает с записью в БД (БД создана LF-сборкой), а Windows-CI-сборка считала CRLF-вариант.
- **Фикс:** `.gitattributes` — `core/migrations/*.sql text eol=lf` (чек-аут всегда LF, независимо от autocrlf); тест `embedded_migrations_are_lf_only` в `core/src/db.rs` валит сборку, если миграция вшита с `\r` (проверено искусственным CRLF: тест падает с подсказкой про `.gitattributes`); `DbError::MigrateChanged` добавляет к `VersionMismatch` подсказку, что БД цела, а расходится только текст миграции.
- **Следствие для артефактов:** Windows-установщик `v0.8.4` вшивал CRLF-миграции, поэтому релиз `v0.8.4` **удалён** (release + тег), вместо него публикуется `v0.8.5` (Windows и Linux из одного коммита теперь дают одинаковые checksum). Никто, кроме этой машины, 0.8.4 не ставил.
- **Как поймано:** не тестами, а живой проверкой канала — установленный `0.8.3` сконфигурирован на GitHub, `update check` вернул `available: true`/`source: github`, установщик 0.8.4 скачан из релиза (sha256 совпал с манифестом) и установлен; после установки обнаружился отказ открытия БД. Дополнительно подтвердилось ревью-замечание про 30-секундный таймаут: `0.8.3 update check --verify` не смог скачать 388 MiB (`error decoding response body` через ~30 с) — в 0.8.4+ таймаут 30 минут.
- **Осталось:** БД, созданные сборками с иным autocrlf, требуют бэкапа/переустановки — автопочинки нет (сознательно: молча «исправлять» checksum опаснее, чем показать подсказку).

## 33. Докачка обновления: retry + Range (2026-12-12, 0.8.7)

- **Проблема:** артефакт (388 MiB NSIS) качался одним запросом. На этой машине провайдер периодически рвёт большие загрузки с GitHub (`error sending request` через ~10 с; curl требовал до 8 ретраев), поэтому «Скачать и установить» и `update check --verify` падали, хотя канал и подпись в порядке.
- **Решение:** на один URL до **5 попыток**; каждая следующая продолжает с уже принятых байт (`Range: bytes=N-`, ответ `206`). Если сервер не поддерживает диапазоны и отвечает `200` — буфер перезаписывается с нуля (данные не смешиваются). `416 Range Not Satisfiable` считается признаком «уже всё»: полноту всё равно проверяет sha256 из манифеста, так что доверять серверу не нужно. Пауза между попытками 0.5 → 1 → 1.5 → 2 с (без экспоненты — файл один, а не пул запросов); таймаут одного запроса остаётся 30 минут из 0.8.4.
- **Что не повторяем:** HTTP-ответы с ошибкой (`404/403/5xx`) — добавлен `UpdateError::Http(u16)`, повторяются только `Network` (транспорт, обрыв тела). Иначе мёртвый URL съедал бы все попытки и время.
- **Наблюдаемость:** `DownloadedUpdate.attempts` попадает в JSON `update check --verify` — видно, потребовалась ли докачка.
- **Почему не только retry без Range:** повтор с нуля на 388 MiB при обрыве на 90 % — это ещё 388 MiB трафика; докачка тратит только остаток.
- **Тесты:** мини-HTTP-сервер на `std::net` (без tokio-фич `net`): обрыв после 16 KiB → 2 попытки и полный файл; `404` → ровно один запрос; сервер без `Range` → перезапись буфера. Это детерминированная проверка, реальная сеть слишком нестабильна для таких тестов.
- **Проверка на живой сети:** `cargo run -p finance-cli -- update check --verify` скачал 388 MB с GitHub и вернул `verified: true, attempts: 1` (стабильное окно; на этой же сети 0.8.5 падал). Установленный 0.8.7 из релиза: `update check` → `available: false, source: github`.
- **Осталось:** индикация прогресса скачивания в GUI, повтор запроса манифеста (P0.2), Authenticode-подпись установщика (P0.3, нужен сертификат).

## 34. Повтор запроса манифеста (2026-12-13, 0.8.8)

- **Проблема:** манифест качался одним запросом. На этой машине `github.com` периодически обрывал TLS-хендшейк (`net/http: TLS handshake timeout`, `error sending request` через ~10 с), и `update check` падал целиком, хотя повтор через минуту проходил.
- **Решение:** до **3 попыток** с паузами 0.5 и 1 с; повторяются `Network` (транспорт, TLS, обрыв тела — недокачанный JSON тоже даёт `Network`) и `5xx`. `4xx` не повторяются: `404` в терминах канала = «релиза ещё нет», `403` = нет доступа, повторы только жгут время. Докачка через `Range` для манифеста не нужна — файл ~1.2 KB.
- **Код:** `fetch_json` стал ретрай-обёрткой над `fetch_json_once`; HTTP-ошибки теперь `UpdateError::Http(u16)` (раньше маскировались под `Network`, из-за чего их нельзя было отличить от обрывов).
- **Тесты:** мини-сервер (`std::net`) — обрыв тела манифеста → 2 попытки и успешный разбор; `404` → ровно 1 запрос; `503` → повтор и успех.
- **Проверка:** `cargo test -p finance-core` **163/163**, clippy/fmt чисто; `cargo run -p finance-cli -- update check` с новым кодом читает GitHub-манифест (`source: github`); release-workflow `49077650495` **5/5** → релиз `v0.8.8` (13 assets), установщик из релиза (sha256 = манифест) и тихая установка → GUI/CLI 0.8.8, `doctor` ok, `update check` → `available: false`, `source: github`.
- **Осталось по каналу:** прогресс скачивания в GUI (P0.4), Authenticode-подпись установщика (P0.3, нужен сертификат).

## 35. Прогресс скачивания и «залипание» установщика (2026-12-13, 0.8.9–0.8.10)

- **Задача:** показать в GUI, сколько уже скачано, — раньше кнопка «Скачать и установить» просто крутила спиннер до конца загрузки 388 MiB.
- **Как сделано:** `UpdateClient::download_with_progress(manifest, platform, &mut |принято, ожидаемый|)`; размер из `Content-Length` (для `206` — принято + остаток; `None`, если сервер не сообщил). Tauri-команда `update_apply` эмитит событие `update-progress`, фронтенд слушает через `onUpdateProgress()` и рисует `ProgressBar` с подписью «X из Y · Z%»; если размер неизвестен — индикатор без процента.
- **Найденный дефект №1 (UX):** в 0.8.9 блок прогресса стоял внизу карточки и на 1216×839 оказывался за пределами первого экрана — пользователь его не видел. В 0.8.10 индикатор перенесён сразу под кнопки.
- **Найденный дефект №2 (серьёзный):** `update_apply` мог **навсегда** остаться в состоянии «Скачать и установить». Причина: если скачанный файл не запускается (`ERROR_EXE_MACHINE_MISMATCH`, битый PE), `CreateProcess` в GUI-процессе показывает модальный системный диалог «жёсткой ошибки» и блокирует вызвавший поток. В консольном CLI тот же вызов возвращал `os error 216`, поэтому дефект не был виден из CLI-проверок. Фикс: `launch_installer` на Windows выставляет `SEM_FAILCRITICALERRORS` перед `spawn` — вместо диалога приходит обычная ошибка, UI показывает тост.
- **Побочный эффект проверки:** после обрыва тела запроса повтор иногда брал из пула мёртвое соединение (лишние попытки, `Http(500)` в тестах). Манифест и артефакт теперь качаются с `Connection: close`; в тестовом сервере добавлены graceful shutdown после `flush` (иначе Windows присылал RST вместо ответа), fallback-ответ и мьютекс, сериализующий сетевые тесты.
- **Проверка:** `cargo test -p finance-core` **164/164**, прогон 8/8 без флейков в параллельном режиме; clippy/fmt чисто. Живая проверка прогресса — см. `docs/PROGRESS.md` (release 0.8.10, локальный медленный сервер, скриншот индикатора).

## 36. Android: production-подпись release-APK (2026-12-13, 0.8.11)

- **Что сделано:** в GitHub заданы 4 секрета — `ANDROID_KEYSTORE_BASE64` (base64 от `~/.finance/keys/android-release.jks`, alias `finance`), `ANDROID_STORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`. Job `android` в `release.yml` декодирует keystore в `$RUNNER_TEMP/android-release.jks`, выставляет `FINANCE_ANDROID_KEYSTORE` и собирает `assembleRelease`; `build.gradle.kts` выбирает `signingConfigs.release` при наличии env и падает на debug только локально без него.
- **Ключ:** `CN=Finance, O=Home Accounting, C=RU`, SHA-256 сертификата `96:D7:B3:FC:50:E9:D6:96:9A:92:CD:5E:A9:FB:04:AC:80:84:D7:22:CC:93:55:11:A4:7B:05:C6:3D:24:76:F3`, срок действия до 2054-04-27. **Хранить keystore и пароли обязательно**: смена ключа делает невозможным обновление уже установленных APK (Android не даст поставить APK с другим сертификатом), только удаление и установка заново.
- **Проверка (0.8.11):** release-workflow `49100175795` **5/5**; скачанный из релиза `app-release.apk` — `apksigner verify --print-certs`: `V2 Signer` с тем же SHA-256 `96d7b3fc…76f3` (до 0.8.10 в APK был debug-сертификат); `aapt dump badging`: `versionCode=19`, `versionName=0.8.11`. Установлен на эмулятор `Medium_Phone_API_37.0` (`adb install -r`, перед этим uninstall debug-сборки) — приложение запускается, in-app «Проверить обновление» ходит в GitHub-манифест и показывает «Обновлений нет. Текущая версия: 0.8.11. Последняя версия: 0.8.11».
- **Проверено вживую (18.12.2026, владелец):** обновление Android из приложения выполнено, обновлялся два раза — скачанный APK установлен через системный install-prompt поверх предыдущей версии. Хвост «install-prompt не упражнялся» закрыт.






## 37. Android: сводка расходов из outbox (2026-12-13, Unreleased)

- **Задача:** экран «Чеки» должен показывать «Расходы за месяц» и разбивку по категориям (макет 0.9.0), но `BatchCard` содержит только статус батча.
- **Решение:** аддитивное расширение outbox §7.4 — файл `home-finance/outbox/summary.json`: `{schema_version, generated_at, base_currency, months:[{month:"YYYY-MM", total, categories:[{name, amount, color?}]}]}`. Суммы — только `type='expense'`, приведены к базовой валюте домохозяйства по `fx_rate`, окно 400 дней, месяцы и категории отсортированы по убыванию. Публикуется в `outbox::publish_all` только при изменении стабильной части (без `generated_at`).
- **Android:** `StatusRepository.refreshSummary()` забирает файл в Room-кэш `expense_summary` (БД v4, миграция 3→4); экран «Чеки» показывает сумму, донат и легенду за текущий месяц, при отсутствии данных — прежнюю сводку по статусам. Ошибка сводки не ломает обновление статусов.
- **Обратная совместимость:** файл аддитивный, старые Android-сборки его игнорируют; старые ПК его не публикуют — Android показывает fallback по статусам.
- **Проверка:** `cargo test -p finance-core` **165/165**, `outbox::` 4/4, clippy/fmt чисто; Android JVM **26/26**, instrumented **43/43**; на эмуляторе подложен sample `summary.json` — «12 480 ₽», донат и легенда (скриншоты `design/android-redesign/screens/device/11-summary-light.png`, `12-summary-dark.png`).
- **Осталось:** суммы в детали чека и в списке (нужны per-batch данные) и проверка на реальном WebDAV после публикации ПК.

## 38. Android: живой видоискатель на «Захвате» (2026-12-13, Unreleased)

- **Что сделано:** hero-карточка «Захвата» показывает CameraX `PreviewView`; рядом `ImageCapture` на той же сессии. CTA «Сканировать чек» снимает прямо из карточки, сжимает `ReceiptCompressor` и кладёт файл в Room-очередь (дальше WorkManager). Тап по карточке открывает прежнюю полноэкранную `CameraGate` — fallback и «привычный» путь; FAB на «Чеках» ведёт туда же.
- **Разрешение:** запрашивается только по действию пользователя (CTA/тап по карточке), без автозапроса при старте. Если разрешение уже выдано, preview стартует при открытии вкладки; при уходе с неё сессия освобождается (`DisposableEffect` + `unbindAll`), в фоне CameraX приостанавливается через lifecycle.
- **Почему так:** встроенный preview делает главное действие очевидным (макет 0.9.0), но полноэкранная камера остаётся страховкой на устройствах/сценариях, где встраивание мешает. Inline-снимок не требует второго экрана и не теряет кадр.
- **Проверка:** эмулятор `Medium_Phone_API_37.0` — запрос разрешения, живой кадр (светлая/тёмная тема), inline-снимок попал в очередь и в «Чеки» (2 батча), при переходе на другую вкладку CameraX закрывается (logcat `Camera ... closed`), полноэкранный fallback работает; JVM **26/26**, instrumented **43/43**; скриншоты `design/android-redesign/screens/device/13-live-viewfinder-light.png`, `14-live-viewfinder-dark.png`.
- **Осталось:** проверить на реальном устройстве с настоящей камерой (эмулятор показывает виртуальную сцену) и решить, нужен ли автозапуск preview при выдаче разрешения в первом запуске.

## 39. Android: суммы и категории по батчу (2026-12-13, Unreleased)

- **Что сделано:** `outbox::status_json` (контракт §7.4) аддитивно дополнен `total`, `currency`, `categories`: сумма расходов батча в базовой валюте домохозяйства (`amount * fx_rate`, `money::round_amount`), разбивка по категориям с цветом. Если у батча нет expense-транзакций, поля не сериализуются.
- **Android:** `BatchStatusParser`/`BatchStatusEntity` получили `total`/`currency`/`categoriesJson` (Room БД **v5**, миграция 4→5), `BatchCard` — `total`/`currency`/`categories`; строка «Чеков» показывает сумму, деталь — сумму и список категорий. Старые outbox-статусы без полей дают `null` и рисуются без суммы.
- **Попутно:** цепочка статусов в детали строится по строке статуса, а не по группе, поэтому `committed`/`cloud_deleted` доходят до «Проведён в учёте».
- **Совместимость:** поля аддитивные, старые Android-сборки их игнорируют; старые ПК их не публикуют — UI просто не показывает сумму.
- **Проверка:** `cargo test -p finance-core` **165/165** (outbox 4/4), clippy/fmt; Android JVM **28/28**, instrumented **43/43**; на эмуляторе статус с `total=250` — строка 250 ₽ и деталь с категорией «Продукты» (`screens/device/15-list-amount-light.png`, `16-detail-amount-light.png`).
- **Осталось:** магазин, позиции и время шагов в детали (нужны новые поля outbox), проверка на живом WebDAV.

## 40. WebDAV: OAuth-подключение Яндекс Диска (2026-12-14, 0.10.0)

- **Задача:** у владельца есть OAuth-приложение Яндекс ID «Домашняя бухгалтерия» (ClientID, Client secret, Redirect URI `https://oauth.yandex.ru/verification_code`), но форма «Новый облачный провайдер» принимала только `user:password`: WebDAV-провайдер умел лишь Basic-аутентификацию.
- **Решение (ядро):** `core/src/cloud/oauth.rs` — поток «код подтверждения» по [документации Яндекс ID](https://yandex.ru/dev/id/doc/ru/codes/screen-code): `https://oauth.yandex.ru/authorize?response_type=code&client_id=...&redirect_uri=https://oauth.yandex.ru/verification_code` → пользователь видит код (живёт 10 минут; обычно 7 цифр, но Яндекс может показать и буквенно-цифровой — код не валидируется по формату и отправляется как есть) → `POST https://oauth.yandex.ru/token` с `grant_type=authorization_code`, `code`, `client_id`, `client_secret`. Ответ — `access_token`, `expires_in`, `refresh_token`, `scope`.
- **Хранение:** только `access_token`, в том же секрете keyring `cloud-<id>`, строкой `oauth:<access_token>`. Client secret и refresh-токен не сохраняются. `validate_token` для webdav принимает `user:password` или `oauth:<access_token>`; `WebDavProvider` по префиксу выбирает заголовок: Basic или `Authorization: OAuth <token>` (WebDAV API Яндекса).
- **Почему префикс, а не поле в БД:** конфиг и секрет уже разделены (`token_ref`), префикс не требует миграции `cloud_config` и не меняет pairing-payload: Android получает тот же `token`; обновлённый `WebDavClient` выбирает схему по префиксу (Basic-конфиги и старый pairing совместимы; старый Android на OAuth-конфиге получит 401).
- **Почему без refresh:** для обновления нужны сохранённые `client_id`/`client_secret`; это ещё один секрет и усложнение pairing/Android. В этом инкременте при истечении токена пользователь повторяет поток; `expires_in` печатает CLI. Кандидат на следующий инкремент — store refresh/client credentials и авто-refresh.
- **GUI:** форма «Облако» → Провайдер WebDAV → «Авторизация»: «Логин и пароль (Basic)» / «OAuth (Яндекс Диск)». OAuth-поля: ClientID, Client secret, Redirect URI (подсказка), кнопка «Открыть Яндекс и получить код» (Tauri `open_external_url` открывает в системном браузере только `https://oauth.yandex.ru/authorize?...`), поле «Код подтверждения», кнопка «Получить токен» (`yandex_oauth_exchange`), OAuth-токен (заполняется автоматически, можно вставить готовый access token). URL подставляется `https://webdav.yandex.ru`, его можно изменить.
- **CLI:** `finance cloud yandex-token --client-id <id> --client-secret <secret> [--code <код>]` → JSON `{"token":"oauth:...","expires_in":...,"scope":...}`; без `--code` печатает ссылку и читает код из stdin. Далее `finance cloud add --provider webdav --url https://webdav.yandex.ru --token "oauth:..."`.
- **Требования к приложению Яндекс OAuth:** тип «Приложение для доступа к API или отладки» (Redirect URI `https://oauth.yandex.ru/verification_code`), права `cloud_api:disk.read` и `cloud_api:disk.write`. WebDAV Яндекс Диска доступен на тарифах Яндекс 360.
- **Проверка:** `cargo test -p finance-core` **172/172** (в т.ч. oauth: authorize URL, roundtrip префикса, обмен кода на локальном мини-сервере, ошибка `invalid_grant`, валидация аргументов, заголовок OAuth в WebDavProvider); clippy/fmt чисто (core/cli/gui); GUI `npm run build` (vue-tsc strict); Android JVM **33/33** (новый `WebDavClientAuthTest` 5/5), instrumented не перезапускались (эмулятор не запущен). **Живой Яндекс не проверялся** — нужен реальный ClientID/секрет и тариф 360.
- **Осталось:** живой обмен кода и запросы к `webdav.yandex.ru`, refresh-поток, при желании — выбор OAuth и для других WebDAV-серверов (сейчас заголовок именно `OAuth`, как у Яндекса; у части серверов ожидается `Bearer`).

## 41. Яндекс Диск: REST-провайдер для доступа только к папке приложения (2026-12-14, 0.10.0)

- **Проверка гипотезы:** с токеном только `cloud_api:disk.app_folder` REST-запрос `GET /v1/disk/resources?path=app:/` отвечает `200` и возвращает `path: disk:/Приложения/Домашняя бухгалтерия`; WebDAV API на тот же токен отвечает `401 Unauthorized` (`WWW-Authenticate: Basic realm="Yandex.Disk"`) даже на `/Приложения/Домашняя бухгалтерия/` и `/app:/`. Право `app_folder` в [списке прав WebDAV API](https://www.yandex.ru/dev/yandex-360/disk/webdav/ru/concepts/quickstart?lang=ru) указано, но фактически WebDAV его не принимает — для доступа только к папке приложения нужен REST API.
- **Ограничения Яндекса:** OAuth-права на произвольную выбранную папку нет. Есть `cloud_api:disk.app_folder` (только папка приложения `Приложения/<имя приложения>`, в API — `app:/`; имя = названию приложения, при совпадении добавляется id) и полный доступ (`cloud_api:disk.read` + `cloud_api:disk.write`; для WebDAV также упоминают `yadisk:disk`). Папка приложения создаётся автоматически при первом запросе с подходящим токеном; в ответах API путь показывается как `disk:/Приложения/<...>`, в запросах для этого токена нужен `app:/`.
- **Решение (ядро):** новый провайдер `yandex` — `core/src/cloud/yandex.rs`: базовый URL `https://cloud-api.yandex.net/v1/disk` (в конфиге `url` фиксирован `https://cloud-api.yandex.net`, проверяется `validate_config`), токен только `oauth:<access_token>` (обязателен), `root` — необязательная подпапка внутри папки приложения (пусто — данные сразу в `app:/`). Пути к API — `app:/<root>/<path>`. Маппинг: `test` — GET `/resources?path=app:/...` (404 → создать root), `list` — GET `/resources?path=...&limit=1000&offset=...&sort=name&fields=...` (404 → пустой список), `put` — GET `/resources/upload?...&overwrite=true` → PUT файла на `href` (без OAuth), при 404/409 `DiskPathDoesntExistsError` — `mkdir_p` родителя и повтор; `get` — GET `/resources/download?path=...` → GET `href` с `Authorization: OAuth`; `delete` — DELETE `/resources?path=...&permanently=true`; `mkdir_p` — PUT `/resources?path=...` по уровням, 409 `DiskPathPointsToExistentDirectoryError` = «уже существует». Ошибки API разбираются из `{error, description}` в `CloudError::Remote`.
- **Интеграция:** `PROVIDERS` дополнен `yandex`; `validate_token` для него требует `oauth:<access_token>` (None/пусто/`user:pass` отклоняются); `build_provider` создаёт `YandexDiskProvider`; шифрование для `yandex` всегда включено (как webdav/s3). Pairing-payload не менялся по схеме — передаёт `provider: "yandex"`, `url`, `root`, `token: "oauth:..."`; старый Android без `yandex` в `PairingPayload.PROVIDERS` такой QR отклонит, поэтому для папки приложения нужна обновлённая Android-сборка.
- **GUI:** провайдер «Яндекс Диск (REST, папка приложения)» — тот же OAuth-поток (ClientID/Client secret → код → токен), URL не показывается и фиксируется в `https://cloud-api.yandex.net`, Root — необязательная подпапка внутри папки приложения. WebDAV-провайдер и его OAuth-режим остаются для других WebDAV-серверов и для Яндекс Диска с полным доступом (нужны `cloud_api:disk.read`/`write`, `app_folder` WebDAV не принимает).
- **CLI:** `finance cloud add --provider yandex --url https://cloud-api.yandex.net --token "oauth:..."` (Root по умолчанию пуст); токен получается `cloud yandex-token` или из GUI. `cloud test` проверяет токен и создаёт `home-finance/` в папке приложения.
- **Android:** `YandexDiskClient` (OkHttp + org.json): `app:/`-пути, `mkdir` через PUT `/resources` (409 «уже есть» не ошибка), `put` через upload-href → PUT, `get` через download-href → GET с `Authorization: OAuth` (404 → `null`); `CloudClientFactory`/`CloudSettings`/`PairingPayload`/подписи экранов знают `yandex`. Шифрование E2E — общий `EncryptedCloudClient`, файлы в `app:/home-finance/...`.
- **Проверка:** `cargo test -p finance-core` **179/179** (в т.ч. `YandexDiskProvider`: пути `app:/`, разбор списка, ошибки, ссылки, валидация токена); clippy/fmt чисто (core/cli/gui); GUI `npm run build` (vue-tsc strict); Android JVM **35/35** (`YandexDiskClientTest` 2/2), instrumented не перезапускались (эмулятор не запущен). **Живой прогон с токеном владельца:** `cloud test` → ok; временный пример по реальному API: `test`/`mkdir`/`put`/`list`/`get`/`delete` + автоматическое создание родителя при `put` — успешно; `GET app:/` → `disk:/Приложения/Домашняя бухгалтерия`. Конфиг владельца переведён на `yandex` (id `a6820600-992c-45e8-8949-fc55dfe64635`, Root пусто).
- **Собрано/установлено (14.12):** Windows-установщик `Finance_0.9.1_x64-setup.exe` 388.7 MiB (21:38), тихая установка `/S`, `finance-gui.exe` 23 288 832 Б запускается; установленный CLI `cloud test` → ok (единичный сетевой сбой первого вызова, затем 3/3 ok). APK `android/app/build/outputs/apk/release/app-release.apk` 39 306 328 Б (21:55), release-подпись production-ключом `96:D7:B3:…:76:F3`, `versionCode=21`/`0.9.1`; `adb install -r` на эмулятор `Medium_Phone_API_37.0` поверх 0.9.1 → `Success`, приложение запускается без `FATAL EXCEPTION`, в `classes3.dex` есть `YandexDiskClient`; эмулятор остановлен. **Осталось:** проверить pairing Android с `yandex` (QR с ПК → сканирование), instrumented-тесты не перезапускались; `refresh`-токен по-прежнему не реализован (при истечении — повторить получение кода); REST-провайдер Яндекс-специфичен и не подходит для других серверов (для них WebDAV/S3/local).

## 43. Android: камера по кнопке и поле «Что за покупка?» (2026-12-14, 0.10.0, утверждено)

- **Решение владельца:** утверждён макет `design/android-capture-v2/` (14.12) с рекомендациями: камера по умолчанию выключена, включается кнопкой, выключается вручную и автоматически после снимка; тумблер автозапуска не добавляем; поле «Что за покупка?» необязательное; подсказки — локальная история (категории с ПК — вторым шагом); текст пишется в `category_hint` + `comment`; категории на ПК автоматически не создаются; «Прочее» — обычная подсказка из истории.
- **Камера:** `EmbeddedCameraController` — новый `CameraState.Off`, `release()` возвращает `Off`; `EmbeddedCameraPreview` по-прежнему привязан к композиции, но `CaptureScreen` рендерит его только при `cameraOn`. `CaptureScreen`: `cameraOn` (`remember`, по умолчанию false), `startCamera()`/`stopCamera()`, запрос разрешения с автозапуском после выдачи; CTA «Включить камеру»/«Сканировать чек»/«Камера запускается…»; кнопка «Выключить камеру» поверх видоискателя; после успешного `capture()` — `cameraOn = false` и плашка «Фото добавлено в очередь · камера выключена»; выбор «Многостр.» выключает камеру; уход с вкладки освобождает CameraX через `onDispose`.
- **«Что за покупка?»:** `PurchaseHint` (`normalized` PK, `text`, `lastUsedAt`, `useCount`), `PurchaseHintDao`, Room БД **v6** + миграция 5→6 (таблица `purchase_hints`). `PurchaseHintRules` — `sanitize` (trim, 60 символов), `normalize`, `recent` (до 4 по `lastUsedAt`), `suggest` (contains без учёта регистра; сначала совпадения с начала слова, затем по свежести/частоте; до 5). `ExpenseQueueRepository.addManualExpense(amount, currency, purchaseHint, comment)` пишет `category_hint = hint`, `comment = hint` (если не задан явно) и инкрементирует историю; `FinanceApp` держит `purchaseHints` в состоянии и передаёт в `CaptureScreen`; ручное добавление — suspend-колбэк `(Double, String?) -> Boolean`, поля очищаются только при успехе; снекбар «Добавлено: 250 ₽ · Продукты».
- **UX-исправление по ходу живой проверки:** выпадающие подсказки под полем оказывались под клавиатурой; добавлен `BringIntoViewRequester` на блок подсказок/«Недавних» и `LaunchedEffect` (прокрутка после появления подсказок) — на эмуляторе `Food` виден над клавиатурой при вводе `Fo`.
- **Проверка:** Android JVM **40/40** (`PurchaseHintRulesTest` 5/5), instrumented **43/43** (MigrationTest дополнен `purchase_hints`, миграция 2→6), `assembleDebug`/`assembleDebugAndroidTest`; на эмуляторе `Medium_Phone_API_37.0`: камера выключена при открытии, вкл/выкл вручную, авто-выкл после снимка (плашка), ручной ввод `250` + `Food` → «Добавлено: 250 ₽ · Food», чип «Недавние: Food», подсказка при вводе `Fo`; скриншоты — `design/android-capture-v2/screens/device/01-capture-release.png`, `02-hint-added.png`, `03-suggestions.png`, `04-camera-on.png`, `05-camera-off-again.png`, `06-after-shot.png`. Release-APK (production-подпись, `96:D7:B3:…:76:F3`, `versionCode=21`/`0.9.1`, 39 322 712 Б) установлен на эмулятор и запущен без `FATAL EXCEPTION`.
- **Осталось:** категории с ПК как источник подсказок (второй шаг), версия/релиз не поднимались (локальная сборка 0.9.1).

## 44. Яндекс Диск (REST): повторы сети в провайдере (2026-12-14, 0.10.0)

- **Инцидент:** 14.12 на ПК импорт с Android-батча упал с `manifest download failed: http error: error sending request for url (https://downloader.disk.yandex.ru/...)`; повторный запуск импорта из CLI упал на `list` (`https://cloud-api.yandex.net/v1/disk/resources?path=app:/home-finance/inbox`). `cloud test` в это же время то давал `ok`, то сетевую ошибку; `curl` до downloader — 200. Токен/права/провайдер исправны (ручной прогон `get` скачал `manifest.json`, 399 Б `HFE1`), то есть проблема в нестабильной сети до Яндекса, а не в REST-логике.
- **Решение:** `send_with_retry` в `YandexDiskProvider`: до 5 попыток, экспоненциальная пауза 0.5/1/2/4 с, повтор при `reqwest`-ошибке (транспорт) и HTTP 5xx/429; повтор безопасен (GET идемпотентен, PUT с `overwrite=true`, DELETE идемпотентен, MKCOL-аналог при повторе вернёт 409 «уже существует»). Применён ко всем сетевым шагам провайдера. `import` по-прежнему может уводить батч в `retry_queue` при длительной недоступности — это остаётся штатным механизмом.
- **Проверка:** `cargo test -p finance-core` **180/180** (тест `retries_transient_5xx_until_success`: локальный мини-сервер отдаёт 503 дважды → 3 запроса, затем 200); clippy/fmt. Windows-установщик пересобран (23:18, 388.7 MiB) и установлен; `finance import --once --headless`: 2 батча просмотрено, 1 обработан (импортирована 1 операция), 1 батч `cloud_deleted`, ошибок 0; второй батч (`e5bb62ea-…`) остался `needs_review` (OCR-ветка, не сетевая ошибка). GUI перезапущен.
- **Осталось:** если сетевые сбои станут длительными — можно добавить общий ретрай/таймаут для всех провайдеров и повторы чтения тела ответа; сейчас покрыты только ошибки отправки/5xx/429.

## 45. AI-распознавание чеков через OpenAI-совместимый Vision API (2026-12-15, 0.10.0)

- **Решение владельца:** добавить для распознавания чеков возможность использовать AI-модели; выбран **OpenAI-совместимый Vision API** (один HTTP-интерфейс для OpenAI/OpenRouter/LM Studio/Ollama), режим — **AI первичным движком, Tesseract как фолбэк**, область — **ПК: Windows GUI + CLI** (Android по-прежнему только снимает и отправляет фото).
- **Почему Python, а не Rust:** OCR-конвейер уже живёт в `ocr/finance_ocr` и вызывается из Rust через PyO3; `ai.py` использует только стандартную библиотеку (`urllib.request`, `base64`, `json`), поэтому portable Python/установщик не получают новых зависимостей и лишнего веса. Rust отвечает за конфиг, keyring/env и контракт, Python — за HTTP-запрос, парсинг ответа и общую финализацию.
- **Запрос:** `POST {base_url}/chat/completions` (если `base_url` уже заканчивается на `/chat/completions`, используется как есть), заголовок `Authorization: Bearer <key>` только при непустом ключе; тело — `model` + `messages`: системный промпт «только JSON, ничего не выдумывать» и пользовательский с текстом схемы + `image_url` с data-URL исходного файла (MIME по сигнатуре, максимум 20 МБ). Ответ читается с лимитом 2 МБ, текст достаётся из `choices[0].message.content` (строка или массив частей), JSON — из чистого ответа, ```json-блока или первого JSON-объекта в тексте.
- **Схема ответа модели:** `{merchant, inn, purchased_at, total, payment_type, items:[{name, qty, price, sum}]}`. Нормализация: даты ISO или ДД.ММ.ГГГГ (offset снимается без сдвига — время чека локальное), ИНН только 10/12 цифр, `payment_type` → `cash`/`card`, суммы через `parse_amount`, `qty>0` (иначе 1), суммы позиций считаются из цены/количества при пропуске; пустые/битые позиции отбрасываются, лимит 500.
- **Confidence и защита от автопроводки:** модель не калибрует уверенность, поэтому успешный разбор даёт фиксированные `AI_CONFIDENCE=0.85` для найденных полей/позиций; отсутствующие поля имеют confidence 0 и обычные предупреждения (`total_missing`, `date_missing`, `merchant_missing`, `items_missing`). Если итог не подтверждён фискальным QR (`qr` отсутствует или без `s`), добавляется предупреждение `ai_total_unverified` и `overall_confidence=0.55` (ниже дефолтного порога 0.6). `requires_review` дополнительно считает поводом для ревью `ai_total_unverified` и `merchant_missing`, поэтому неподтверждённая сумма и чек без продавца не попадают в статус `recognized` и не могут быть автоматически проведены (`matching.auto_commit` воздействует только на `recognized`). После ручного/автоматического проведения Tesseract-фолбэк работает как раньше; `ai_failed` сам по себе review не требует.
- **Фолбэк:** AI вызывается только при `ocr.ai.enabled=true`; любая ошибка (не заданы base_url/model, сеть/таймаут, HTTP, невалидный JSON, пустой ответ без полей) переводит чек на прежний Tesseract+QR-конвейер. Причина сохраняется в аддитивных полях `engine` (`ai`/`tesseract`) и `ai_error` (до 500 символов) и в предупреждении `ai_failed`; при успехе AI Tesseract не запускается (и может быть не установлен). QR ФНС читается в обоих режимах и приоритетнее текста/AI: итог и дата из QR перекрывают ответ модели, при расхождении итога — `qr_total_mismatch`. dHash и маскирование QR те же, что у Tesseract-конвейера.
- **Конфиг:** `ocr.ai.{enabled,base_url,model,timeout_secs}` (`enabled` по умолчанию false; `base_url` пустой или `http(s)://...`; `timeout_secs` 5–600, по умолчанию 120) + env `FINANCE_OCR_AI_*`. `Config::canonical_key/get/set` поддерживают эти ключи; старые `config.toml` читаются через `serde(default)`.
- **API-ключ:** в `config.toml` не хранится. Источники по приоритету: env `FINANCE_OCR_AI_API_KEY`, затем keyring (сервис `finance`, запись `ocr-ai-api-key`). `finance config set ocr.ai.api_key <key>` пишет в keyring (пустое значение удаляет), `finance config get ocr.ai.api_key` возвращает `***`/пусто; GUI сохраняет ключ через `AppState.secrets`. Ключ необязателен — локальные LM Studio/Ollama работают без него.
- **CLI:** глобальные настройки применяются в `finance import`/`receipts ocr`; для отладки одного фото `finance ocr --ai/--no-ai` переопределяет движок на один запуск.
- **GUI:** карточка «Распознавание чеков (AI)» в «Настройках» (включение, Base URL, модель, таймаут, ключ: сохранить/удалить); Tauri `ocr_ai_settings/ocr_ai_save/ocr_ai_clear_key`; `doctor` проверяет `ocr_ai` (при включении должен быть задан base_url+model; наличие ключа показывается в деталях и не является ошибкой, т.к. локальные серверы работают без ключа) без сетевых запросов и без раскрытия ключа. Фото чека уходит на указанный пользователем эндпоинт — это явно написано в UI.
- **Совместимость:** поля `engine`/`ai_error` аддитивные; старые `ocr_json` без них читаются через `#[serde(default)]`; `npm`-фронт и Tauri DTO расширены только новыми полями. Версия 0.10.0; релиз — см. `docs/PROGRESS.md`.
- **Проверка подключения и пере-распознавание (2026-12-16):** владелец включил AI, но «Распознать чеки» в «Импорте» не менял уже обработанный чек: `process_pending` брал только `downloaded`/`ocr_failed`, а старый чек от 14.12 был в `needs_review` (Tesseract, `engine` отсутствовал). Добавлены: `receipts::reprocess` (один чек по id; статусы `downloaded`/`ocr_failed`/`needs_review`/`recognized`, финальные отклоняются `NotReprocessable`), `receipts::process_review` (`needs_review` пачкой), CLI `receipts ocr --id/--review`, Tauri `receipt_reocr` (публикует outbox, но матчинг не запускает — решение по чеку остаётся ручным) и кнопки «Распознать» в строке «Чеков»/«Распознать заново» в диалоге. В карточке чека (`matching::detail` → `receipts::ocr_meta`) показываются движок OCR и причина AI-фолбэка (`ai_error`); старые `ocr_json` без полей дают `None`. Для ответа «есть ли подключение» в настройках добавлена кнопка «Проверить подключение»: сохраняет настройки и шлёт реальный мини-запрос с PNG 96×48 («OK») через `test_ai_connection` (Tauri `ocr_ai_test`, PyO3 `ocr::test_ai_async`); проверяет эндпоинт, ключ, модель и приём изображений.
- **Проверка:** Python `pytest ocr/tests` **23/23** (`test_ai.py`: vision-запрос/Bearer/data-URL, markdown-JSON, 401 с редактированием ключа, невалидный JSON, нормализация, приоритет QR, `ai_total_unverified`, ненастроенный AI, диспетчер фолбэка, реальный Tesseract-фолбэк, `test_ai_connection`, повторы после 503); `ruff check ocr` чисто. Rust `cargo test -p finance-core` **187/187** (конфиг `ocr.ai.*`/env, контракт `engine`/`ai_error`, ключ из `SecretStore`, `from_prefs`, `requires_review`, пере-распознавание `needs_review` и отказ для `committed`); `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`; GUI `npm run build` (vue-tsc strict). **e2e через CLI:** mock-сервер → `engine=ai`; недоступный endpoint → `engine=tesseract` + `ai_error` + `ai_failed`. **Вживую 16.12:** `deepseek-flash` (`https://api.deepseek.com`, ключ владельца) — `finance ocr --ai` дал `engine=ai` (продавец «Мясной мир», итог 917,36, дата 2026-12-14 18:17, 1 позиция); чек `eab2928c-…` перераспознан `receipts ocr --id` → в БД `engine=ai`, `ai_error=None`, `warnings=[qr_not_found, ai_total_unverified]`, статус `needs_review` (QR не найден → автопроводка запрещена).
- **Повторы AI-запроса:** `request_chat_completion` делает до 3 попыток с паузой 0,5/1 с при транспортных ошибках (кроме таймаута) и HTTP 429/500/502/503/504; таймаут не повторяется, чтобы не задерживать фолбэк. Тест: мини-сервер 503×2 → 200, 3 запроса.
- **Релиз и GUI-проверка (16.12):** в живом окне Finance нажата кнопка «Проверить подключение» — тост «AI-модель доступна» с ответом «OK»; релиз `v0.10.0` опубликован workflow `49869258657` (5/5), установщик/APK сверены с manifest, локально установлена 0.10.0.
- **Осталось (опционально):** Yandex refresh-токен, проверка pairing Android с провайдером `yandex`, стриминг/сжатие больших фото, сохранение сырого ответа модели для отладки.

## 46. Визард первого запуска: облако, Android QR, первый импорт (2026-12-18, Unreleased)

- **Решение владельца:** согласован план; язык пока ru-only, шаг «Язык» убран (i18n отдельно); «Демо-импорт» трактуется как «Первый импорт» из облака (генератор демо-данных не делается); мастер можно открыть повторно из «Настроек».
- **UX:** 6 шагов: Тема → Валюта → Счета (необяз.) → Облако (необяз.) → Android (необяз.) → Первый импорт (необяз.) → «Завершить». У необязательных шагов кнопка «Пропустить»; ошибки сети/провайдера/импорта показываются и не блокируют; можно пропустить всё и завершить офлайн.
- **Компоненты:** `gui/src/components/CloudProviderForm.vue` — вынесенная из `CloudView.vue` форма провайдера (WebDAV/Яндекс REST/S3/локальная папка, OAuth-поток Яндекса, Client secret не сохраняется); `PairingQr.vue` — загрузка `cloudPair`, QR/SVG, ошибка/повтор, payload свёрнут; `utils/cloud.ts` — общие подписи/подсказки/опции (в т.ч. `local` → «Локальная папка»). `CloudView.vue` и визард используют эти компоненты.
- **Визард:** `FirstRunWizard.vue` — `loadClouds`/`selectCloud`/`testCloud` (список сохранённых подключений, выбор, «Проверить подключение»; после `cloudAdd` автоматически `cloudTest`); pairing — `cloudPair` только по кнопке «Показать QR-код», сброс при уходе; импорт — `importRun`, сводка (`report`, `ocr`), ошибки `ocr_error`/`outbox_error`; при отсутствии облака pairing/import показывают объяснение; `busy` блокирует переходы во время сохранения/импорта. Роут: `SettingsView` → `/wizard?reopen=1`; guard пускает `wizard` при `first_run_done` только если `query.reopen === '1'`; в режиме reopen заголовок «Мастер настройки», кнопка «Закрыть» → «Настройки».
- **Mock:** `mock.importRun()` при наличии облака возвращает пустой успешный `ImportRunDto` (0 батчей), без облака — прежняя ошибка; это даёт полный сценарий в браузерном demo-режиме.
- **Проверка:** `npm run build` (vue-tsc strict + vite) — зелёный; Playwright/Chromium по `dist` — 34/34 проверок: полный путь с сохранением/проверкой локального облака, QR по кнопке, успешный mock-импорт и завершение; CloudView (список, QR-диалог, сохранение через общую форму, отмена сбрасывает форму); повторное открытие и закрытие мастера, reload остаётся на дашборде; «пропустить всё» на ширине 375. `pageerror` нет.
- **Осталось:** i18n/выбор языка — отдельная задача; генератор демо-данных не делался; живая проверка Tauri-окна и установщика после пересборки не выполнялась (в `%LOCALAPPDATA%` установлена 0.10.0). Версия не поднималась.
