# AI_SPEC.md — Домашняя бухгалтерия «Finance»
Версия: 2.1 (финальная) · Дата: 2026-12-04 · Статус: утверждено к разработке
Назначение: единственный источник истины для AI-исполнителя. Все решения зафиксированы; отклонения — только через явное согласование.

---

## 0. Инструкции AI-исполнителю (читать первым)

1. Работай инкрементально по спринтам (раздел 14). Каждый спринт = рабочие коммиты + тесты + краткий CHANGELOG.
2. Не выходи за рамки ТЗ. Нет требования — нет кода. Backlog (раздел 16) не реализовывать.
3. Контракты (разделы 7–10) стабильны. Менять только с версионированием (`schema_version`).
4. Финансовая логика (деньги, матчинг, дедуп, курсы) — обязательные unit-тесты. UI — по возможности.
5. TypeScript strict, Rust `clippy -D warnings`, Python `ruff` + `mypy`.
6. Неоднозначность → задай вопрос, не додумывай. Особенно: суммы, округления, валюты, дедуп.
7. Не ломать local-first: PC работает без облака и без интернета.
8. GUI и CLI используют одно ядро (`core`). Дублирования логики быть не должно.
9. Каждый PR/коммит сопровождается: что сделано, как проверить, какие тесты добавлены.
10. Секреты не логировать. Токены — только в keychain/Keystore. В облако — только шифротекст.

---

## 1. Цель и границы

**Цель:** local-first система учета личных/семейных финансов: desktop-мастер + Android-клиенты захвата чеков, обмен через облачную папку, OCR и авто-матчинг расходов.

**В границах MVP:**
- Учет счетов, транзакций (доход/расход/перевод), категорий, тегов, бюджетов, отчетов.
- Мультивалютность по публичным курсам без ключей/лицензий.
- Семейный захват через Android → облако → PC → OCR → матчинг → расход → удаление из облака.
- Zero-server установка на ПК, GUI-first настройка + полный CLI-паритет.
- Санкционно-устойчивые обновления (зеркала + подпись + ручная установка).

**Вне границ MVP:** см. раздел 16 (Backlog).

---

## 2. Архитектура и роли узлов

| Узел | Роль | Стек |
|------|------|------|
| PC (Master) | Единственный источник истины: БД, импорт, OCR, матчинг, отчеты, бюджеты | Tauri 2 + Rust + Vue3/TS/PrimeVue + Python (PyO3) |
| Android (Capture) | Фото чеков, ручные позиции, офлайн-очередь, загрузка в облако, статусы | Kotlin + Jetpack Compose, CameraX, Room, WorkManager, OkHttp |
| Cloud | Транспортная папка inbox/outbox, НЕ база данных | WebDAV / S3(MinIO) / local folder |

Принципы:
- PC — мастер, Android — тонкий клиент захвата. Прямой синхронизации БД нет.
- Несколько Android-устройств = несколько `device_id`, каждый пишет в свою подпапку inbox.
- Обратный канал outbox: PC публикует справочники, правила, статусы, (опц.) агрегаты.
- Все узлы работают офлайн; облако — только транспорт.

---

## 3. Стек и версии (фиксировано)

- Desktop shell: Tauri 2.x. Frontend: Vue 3 Composition API + TypeScript (strict) + Vite + PrimeVue + Pinia.
- Core: Rust (edition 2021), tokio, sqlx (SQLite), serde, strsim, imagehash, chacha20poly1305/age, keyring.
- OCR: Python 3.11+, вызов из Rust через PyO3 (`auto-initialize`). OpenCV, pyzbar, Tesseract (rus+eng). PaddleOCR — backlog.
- Packaging Python: bundled runtime (python-build-standalone) для релиза; sidecar (PyInstaller) — допустимый fallback по согласованию.
- Android: Kotlin + Compose, CameraX, Room, WorkManager, OkHttp (WebDAV/S3), Android Keystore.
- БД PC: SQLite (sqlx). PostgreSQL НЕ требуется. SQLCipher — опция.
- Хранилище конфигов: `config.toml` + OS keychain. Логи: tracing → файлы.
- CI: GitHub Actions (windows-latest, ubuntu-latest) + локальный release-скрипт (`cargo xtask`/`just`).

---

## 4. Жесткие ограничения и запреты

- Никаких сложных серверных настроек. Установка ПК = инсталлятор, без БД-сервера, без Docker, без admin.
- Никаких лицензий/разрешений/платных ключей для курсов валют и OCR. Только публичные источники.
- НЕ использовать официальный API ФНС «Проверка чека» (требует регистрации/соглашения). QR парсим локально.
- НЕ парсить SMS/email банков, нет банковских интеграций.
- Установка и первый запуск должны работать БЕЗ интернета (WebView2/Python/models в комплекте).
- Обновления НЕ должны зависеть только от GitHub (зеркала + manual обязательны).
- Android распространяется sideload (APK), без зависимости от Play Store.
- Portable-режим и macOS — backlog, не реализовывать сейчас (крючок `resolve_data_dir` заложить).
- Не логировать секреты, суммы в открытом виде в облаке, токены.
- Не менять контракты без `schema_version`.

---

## 5. Функциональные требования (FR)

### 5.1. Счета, транзакции, категории
- FR-ACC-01: CRUD счетов (наличные/банк/карта/инвест), валюта, начальный баланс, архивация.
- FR-ACC-02: Общий баланс и баланс по счетам в базовой валюте.
- FR-TXN-01: Транзакции типов income/expense/transfer. Поля: дата, сумма, валюта, счет, категория, теги, комментарий, вложение.
- FR-TXN-02: Перевод между счетами = две связанные записи, без влияния на общий баланс.
- FR-TXN-03: Массовое редактирование/удаление, фильтры (период/счет/категория/тег/тип).
- FR-TXN-04: Быстрое добавление (floating button на mobile-layout).
- FR-CAT-01: Иерархические категории (parent_id), тип income/expense, цвет.
- FR-TAG-01: Гибкие теги, кросс-категорийная аналитика.
- FR-PAY-01: Справочник payees (продавцы), нормализация имен.

### 5.2. Мультивалютность
- FR-CUR-01: Базовая валюта пользователя + валюты счетов.
- FR-CUR-02: Источник курсов: ЦБ РФ (cbr.ru XML или cbr-xml-daily JSON), fallback open.er-api.com, ручной ввод.
- FR-CUR-03: Кэш курсов по датам; пересчет по курсу НА ДАТУ транзакции, не текущему.
- FR-CUR-04: Курсы справочные, для аналитики; без ключей/регистрации.

### 5.3. Облачный обмен
- FR-CLD-01: Абстракция `CloudProvider` (Rust trait): WebDAV, S3/MinIO, local folder.
- FR-CLD-02: Настройка в обоих приложениях: провайдер, URL, токен, корневая папка.
- FR-CLD-03: Pairing: PC генерирует QR (конфиг облака + ключ шифрования) → Android сканирует.
- FR-CLD-04: E2E-шифрование payloads (XChaCha20-Poly1305/age) семейным ключом. В облаке только шифротекст. Local-folder dev может быть без шифрования по флагу.
- FR-CLD-05: Структура папок и манифест — раздел 8. Манифест пишется последним (атомарность).
- FR-CLD-06: Идемпотентность: batch_id + sha256; таблица processed/import_batches.
- FR-CLD-07: Удаление из облака только после коммита в БД; двухфазно committed→cloud_deleted; retry при ошибке.
- FR-CLD-08: Конкурентность: разные device_id → разные папки; PC единственный потребитель.
- FR-CLD-09: Outbox: categories.json, rules.json, status/<batch_id>.json. Android читает статусы.

### 5.4. Импорт и OCR
- FR-IMP-01: PC скачивает батчи, валидирует манифест (schema_version, sha256), дедуп.
- FR-IMP-02: State machine — раздел 8.4. Ветки ошибок: retry_queue, manual_entry.
- FR-IMP-03: Headless-импорт через CLI (для планировщика).
- FR-OCR-01: Препроцессинг OpenCV (deskew/denoise/contrast/perspective).
- FR-OCR-02: Приоритет QR ФНС: парсим t/s/fn/i/fp/n локально → точные сумма, дата, ключ дедуп. Позиции QR не содержит.
- FR-OCR-03: Распознавание текста Tesseract (rus+eng) для MVP. PaddleOCR — backlog.
- FR-OCR-04: Парсинг строк позиций, ИТОГ/ИТОГО, дата/время, продавец/ИНН, тип оплаты.
- FR-OCR-05: Confidence per field и overall; низкая → needs_review.
- FR-OCR-06: Выходной контракт RecognizedReceipt — раздел 7.3.
- FR-OCR-07: OCR в выделенном worker-потоке, не блокировать UI/async.

### 5.5. Матчинг и «Новая позиция»
- FR-MAT-01: Дедуп чеков: sha256(fn+i+fp) при QR; иначе hash(merchant+date+total). image_phash ловит повтор фото.
- FR-MAT-02: Матчинг против транзакций: сумма±допуск, дата±3 дня, fuzzy продавец (strsim Jaro-Winkler/Levenshtein). Найдено → связать/пропустить/дубликат.
- FR-MAT-03: Матчинг против справочников и matching_rules (паттерн→категория/счет/теги). Нормализация продавца (lowercase, убрать ООО/ИП/кавычки).
- FR-MAT-04: Статусы: auto_committed, needs_review, new_item, duplicate, committed, rejected.
- FR-MAT-05: Высокая уверенность + правило → авто-коммит как расход.
- FR-MAT-06: Мастер «Новая позиция»: распознанное имя/кол-во/цена/сумма; запрос категории (существующей/новой), типа (расход/доход/перевод), счета, тегов; сплит; чекбокс «создать правило».
- FR-MAT-07: Обучение правилам: созданные правила сохраняются в matching_rules, применяются в будущем.
- FR-MAT-08: OCR провалился → ручной ввод по фото.
- FR-MAT-09: Traceability: transactions.receipt_id / receipt_item_id.

### 5.6. Android
- FR-AND-01: Захват CameraX, автокроп, многостраничные чеки, локальное сжатие.
- FR-AND-02: Ручные позиции: сумма, категория (из outbox), дата, комментарий → expenses.jsonl.
- FR-AND-03: Офлайн-очередь Room, WorkManager retry, опция «только Wi-Fi».
- FR-AND-04: Статусы из outbox/status/<batch_id>.json (принято/распознано/требует проверки/добавлено).
- FR-AND-05: Pairing скан QR от PC → автонастройка облака + ключа.
- FR-AND-06: Идентификация member_id + device_id.
- FR-AND-07: In-app проверка версии по update-манифесту (platform android), скачивание APK, prompt установки.

### 5.7. Бюджеты и отчеты
- FR-BUD-01: Лимиты на месяц по категориям и в целом.
- FR-BUD-02: Progress bars (PrimeVue), предупреждения 80%/100%.
- FR-RPT-01: Дашборд метрик за месяц.
- FR-RPT-02: Круговые диаграммы расходов по категориям, линейные графики баланса.
- FR-RPT-03: Фильтры отчетов: период/счет/категория/тег.
- FR-EXP-01: Экспорт CSV/Excel.

### 5.8. Развертывание, конфиг, CLI
- FR-DEP-01: Zero-server: инсталлятор, без БД-сервера/Docker/admin.
- FR-DEP-02: GUI-first: first-run wizard (язык/тема/валюта/счета/облако/Android pairing/импорт).
- FR-DEP-03: CLI-паритет: все настройки и операции доступны из консоли (раздел 10).
- FR-DEP-04: Конфиг config.toml + keychain; приоритет flags > env(FINANCE_*) > config > defaults.
- FR-DEP-05: Data dir: %APPDATA%/Finance (Win), XDG (Linux). Крючок resolve_data_dir под portable.
- FR-DEP-06: Миграции sqlx при старте, бэкап перед миграцией.
- FR-DEP-07: Логи tracing → файлы, уровни в настройках.
- FR-DEP-08: Диагностика doctor: проверка БД/конфига/облака/OCR/курсов.
- FR-DEP-09: Бэкап/восстановление SQLite .backup через GUI и CLI.
- FR-DEP-10: Установка офлайн ≤2 мин; WebView2 offline + Python + Tesseract models в комплекте.

### 5.9. Обновления
- FR-UPD-01: UpdateProvider trait: GitHubReleases, StaticHttp(VPS), S3/MinIO, LocalFile.
- FR-UPD-02: Манифест с mirrors, подпись независима от хоста, pubkey вшит.
- FR-UPD-03: Fallback GitHub→VPS→manual; недоступность GitHub не ломает обновление.
- FR-UPD-04: UI: проверить/выбор источника/установить из файла/отключить автопроверку.
- FR-UPD-05: CLI: update check/apply/--from-file/set-source.
- FR-UPD-06: Default notify-only, не тихая автоустановка.
- FR-UPD-07: Те же зеркала для OCR-моделей и Android APK.

---

## 6. Нефункциональные требования (NFR)

- NFR-01: Local-first: PC без облака/интернета работает полностью (кроме курсов/облака).
- NFR-02: Android офлайн-очередь, синхронизация при сети.
- NFR-03: OCR ~2–5 с/чек на CPU; батчи в фоне; оптимистичный UI.
- NFR-04: Безопасность: SQLCipher опция, OS keychain/Keystore токены, E2E облако.
- NFR-05: Надежность: retry-очереди, идемпотентность, бэкапы, экспорт CSV.
- NFR-06: UI: темы свет/тьма, персистентный сайдбар, адаптив PC/Laptop/Mobile, PrimeVue Skeleton/ProgressBar.
- NFR-07: Производительность: FCP < 1.5 с, lazy-load отчетов.
- NFR-08: Качество: TS strict, clippy -D warnings, ruff+mypy, unit-тесты финансовой логики.
- NFR-09: Обновления санкционно-устойчивы (зеркала+подпись+manual).
- NFR-10: Установка без admin/сети/сервера; первый запуск без сети.

---

## 7. Контракты данных (JSON)

### 7.1. manifest.json (inbox batch)
```json
{
  "schema_version": 1,
  "batch_id": "uuid",
  "device_id": "uuid",
  "member_id": "uuid",
  "created_at": "ISO8601",
  "app_version": "string",
  "items": [
    {"type": "photo", "file": "img_001.jpg", "sha256": "hex", "size": 123456, "mime": "image/jpeg"},
    {"type": "expense", "file": "expenses.jsonl", "sha256": "hex", "size": 1234}
  ]
}
```

### 7.2. expenses.jsonl (одна строка = одна позиция/транзакция)
```json
{"schema_version":1,"client_tx_id":"uuid","member_id":"uuid","device_id":"uuid","type":"expense","amount":123.45,"currency":"RUB","date":"ISO8601","category_hint":"Продукты","payee_hint":"Магнит","comment":"...","created_at":"ISO8601"}
```

### 7.3. RecognizedReceipt (OCR output)
```json
{
  "schema_version": 1,
  "receipt": {
    "merchant": "string|null", "inn": "string|null",
    "purchased_at": "ISO8601|null", "total": 1234.56, "currency": "RUB",
    "qr": {"fn":"string","i":"string","fp":"string","s":1234.56,"t":"ISO8601","n":1},
    "items": [
      {"name_raw":"string","name_normalized":"string","qty":2.0,"price":100.0,"sum":200.0,"confidence":0.92}
    ],
    "image_sha256":"hex","image_phash":"hex",
    "overall_confidence":0.88,
    "warnings":["string"]
  }
}
```

### 7.4. outbox/status/<batch_id>.json
```json
{"schema_version":1,"batch_id":"uuid","status":"committed|needs_review|rejected|cloud_deleted","processed_at":"ISO8601","items":[{"client_tx_id":"uuid","transaction_id":"uuid|null","status":"auto_committed|needs_review|new_item|duplicate|rejected","reason":"string|null"}]}
```

### 7.5. outbox/categories.json и rules.json
```json
{"schema_version":1,"updated_at":"ISO8601","categories":[{"id":"uuid","name":"string","type":"expense|income","parent_id":"uuid|null","color":"#hex"}]}
{"schema_version":1,"updated_at":"ISO8601","rules":[{"id":"uuid","pattern":"string","match_type":"fuzzy|regex|exact","category_id":"uuid","account_id":"uuid|null","priority":10}]}
```

### 7.6. update manifest (раздел 12.4)
```json
{
  "version":"1.2.0","pub_date":"ISO8601","notes":"string",
  "platforms":{
    "windows-x86_64":{"url":"string","signature":"string","sha256":"hex"},
    "linux-x86_64":{"url":"string","signature":"string","sha256":"hex"},
    "android":{"url":"string","signature":"string","sha256":"hex"}
  },
  "mirrors":["https://github.com/<repo>/releases/download/v1.2.0/manifest.json","https://<vps>/finance/manifest.json"]
}
```

---

## 8. Протокол облачного обмена

### 8.1. Структура папок
```
<root>/home-finance/
  inbox/<device_id>/<batch_id>/
    manifest.json        # пишется ПОСЛЕДНИМ
    img_001.jpg ...
    expenses.jsonl
  outbox/
    categories.json
    rules.json
    status/<batch_id>.json
  archive/               # опция вместо удаления
```

### 8.2. Правила надежности
- Атомарность: файлы первыми, manifest последним. PC читает только валидные манифесты.
- Идемпотентность: batch_id + sha256; import_batches предотвращает повтор.
- Удаление: только после коммита; двухфазно committed→cloud_deleted; retry при ошибке; повторный импорт исключен.
- Конкурентность: device_id изолирует папки; PC единственный потребитель.
- Шифрование: E2E семейным ключом; в облаке только шифротекст. Local-folder dev — по флагу.
- Pairing: QR от PC содержит конфиг облака + ключ; Android сканирует.

### 8.3. Облачные провайдеры
- WebDAV: Яндекс.Диск (webdav.yandex.ru), Nextcloud, Mail.ru Cloud.
- S3/MinIO: на VPS пользователя.
- Local folder: отладка без сети.
- Лицензии не нужны: публичные протоколы, персональное использование.

### 8.4. State machine импорта
```
discovered → downloaded → validated → ocr_processing → recognized
→ matching → [auto_committed | needs_review] → user_confirmed
→ committed → cloud_deleted → done
Ошибки: ocr_failed → manual_entry; download_failed/delete_failed → retry_queue
```

---

## 9. Схема БД (SQLite, эскиз DDL)

```sql
-- households / members / devices
CREATE TABLE households(id TEXT PK, name TEXT, base_currency TEXT, created_at TEXT);
CREATE TABLE members(id TEXT PK, household_id TEXT FK, name TEXT, role TEXT);
CREATE TABLE devices(id TEXT PK, member_id TEXT FK, platform TEXT, name TEXT, paired_at TEXT);

-- accounts / categories / payees / tags
CREATE TABLE accounts(id TEXT PK, household_id TEXT FK, name TEXT, type TEXT, currency TEXT, initial_balance REAL, is_archived INT);
CREATE TABLE categories(id TEXT PK, household_id TEXT FK, name TEXT, type TEXT, parent_id TEXT, color TEXT);
CREATE TABLE payees(id TEXT PK, household_id TEXT FK, name TEXT, name_normalized TEXT, inn TEXT);
CREATE TABLE tags(id TEXT PK, household_id TEXT FK, name TEXT);

-- transactions
CREATE TABLE transactions(id TEXT PK, household_id TEXT FK, account_id TEXT FK, category_id TEXT, payee_id TEXT,
  type TEXT, amount REAL, currency TEXT, fx_rate REAL, date TEXT, comment TEXT,
  receipt_id TEXT, receipt_item_id TEXT, source_device TEXT, batch_id TEXT, client_tx_id TEXT, created_at TEXT);
CREATE TABLE transaction_tags(transaction_id TEXT FK, tag_id TEXT FK);

-- multicurrency
CREATE TABLE currencies(code TEXT PK, name TEXT);
CREATE TABLE exchange_rates(date TEXT, base TEXT, quote TEXT, rate REAL, source TEXT, PK(date,base,quote));

-- receipts / items
CREATE TABLE receipts(id TEXT PK, image_sha256 TEXT, image_phash TEXT, qr_fn TEXT, qr_i TEXT, qr_fp TEXT,
  merchant TEXT, inn TEXT, purchased_at TEXT, total REAL, currency TEXT, status TEXT,
  source_device TEXT, batch_id TEXT, confidence REAL, created_at TEXT);
CREATE TABLE receipt_items(id TEXT PK, receipt_id TEXT FK, name_raw TEXT, name_normalized TEXT,
  qty REAL, price REAL, sum REAL, category_id TEXT, confidence REAL, matched_transaction_id TEXT);

-- matching rules
CREATE TABLE matching_rules(id TEXT PK, pattern TEXT, match_type TEXT, category_id TEXT FK, account_id TEXT, priority INT, created_from TEXT);

-- import
CREATE TABLE import_batches(batch_id TEXT PK, device_id TEXT, received_at TEXT, status TEXT, manifest_sha TEXT);
CREATE TABLE import_files(id TEXT PK, batch_id TEXT FK, filename TEXT, sha256 TEXT, status TEXT, error TEXT);

-- budgets / config
CREATE TABLE budgets(id TEXT PK, household_id TEXT FK, category_id TEXT, limit_amount REAL, period TEXT);
CREATE TABLE cloud_config(id TEXT PK, provider TEXT, url TEXT, root TEXT, token_ref TEXT);

-- indexes
CREATE INDEX idx_txn_date ON transactions(date);
CREATE INDEX idx_txn_account ON transactions(account_id);
CREATE INDEX idx_receipt_qr ON receipts(qr_fn,qr_i,qr_fp);
CREATE INDEX idx_receipt_batch ON receipts(batch_id);
CREATE INDEX idx_rules_priority ON matching_rules(priority DESC);
```
Требования: миграции sqlx, бэкап перед миграцией, INTEGER/REAL для денег с фиксированным округлением (хранить в минорных единицах — уточнить и зафиксировать в тестах).

---

## 10. CLI контракт (паритет с GUI)

Бинарь `finance` (GUI вызывает core; CLI — тонкая обертка).
```
finance init [--base-currency RUB] [--language ru] [--theme dark]
finance config get|set <key> [value]
finance cloud add|list|test|remove <provider>
finance cloud pair --qr            # генерация QR для Android
finance import --once|--watch      # скачивание/OCR/матчинг/коммит/удаление
finance import --headless          # для планировщика
finance ocr <image>                # отладка распознавания
finance receipts list|review|commit|reject
finance rules list|add|remove
finance update check|apply|--from-file <path>|set-source <name>
finance doctor                     # БД/конфиг/облако/OCR/курсы
finance export --format csv --period <...>
finance backup create|restore <path>
```
Приоритет настроек: flags > env(FINANCE_*) > config.toml > defaults. Exit codes документировать.

---

## 11. Структура репозитория

```
finance/
  docs/AI_SPEC.md
  core/            # Rust lib: домен, БД, облако, импорт, матчинг, update, config
    src/{db,cloud,import,ocr,matching,update,config,cli_logic}/
    migrations/
  gui/             # Tauri 2 + Vue3/TS/PrimeVue
    src-tauri/     # Rust shell, вызывает core
    src/           # Vue frontend
  cli/             # Rust bin finance, вызывает core
  android/         # Kotlin/Compose capture client
  ocr/             # Python пакет (PyO3 binding + pipeline)
  xtask/           # release-скрипт (локальная сборка без CI)
  .github/workflows/
```
Правило: вся бизнес-логика в core; gui/cli — адаптеры. Дублирования нет.

---

## 12. Развертывание и обновления

### 12.1. Платформы
| Платформа | Статус | Форматы | Тест |
|-----------|--------|---------|------|
| Windows 10/11 x64 | Primary MVP | NSIS per-user | основная машина |
| Linux x64 | Secondary MVP | deb + AppImage | VM Ubuntu 22.04/24.04 |
| macOS | Backlog | — | — |
| Portable | Backlog | — | крючок resolve_data_dir |

### 12.2. Установка Windows
- NSIS per-user, без admin, ярлык+Пуск. MSI — backlog.
- WebView2 offline installer в комплекте (не зависеть от Microsoft/сети).
- Python runtime + Tesseract rus+eng в комплекте.
- Офлайн ≤2 мин, без сервера, первый запуск в wizard.

### 12.3. Linux VM
- deb объявляет зависимости (libwebkit2gtk-4.1-0); AppImage быстрый smoke.
- Smoke: deb install → запуск → CRUD → local-folder import → OCR demo → CLI doctor.

### 12.4. Обновления (санкционная устойчивость)
- UpdateProvider trait: GitHubReleases / StaticHttp(VPS) / S3 / LocalFile.
- Манифест с mirrors (раздел 7.6); подпись криптографическая, pubkey вшит, независим от хоста.
- Fallback GitHub→VPS→manual; переключение источника = настройка, не пересборка.
- Default notify-only. UI и CLI паритет.
- Те же зеркала для OCR-моделей и Android APK (sideload, без Play Store).
- Конфиг:
```toml
[update]
sources = ["github","vps","manual"]
auto = false
check_interval_hours = 24
[update.github]
repo = "<owner>/<repo>"
[update.vps]
base_url = "https://<vps>/finance/"
```

### 12.5. CI/CD
- GitHub Actions matrix windows-latest + ubuntu-latest → Releases.
- Локальный release-скрипт (cargo xtask/just) повторяет CI (санкционный fallback).
- Ключ подписи хранится локально, не только в GitHub secrets.
- Self-hosted runner на VPS — backlog.

### 12.6. Конфиг и данные
- config.toml + keychain; приоритет flags>env>config>defaults.
- Data dir: %APPDATA%/Finance (Win), XDG (Linux). resolve_data_dir крючок.
- Логи tracing→файлы; doctor; backup/restore; миграции с бэкапом.

---

## 13. UI/UX требования

- Темы свет/тьма, переключатель, сохранение выбора.
- Персистентный сайдбар: состояние открыт/закрыт сохраняется на PC; при выборе нового раздела предыдущее корректно закрывается (mobile).
- Адаптив: PC (раскрытый сайдбар), Laptop, Mobile (нижняя навигация/гамбургер).
- PrimeVue: DataTable, Dialog, ProgressBar, Skeleton, Charts, Toast.
- First-run wizard: язык/тема/валюта/счета/облако/pairing/демо-импорт.
- Оптимистичный UI при добавлении транзакций; скелетоны при загрузке.
- Мастер «Новая позиция» (FR-MAT-06) с превью фото и распознанных полей.

---

## 14. Roadmap и DoD по спринтам

| Спринт | Задачи | DoD |
|--------|--------|-----|
| 0 | workspace core/gui/cli, Tauri+Vue+TS+PrimeVue shell, SQLite миграции, config, resolve_data_dir, UpdateProvider stub, wizard skeleton | собирается Win+Linux, темы/сайдбар персистентны, CLI config работает |
| 1 | CRUD accounts/categories/transactions/tags/payees, курсы ЦБ РФ+fallback+кэш | unit-тесты денег/курсов/переводов, фильтры, экспорт CSV |
| 2 | CloudProvider(WebDAV/S3/local), конфиг UI+CLI, pairing QR, E2E | cloud test passes, pairing работает, шифротекст в облаке |
| 3 | Android MVP: CameraX захват, ручные позиции, Room очередь, WorkManager upload, pairing | офлайн-очередь→upload→manifest last→PC видит батч |
| 4 | PC импорт: download, manifest validation, dedup, state machine, delete after commit, retry | идемпотентность, двухфазное удаление, headless CLI |
| 5 | Python OCR PyO3: OpenCV preprocess, QR ФНС, Tesseract rus+eng, парсинг, confidence | RecognizedReceipt контракт, QR дает сумму/дату/ключ, worker не блокирует UI |
| 6 | Матчинг: dedup, fuzzy vs transactions/rules, statuses, мастер «Новая позиция», обучение правилам | тесты дедуп/матчинг, new_item wizard, traceability |
| 7 | Бюджеты/отчеты, outbox(categories/rules/status), Android статусы, полировка UI | прогресс-бары 80/100, графики, Android видит статусы |
| 8 | Packaging: NSIS+WebView2 offline, deb/AppImage, updater mirrors+signature, xtask release, doctor, backup, Android APK канал | офлайн install ≤2мин, санкционный тест update, Linux VM smoke, CLI parity |

---

## 15. Критерии приемки (Acceptance)

- Установка Windows офлайн ≤2 мин, без admin/сервера, первый запуск без сети.
- CLI-паритет: config/cloud/import/update/doctor/backup соответствуют GUI.
- Идемпотентный импорт: повторный батч не дублирует расходы.
- Удаление из облака только после коммита; retry при ошибке удаления.
- QR ФНС дает точные сумму/дату/ключ дедуп без OCR позиций.
- Дедуп чеков и транзакций работает (тесты).
- Мастер «Новая позиция» создает расход + опциональное правило.
- E2E: в облаке только шифротекст; токены в keychain/Keystore.
- Санкционный тест: блокируем github.com через hosts → update через VPS, подпись валидна; manual update работает.
- Linux VM smoke пройден (deb+AppImage).
- Local-first: PC без облака/интернета работает (кроме курсов/облака).
- TS strict, clippy -D warnings, ruff+mypy, unit-тесты финансовой логики.

---

## 16. Backlog (НЕ реализовывать в MVP)

- Portable-режим (крючок resolve_data_dir заложен).
- macOS, MSI, fixed-version WebView2.
- Beta-канал обновлений, тихая автоустановка.
- PaddleOCR как default.
- CI-зеркало / self-hosted runner на VPS.
- Android просмотр полных отчетов/бюджетов (расширение outbox).
- Банковские интеграции, SMS/email парсинг, официальный API ФНС.
- PostgreSQL/центральный сервер.

---

## 17. Глоссарий

- Master: PC-приложение, единственный источник истины.
- Capture: Android-клиент захвата чеков/позиций.
- Batch: папка inbox/<device_id>/<batch_id> с manifest + файлы.
- Manifest: JSON-опись батча, пишется последним (атомарность).
- Outbox: обратный канал PC→Android (справочники/правила/статусы).
- QR ФНС: фискальный QR РФ (t/s/fn/i/fp/n), парсится локально.
- Matching rule: паттерн→категория/счет/теги для авто-коммита.
- New item wizard: мастер добавления неизвестной позиции как расхода.
- UpdateProvider: абстракция источника обновлений (GitHub/VPS/S3/local).
- resolve_data_dir: функция выбора каталога данных (крючок под portable).
- E2E: сквозное шифрование payloads семейным ключом.

---

## 18. Открытые вопросы (только по согласованию)

1. Хранение денег: REAL vs INTEGER в минорных единицах. Рекомендация: INTEGER (копейки/центы), зафиксировать в тестах. Решение требуется до Спринта 1.
2. Android стек: Kotlin+Compose зафиксирован как default; замена на Flutter только по явному согласованию.
3. E2E обязательно для облачных провайдеров; local-folder dev без шифрования по флагу — подтвердить.
4. Объем outbox для Android: только статусы+справочники в MVP; отчеты/бюджеты — backlog. Подтвердить.

Конец документа.