# CHANGELOG — Finance

## [0.11.2] — 2026-12-21 — Калькулятор по значку у поля суммы

### Changed
- **Android: калькулятор открывается по значку.** Ряд операторов под полем убран: поле суммы теперь выглядит как поле с подсказкой «Сумма» и значком калькулятора справа (ручной ввод «Захвата», «Сумма покупки», «Корректировка суммы»). Нажатие на значок открывает модальный калькулятор: дисплей выражения и результата, клавиши `C`, `(`, `)`, `⌫`, цифры, `,`, `÷`, `×`, `−`, `+`, `=` и кнопка «Готово». `=` сворачивает выражение в результат, «Готово» возвращает вычисленное число в поле. Поле по-прежнему можно редактировать вручную; `AmountCalculator` и поддержка выражений сохранены.

### Notes
- JVM-тесты: **52/52** (`AmountCalculatorTest` — 6 тестов, добавлен формат возврата результата). Smoke debug на эмуляторе: поле показывает «Сумма» + значок; по значку открывается калькулятор, `2 × 150 + 80`, `=` → 380, «Готово» → поле `380`. Версия **0.11.2**, Android `versionCode=25` / `versionName=0.11.2`; коммиты `8ecc60d` (фича) и `6f6f6ad` (версия). CI `50690802687` success; release-workflow `50690825157` success, GitHub Release `v0.11.2` — latest, manifest.version `0.11.2`. Опубликованный `app-release.apk` 39 437 404 Б, SHA-256 `ec1cb256091156bd7bb2ba5373534de2aa4d8ae40c6084c6e18703a524da3a29`, versionCode 25/0.11.2, CN=Finance; скачан и проверен `aapt2`/`apksigner`, SHA совпал. Windows-ассет 399 749 910 Б. Встроенное обновление Android: 0.11.0/0.11.1 → 0.11.2.

## [0.11.1] — 2026-12-20 — Калькулятор в полях суммы

### Added
- **Android: поля суммы понимают арифметику.** В ручном вводе суммы, в листе «Сумма покупки» и в листе «Корректировка суммы» можно ввести не только число, но и выражение: `2 × 150 + 80`, `1250 − 70`, `(100 + 50) × 2`, `0,5 × 200 + 12,50`. Поддерживаются `+`, `−`, `×`, `÷`, скобки, унарный минус, десятичная запятая/точка, пробелы и суффикс `₽`; приоритет операций и округление до копеек в конце. Под полем — ряд кнопок `+ − × ÷ ( ) ⌫`, живой предпросмотр результата и понятная ошибка для неверного выражения. Обычный ввод числа работает как раньше. Логика — `AmountCalculator`, UI-ряд — `AmountOperatorBar`.

### Notes
- JVM-тесты: **51/51** (`AmountCalculatorTest` — 5 новых тестов: приоритет, скобки, дроби, отрицательный итог, деление на ноль, кнопки). Версия **0.11.1**, Android `versionCode=24` / `versionName=0.11.1`; коммиты `40a8a15` (фича) и `5fd3368` (версия). CI `50678107318` success; release-workflow `50678142495` success, GitHub Release `v0.11.1` — latest, manifest.version `0.11.1`. Опубликованный `app-release.apk` 39 421 020 Б, SHA-256 `5dd8efc3328578b33268bb0ecd8b44c68846c88153ced8f69711a4c9601561ec`, versionCode 24/0.11.1, CN=Finance; скачан и проверен `aapt2`/`apksigner`, SHA совпал. Windows-ассет 399 746 085 Б. Smoke debug на эмуляторе: в «Захвате» введено `2*150+80`, предпросмотр `= 380 ₽`.

## [0.11.0] — 2026-12-20 — визард первого запуска, очистка пустых каталогов в облаке и заметки Android

### Added
- **Android: заметки, группы/теги, отправка суммы и корректировки (утверждено 20.12).** Новая 5-я вкладка «Заметки» (Захват · Чеки · Заметки · Синк · Ещё): список с фильтрами «Все / Активные / Отправленные», FAB создания, редактор названия и пунктов, отметка «куплено» (open ⇄ bought), «Отправить покупку · N» → лист «Группа и теги» (одна группа, любые теги, свои значения) → лист «Сумма покупки» (ручной ввод, RUB). Отправленные пункты получают замок и не переключаются; карточка «Отправлено» показывает группу, теги, сумму, исходную сумму/разницу, историю корректировок и действие «Скорректировать сумму/ещё раз». Лист «Корректировка суммы» считает разницу; новая сумма уходит отдельным документом, состав/группа/теги не меняются. Повторные корректировки разрешены, 0 ₽ допустим. «Чеки» получили ленту «Из заметок» (исходные отправки и корректировки, итог), «Синк» — счётчик pending-заметок.
- **Android-данные:** Room v7 (`MIGRATION_6_7`) — `notes`, `note_items`, `note_sends`; `NoteRepository` (purchase/correction в транзакциях; sent не переключается) и `NoteRules` (суммы, теги, действующая сумма).
- **Облако (Android):** `BatchUploader` добавляет в inbox-батч `notes.jsonl` (manifest item `type="note"`); `NoteUploadFormat` пишет purchase/correction JSONL; pending-отправки раньше корректировок; после manifest — `uploadStatus=uploaded` + batchId; `UploadWorker` передаёт `noteDao`.
- **ПК (core):** миграция `0008_note_documents.sql` (`note_documents`), импорт manifest item `note`/`notes.jsonl`: purchase создаёт одну `transactions` expense (исходная сумма; category/payee null; комментарий с заметкой/группой/тегами/пунктами; `client_tx_id='note:<doc_id>'`) и запись purchase; correction проверяет parent того же устройства, считает `previous = amount + SUM(delta)`, обновляет `transactions.amount = new`, пишет correction (новая/предыдущая сумма, delta). Повторный `doc_id` → duplicates; нет parent/несовпадение валюты → line error → `manual_entry`.
- **Визард первого запуска доведён до рабочего сценария (6 шагов):** Тема → Валюта → Счета → Облако → Android → Первый импорт. Шаги «Счета», «Облако», «Android», «Первый импорт» необязательные — есть кнопка «Пропустить»; мастер завершается офлайн, ошибки не блокируют переход.
- **Шаг «Облако»:** переиспользуемая форма `CloudProviderForm.vue` (WebDAV, Яндекс Диск REST, S3, локальная папка; OAuth-поток Яндекса), сохранение через `cloudAdd`, проверка `cloudTest`, список сохранённых подключений и выбор активного; после сохранения подключение проверяется автоматически, результат показывается сообщением.
- **Шаг «Android»:** QR-код по кнопке «Показать QR-код» через `PairingQr.vue` (`cloudPair`), подсказка «Синк → Сканировать QR с ПК»; payload свёрнут и помечен как секрет, QR скрывается при уходе с шага. Без настроенного облака показывается объяснение.
- **Шаг «Первый импорт»:** запускает `importRun` из облака, показывает сводку (батчи, новые операции, дубликаты, ошибки, OCR), сообщения `ocr_error`/`outbox_error`; ошибка импорта не мешает завершить мастер.
- **«Настройки» → «Мастер настройки»:** повторное открытие визарда по `/wizard?reopen=1` (заголовок «Мастер настройки», кнопка «Закрыть»); route guard пускает wizard после завершения только с `reopen=1`.

### Changed
- **Android UI/навигация:** вкладка «Заметки» добавлена между «Чеки» и «Синк»; `FinanceApp` создаёт `NoteRepository`, передаёт noteDao в UploadWorker и noteRepository в ReceiptsScreen; бейдж очереди и SyncScreen учитывают pending-заметки; иконки Note/Check/Edit/Lock/Info добавлены в `FinanceIcons`.
- **BatchUploader:** новый опциональный параметр `noteDao` (по умолчанию null — старые тесты/вызовы не меняются); при наличии pending note_sends они идут в тот же батч.
- `CloudView.vue` использует вынесенные `CloudProviderForm.vue`, `PairingQr.vue` и общие подписи `utils/cloud.ts`; подпись провайдера `local` в интерфейсе — «Локальная папка». Диалог pairing закрывается с очисткой состояния, payload теперь в свёрнутом блоке.
- Mock-режим: `importRun()` при настроенном облаке возвращает пустой успешный результат (0 батчей) — полный сценарий визарда работает в браузерном demo-режиме.
- **Язык:** шаг «Язык» убран — интерфейс пока только русский (ru-only); i18n — отдельной задачей.

### Removed
- Заглушки визарда «Облако», «Pairing», «Демо-импорт» и шаг «Язык»; «Демо-импорт» заменён на «Первый импорт» из облака (генератор демо-данных не делался).

### Fixed
- **Удаление файлов из облака убирает пустые каталоги:** после удаления файлов батча и `manifest.json` импорт удаляет освободившиеся пустые каталоги `home-finance/inbox/<device>/<batch>` → `<device>` → `inbox`; корень `home-finance` не трогается. Новый `CloudProvider::delete_empty_dir` (local — нерекурсивный `remove_dir`; WebDAV — PROPFIND с подсчётом всех дочерних ответов; Яндекс REST — сырой `_embedded.total` перед DELETE; S3 — no-op; `EncryptedProvider` пробрасывает) не удаляет непустые каталоги. Ошибка очистки оставляет батч в `committed` для повтора; пустые каталоги старых `cloud_deleted`-батчей подчищаются при следующем импорте.

### Notes
- **Проверка заметок Android (2026-12-20):** Rust `cargo test -p finance-core` **193/193** (+2 теста импорта заметок/корректировок), clippy/fmt чисто; Android JVM **46/46** (`NoteRulesTest` 3, `NoteUploadFormatTest` 3), instrumented **46/46** (`NoteRepositoryTest` 2, `BatchUploaderTest.uploadsNotePurchaseAndCorrectionAsNotesJsonl`, MigrationTest v6→v7); `assembleDebug`/`assembleDebugAndroidTest` — успешно. Живой smoke на эмуляторе `Medium_Phone_API_37.0` (debug): вкладка «Заметки», создание заметки, пункт Milk, отметка, группа «Продукты», сумма 1250 → карточка «Отправлено» с замком, лист корректировки открывается. **Не проверялось:** сквозной облако→ПК на реальном Яндекс Диске после правки, ввод новой суммы корректировки через UI (логика покрыта тестами репозитория/PC). Версия 0.11.0.
- **Сборка и установка заметок (2026-12-20):** Android release `app-release.apk` — 39 421 020 Б, SHA-256 `A12230FADB40F2A97A5F9A86F94BDE0B2D77935EE94E6E2239AAAB6862924CF5`, production `CN=Finance`, versionCode 22/0.10.0; установлен на эмулятор `Medium_Phone_API_37.0` (физического устройства в adb не было), вкладка «Заметки» открывается. Windows `Finance_0.10.0_x64-setup.exe` — 407 433 354 Б (388,56 MiB), 22:42:11, SHA-256 `C7794C7D5041F768A0314C954084DF8D455AD14F59E0041B4CAE217F0F2C5FBC`, `/S` exit 0; установленный `finance-gui.exe` 23 629 312 Б, SHA-256 `8DF8044F64EBEB7F1C1A49B4E8F3A95632FEF9ADE8CA99B7DFB5A2A727DFC45D`; запуск успешен, при старте применена миграция 8 (`note_documents`), закрыт. Коммит `03de4b8`, CI `50667981108` success.
- **Релиз v0.11.0 (2026-12-20):** `40b6b2b` — подняты версии до **0.11.0** (Cargo.toml/Cargo.lock, tauri.conf.json, demo-mock; Android `versionCode=23` / `versionName=0.11.0`), CHANGELOG `[Unreleased]` закрыт как `[0.11.0]`. CI `50672395850` success; release-workflow `50672423811` success, GitHub Release `v0.11.0` опубликован как latest; manifest.version `0.11.0`. Ассеты: `app-release.apk` 39 421 020 Б SHA-256 `9f4e1fac77a85a6c2025c3df692daf70a6588dabacdb0294decdee37fcd484be` (CN=Finance, versionCode 23/0.11.0), `Finance_0.11.0_x64-setup.exe` 399 744 266 Б, Linux AppImage/deb + `.sha256`/`.sig`. Опубликованный APK скачан и проверен: versionCode 23/versionName 0.11.0, production-подпись, SHA-256 = manifest. Встроенное обновление Android должно предложить 0.11.0 поверх 0.10.0 (versionCode 23 > 22); на физическом телефоне переключение не выполнялось — устройства в adb нет.
- Версия 0.11.0. Проверка: `npm run build` (vue-tsc strict + vite); Playwright/Chromium по `dist` — 34/34 проверок (полный путь с локальным облаком, QR, mock-импорт, CloudView, повторное открытие, пропуск всех необязательных шагов на 375×812), ошибок страницы нет.
- **Сборка и установка (2026-12-18):** `scripts/build-windows.ps1` (полный prepare-resources + `npx tauri build --bundles nsis`) → `target/release/bundle/nsis/Finance_0.10.0_x64-setup.exe` 407 355 466 Б (388,48 MiB), SHA-256 `D984A18895920935403CA65D3B11C1DB475C544E8593B7C33ED78E30D75FE5E1`, версия 0.10.0, Authenticode `NotSigned`; 7z-ресурсы и CLI `0.10.0` в комплекте проверены. Тихая установка `/S` — exit 0. В установленном приложении проверено (CUA): «Настройки» → «Мастер настройки» открывает мастер из 6 шагов (Тема, Валюта, Счета, Облако, Android, Первый импорт); после проверки мастер и приложение закрыты, `finance.db` не изменилась. Коммит `aac98ad`, CI `50352841187` success.
- **Проверка очистки каталогов (2026-12-20):** `cargo test -p finance-core` **191/191**, `cargo clippy -p finance-core --all-targets -- -D warnings`, `cargo fmt --all -- --check` — чисто. Вживую на Яндекс Диске правка не проверялась (только мини-сервер).
- **Сборка и установка (2026-12-20):** `scripts/build-windows.ps1` → `Finance_0.10.0_x64-setup.exe` 407 379 990 Б (388,51 MiB), SHA-256 `437110509192AFF9073F027E5A66CFD957D7D8CF854495D965ED26A4B2CD3B05`, 09:56:44; установка `/S` — exit 0; установленный `finance-gui.exe` 23 484 416 Б (SHA-256 `5E9D01F2…30BA05B0`); приложение запущено и проверено (дашборд, `v0.10.0`), закрыто; `finance.db` не изменилась. Коммит `3a8fb9c`, CI `50591289644` success.

## [0.10.0] — 2026-12-16 — AI-распознавание чеков, Яндекс Диск (OAuth/REST) и Android-камера/подсказки

### Added
- **OAuth Яндекса для WebDAV:** в облачной форме появился режим «Авторизация: OAuth (Яндекс Диск)»: ClientID + Client secret → кнопка «Открыть Яндекс и получить код» открывает `https://oauth.yandex.ru/authorize?response_type=code&client_id=...&redirect_uri=https://oauth.yandex.ru/verification_code`, пользователь вводит код подтверждения из браузера (обычно 7 цифр, но Яндекс может показать и буквенно-цифровой — вводится как есть), приложение меняет его на токен через `POST https://oauth.yandex.ru/token`. Access token хранится в секретном хранилище строкой `oauth:<access_token>`, WebDAV-провайдер отправляет `Authorization: OAuth <access_token>`. Client secret и refresh-токен не сохраняются.
- **CLI:** `finance cloud yandex-token --client-id <id> --client-secret <secret> [--code <code>]` — печатает JSON с `token` (`oauth:...`), `expires_in` и `scope`; без `--code` показывает ссылку и читает код из stdin.
- **Android:** `WebDavClient` понимает `oauth:<access_token>` из pairing-payload и шлёт `Authorization: OAuth <token>`; Basic `user:password` работает как раньше.
- **Tauri:** команды `yandex_oauth_authorize_url`, `yandex_oauth_exchange`, `open_external_url` (открывает в браузере только ссылку авторизации Яндекс OAuth).
- **Яндекс Диск по REST API (доступ только к папке приложения):** новый провайдер `yandex` (`core/src/cloud/yandex.rs`) работает с `https://cloud-api.yandex.net/v1/disk` и путями `app:/...` (право `cloud_api:disk.app_folder` — только папка `/Приложения/<название приложения>`). Поддерживает `test`/`list`/`put` (upload-href → PUT)/`get` (download-href → GET с OAuth)/`delete` (`permanently=true`)/`mkdir_p`. В форме «Облако» появился провайдер «Яндекс Диск (REST, папка приложения)» с тем же OAuth-потоком (URL подставляется `https://cloud-api.yandex.net`, Root — необязательная подпапка внутри папки приложения). CLI: `finance cloud add --provider yandex --url https://cloud-api.yandex.net --token oauth:...`.
- **Android:** новый `YandexDiskClient` (REST, `app:/`, upload/download-href, MKCOL-аналог PUT), провайдер `yandex` в `CloudClientFactory`/`PairingPayload`/подписях экранов; pairing-payload по-прежнему передаёт token строкой `oauth:<access_token>`.
- **Android: камера по кнопке и авто-выключение (утверждено 14.12):** камера на «Захвате» по умолчанию выключена (заглушка «Камера выключена», CTA «Включить камеру»); пока включена — кнопка «Выключить камеру» на видоискателе; после успешного снимка камера выключается автоматически (плашка «Фото добавлено в очередь · камера выключена»); уход с вкладки/переход в «Многостр.» освобождает CameraX.
- **Android: поле «Что за покупка?» с подсказками (утверждено 14.12):** под суммой в ручном вводе — необязательное поле (до 60 символов), чипы «Недавние» при пустом поле и выпадающие подсказки при вводе (до 5, без учёта регистра, сначала совпадения с начала, потом недавние); своё значение сохраняется в историю после добавления. Текст уходит на ПК в `category_hint` и `comment` (категория на ПК автоматически не создаётся).
- **AI-распознавание чеков (OpenAI-совместимый Vision API):** `ocr/finance_ocr/ai.py` отправляет фото чека в `POST {base_url}/chat/completions` (сообщение `image_url` data-URL + системный/пользовательский промпт с JSON-схемой) и разбирает ответ в поля `RecognizedReceipt` (продавец, ИНН, дата/время, итог, тип оплаты, позиции). AI — первичный движок при `ocr.ai.enabled`; при ошибке сети/HTTP/невалидном JSON/пустом ответе чек распознаётся прежним конвейером Tesseract + QR, причина сохраняется в аддитивных полях `engine` (`ai`/`tesseract`) и `ai_error`, а также в предупреждении `ai_failed`. QR ФНС по-прежнему приоритетнее текста и AI (итог/дата из QR перекрывают ответ модели). Итог AI, не подтверждённый фискальным QR, помечается предупреждением `ai_total_unverified` и уходит в `needs_review` (`overall_confidence=0.55`), чтобы модель не проводила неподтверждённую сумму автоматически; `merchant_missing` также переводит чек в `needs_review`.
- **Настройки AI-OCR:** `ocr.ai.enabled` (по умолчанию `false`), `ocr.ai.base_url`, `ocr.ai.model`, `ocr.ai.timeout_secs` (5–600, по умолчанию 120); env `FINANCE_OCR_AI_ENABLED/BASE_URL/MODEL/TIMEOUT_SECS`. API-ключ в `config.toml` не пишется: keyring (`ocr-ai-api-key`) или env `FINANCE_OCR_AI_API_KEY`; ключ необязателен (локальные LM Studio/Ollama). `finance config set ocr.ai.api_key <key>` сохраняет его в keyring (пустое значение — удаляет), `finance config get ocr.ai.api_key` показывает только `***`/пусто.
- **CLI:** `finance ocr <image> --ai` (принудительно AI) и `--no-ai` (только Tesseract/QR) для отладки; `finance import`/`receipts ocr` используют настройки `ocr.ai.*` автоматически.
- **GUI:** в «Настройках» карточка «Распознавание чеков (AI)»: включение, Base URL, модель (vision), таймаут, API-ключ (сохранить/удалить); ключ хранится в keyring. Tauri-команды `ocr_ai_settings`, `ocr_ai_save`, `ocr_ai_clear_key`. В «Импорте» подсказка обновлена: AI или portable Python + Tesseract (фолбэк).
- **Диагностика:** `doctor` получил проверку `ocr_ai` (включён/настроен, base_url, модель, наличие ключа без раскрытия значения).
- **Проверка AI-подключения:** в «Настройках» кнопка «Проверить подключение» — сохраняет настройки и делает реальный мини-запрос с крошечной PNG-картинкой к Vision-модели (тост «AI-модель доступна» или ошибка провайдера). Tauri `ocr_ai_test`, Python `test_ai_connection`.
- **Пере-распознавание чеков:** в списке «Чеки» у чека появилась кнопка «Распознать», в диалоге — «Распознать заново» (статусы `downloaded`/`ocr_failed`/`needs_review`/`recognized`); финальные статусы (`committed`/`auto_committed`/`rejected`/`duplicate`/`manual_entry`) не перераспознаются. Tauri `receipt_reocr`; CLI `finance receipts ocr --review` (все `needs_review`) и `--id <id>` (один чек). В диалоге показываются «Движок OCR» (`AI-модель`/`Tesseract`) и причина AI-фолбэка. «Распознать чеки» в «Импорте» по-прежнему берёт только `downloaded`/`ocr_failed` — уже распознанные чеки перераспознаются из раздела «Чеки».

### Changed
- `core/src/cloud/oauth.rs` — поток «код подтверждения» и обмен кода на токен; `CloudError::OAuth`; `validate_token` для webdav принимает `oauth:<access_token>`; `WebDavProvider` выбирает схему авторизации по префиксу токена (`user:password` — Basic, `oauth:` — OAuth).
- Совместимость: формат `oauth:` аддитивный — старые конфиги, pairing-payload и Android-сборки без OAuth продолжают работать (обновлённый Android понимает оба формата).
- Android: Room БД **v6** (миграция 5→6 — таблица `purchase_hints`); `ExpenseQueueRepository.addManualExpense(amount, purchaseHint)` пишет `category_hint` + `comment`; `CaptureScreen`/`EmbeddedCamera` получили `CameraState.Off`, кнопку «Выключить камеру», авто-стоп после снимка и прокрутку блока подсказок над клавиатурой (`BringIntoViewRequester`).
- `ocr/finance_ocr/pipeline.py`: `recognize_receipt` принимает `ai_enabled/ai_base_url/ai_model/ai_api_key/ai_timeout_secs`; финализация ответа вынесена в `finance_ocr/receipt.py` (общая для AI и Tesseract: QR приоритетнее, `total_from_items`, предупреждения, confidence, `engine`/`ai_error`); `dhash` и маскирование QR вынесены в `preprocess.py`/`qr.py`.
- Rust: `OcrConfig` получил `ai: Option<OcrAiConfig>` (из `Config.ocr.ai` + ключ из env/keyring); в `RecognizedReceipt` добавлены `engine` и `ai_error` (аддитивно, старые `ocr_json` совместимы), контракт проверяет `engine` и длину `ai_error`.

### Fixed
- **Яндекс Диск (REST): повторы при сетевых сбоях:** `YandexDiskProvider` повторяет запрос при транспортных ошибках и ответах 5xx/429 — до 5 попыток с нарастающей паузой (0,5/1/2/4 с); повторяются GET (список, upload/download-href, скачивание файла), PUT (файл/папка) и DELETE. Это лечит разовые `error sending request` к `cloud-api.yandex.net`/`downloader.disk.yandex.ru`, из-за которых импорт уходил в `retry_queue` (живой случай 14.12 при скачивании `manifest.json`). Тест: локальный мини-сервер отдаёт 503 дважды → 3 запроса и успех.
- **AI-распознавание: повторы при временных сбоях:** `request_chat_completion` делает до 3 попыток с паузой 0,5/1 с при транспортных ошибках (кроме таймаута) и HTTP 429/500/502/503/504; таймаут не повторяется, чтобы не задерживать фолбэк на Tesseract. Тест: мини-сервер отвечает 503 дважды, затем 200 → 3 запроса и успех.

### Notes
- Релиз `v0.10.0` опубликован workflow `release.yml` (run `49869258657`, 13 assets; `releases/latest/download/manifest.json` → `0.10.0`); установщик и APK проверены по sha256/подписи, см. `docs/PROGRESS.md`.
- Токен живёт ограниченное время (`expires_in`); refresh-поток не реализован — при истечении токена повторите получение кода (ClientID/Client secret вводятся заново).
- WebDAV API Яндекс Диска **не принимает** OAuth-токены с правом `cloud_api:disk.app_folder` — отвечает `401` даже на путь папки приложения (проверено вживую). Поэтому для доступа только к папке приложения используется REST-провайдер `yandex`; для WebDAV-провайдера нужны права `cloud_api:disk.read` + `cloud_api:disk.write` (или `yadisk:disk`). Redirect URI — `https://oauth.yandex.ru/verification_code`; WebDAV у Яндекса доступен на тарифах Яндекс 360.
- **Проверено вживую:** токен с `cloud_api:disk.app_folder` получен владельцем через форму приложения; REST `app:/` отдал `disk:/Приложения/Домашняя бухгалтерия`; прогон `test`/`mkdir`/`put`/`list`/`get`/`delete` (включая создание родителя при `put`) на реальном Яндекс Диске прошёл успешно. Обмен кода на локальном мини-сервере — unit-тестами.
- **AI-OCR проверен на локальном mock-сервере и вживую:** Python-тесты (**23/23**) покрывают успешный vision-запрос (путь `/v1/chat/completions`, Bearer-ключ, data-URL изображения), markdown-обёрнутый JSON, HTTP-ошибку 401 с редактированием ключа в тексте ошибки, невалидный JSON, нормализацию дат/ИНН/оплат/позиций, приоритет и расхождение QR-итога, `ai_total_unverified` без QR, ненастроенный AI, диспетчер фолбэка, реальный Tesseract-фолбэк, `test_ai_connection` и повторы после 503; Rust **187/187**; e2e через CLI `finance ocr` с локальным OpenAI-совместимым сервером: `engine=ai`, при недоступном endpoint — `engine=tesseract`, `ai_error` заполнен, `warnings=["ai_failed"]`. **Вживую (16.12):** владелец настроил `deepseek-flash` (`https://api.deepseek.com`), `finance ocr --ai` вернул `engine=ai` (продавец «Мясной мир», итог 917,36, дата 2026-12-14 18:17); существующий чек `eab2928c-…` перераспознан через `receipts ocr --id`, в БД `engine=ai`; статус остался `needs_review` (`qr_not_found` → `ai_total_unverified`), как и задумано защитой от автопроводки.
- Android-камера и подсказки проверены на эмуляторе `Medium_Phone_API_37.0`: камера выключена при открытии, включается кнопкой, выключается вручную и автоматически после снимка; ручной ввод с «Food» → чип «Недавние», подсказка при вводе «Fo» видна над клавиатурой, после добавления — плашка «Добавлено: 250 ₽ · Food». Поле необязательное; «Прочее» — обычная подсказка из истории; категории с ПК в этом инкременте не подмешиваются.
- **Проверено вживую (18.12.2026, владелец):** обновление Android из приложения (скачанный APK → системный install-prompt) выполнено — обновлялся два раза.

## [0.9.1] — 2026-12-13 — Android: прогресс, сводка, живой видоискатель и суммы

### Added
- **Суммы и категории в списке и детали чека:** outbox-статус батча дополнен `total`, `currency`, `categories` (сумма расходов батча в базовой валюте по `fx_rate`); Android парсит и кэширует их (БД v5, миграция 4→5), строка списка показывает сумму, деталь — сумму и разбивку по категориям. Старые статусы без полей отображаются без суммы.
- **Живой видоискатель CameraX на «Захвате»:** hero-карточка показывает preview, CTA снимает фото прямо из неё (сжатие + очередь), тап по карточке открывает полноэкранную камеру как fallback. Разрешение запрашивается по действию пользователя, без автозапроса; при уходе с вкладки сессия освобождается.
- **Сводка расходов в «Чеках»:** ПК публикует аддитивный `home-finance/outbox/summary.json` (базовая валюта, месяцы, суммы и категории по `type='expense'`); Android кэширует его в Room (БД v4, миграция 3→4) и показывает «Расходы за месяц», донат по категориям и проценты; если файла нет — прежняя сводка по статусам.
- `BatchUploader.uploadPending` сообщает прогресс `(done, total)` по файлам батча, включая `manifest.json`; `UploadWorker` публикует его в `WorkInfo.progress` (`progress_done`/`progress_total`).
- Экран «Синк» показывает детерминированный прогресс-бар и подпись «Отправлено X из Y файлов», пока идёт отправка; если прогресс ещё не пришёл — индетерминированный индикатор, как раньше.
- Instrumented-тест `uploadReportsFileProgress`: последовательность 0 → 1 → 2 → 3 и единый `total` для фото + `expenses.jsonl` + `manifest.json`.

### Changed
- `core/src/outbox.rs`: `summary_json`/`publish_summary` и публикация `summary.json` в `publish_all`; `StatusRepository.refresh()` дополнительно забирает сводку, её ошибка не влияет на статусы.
- Android unit-тесты: `ExpenseSummaryParserTest` (2 теста); migration-тест проверяет `expense_summary` (2→4).
- Деталь чека: `committed`/`cloud_deleted` доводят цепочку до «Проведён в учёте» (раньше из-за группировки статус оставался на шаге «Отправлен»).
- Версия **0.9.1**: workspace `Cargo.toml`, `tauri.conf.json`, demo-версия mock; Android `versionCode = 21` / `versionName = "0.9.1"`.

### Notes
- Релиз `v0.9.1` опубликован workflow `release.yml` (run `49150319109`, 13 assets + `manifest.json`); см. `docs/PROGRESS.md`.
- Сводка и суммы опциональны: старые ПК не публикуют `summary.json`/поля `total` — Android показывает fallback.
- Room: БД **v5** (миграции 3→4 для сводки и 4→5 для суммы батча).

## [0.9.0] — 2026-12-13 — Android: редизайн (4 вкладки + FAB)

### Added
- Макеты редизайна Android: `design/android-redesign/` — доска `preview.html` (токены, 4 вкладки, состояния, деталь, тёмная тема, варианты A/B), `tokens.json`, скриншоты доски и реального приложения.
- Compose-тема `ui/theme/FinanceTheme.kt`: токены макета (светлая/тёмная), статусная палитра (успех/ожидание/ошибка/инфо), типографика и радиусы; `ThemePreferences` — выбор темы (системная/светлая/тёмная), сохраняется между запусками.
- Каркас `ui/FinanceApp.kt`: нижняя навигация «Захват / Чеки / Синк / Ещё», FAB на «Чеках», чип очереди, оверлеи камеры, QR-пары и детали чека; после pairing репозитории пересоздаются под новые `CloudSettings` (провайдер/URL/ключ).
- Экраны `ui/screens/*`: «Захват» (видоискатель-карточка, CTA, «Один/Многостр.», ручной ввод), «Чеки» (сводка по статусам, фильтры, поиск, список), «Синк» (очередь, пара с ПК, обновление), «Ещё» (тема, данные, диагностика, о приложении), деталь чека.
- `ui/icons/FinanceIcons.kt` — бренд-иконки (line 1.5) из SVG-набора через `PathParser`, без зависимости material-icons-extended.
- `ui/status/StatusUi.kt` — подписи/группы статусов, бейджи и форматирование дат батча.

### Changed
- `MainActivity` — только `CaptureDatabase` + `FinanceRoot`; прежние экраны-«пилюли» удалены.
- `DocumentScanner`: `DocumentScanButton` заменён на `rememberDocumentScanLauncher` (режим «Многостр.» на экране «Захват»).
- `UpdateCheckButton` получил `modifier`/`label`/`compact` — компактная outline-кнопка «Проверить» в карточках.
- Версия **0.9.0**: workspace `Cargo.toml`, `tauri.conf.json`, demo-версия mock; Android `versionCode = 20` / `versionName = "0.9.0"`.

### Removed
- `ui/HistoryScreen.kt` — заменён экраном «Чеки» и `StatusUi.kt`.

### Notes
- Релиз `v0.9.0` опубликован workflow `release.yml` (run `49122242086`, 13 assets + `manifest.json`); см. `docs/PROGRESS.md`.
- «Чеки» показывают количество, а не сумму: в `BatchCard` нет сумм/категорий.
- Прогресс отправки индетерминированный: `UploadWorker` не публикует счётчик файлов.

## [0.8.11] — 2026-12-13 — Android release-APK подписан production-ключом

### Changed
- CI-секреты Android-подписи заданы: `ANDROID_KEYSTORE_BASE64` (keystore `~/.finance/keys/android-release.jks`, alias `finance`, сертификат SHA-256 `96:D7:B3:…:76:F3`, срок до 2054), `ANDROID_STORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`. Job `android` в `release.yml` декодирует keystore и собирает **подписанный release-APK** вместо debug; fallback на debug остаётся только для локальных сборок без env.
- Версия 0.8.11: `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 19` / `versionName = 0.8.11`, demo-версия mock.

## [0.8.10] — 2026-12-13 — прогресс виден, установщик не «вешает» UI

### Fixed
- `update_apply` мог навсегда остаться в состоянии «Скачать и установить» (крутящийся спиннер): если скачанный файл не запускается (`ERROR_EXE_MACHINE_MISMATCH`/битый PE), `CreateProcess` в GUI-процессе показывал модальный системный диалог «жёсткой ошибки» и блокировал поток команды до его закрытия. Теперь `launch_installer` на Windows выставляет `SEM_FAILCRITICALERRORS`: вместо блокирующего окна приходит обычная ошибка, UI показывает тост и снимает спиннер.

### Changed
- Индикатор скачивания перенесён сразу под кнопки «Проверить»/«Скачать и установить» — прогресс виден без прокрутки (в 0.8.9 блок был внизу карточки, за пределами первого экрана).
- Скачивание манифеста и артефакта идёт с `Connection: close`: после обрыва повтор не берёт из пула полумёртвое соединение (это же убрало флейки сетевых тестов).
- Тестовый HTTP-сервер закрывает сокет после `flush` (иначе Windows присылал RST вместо ответа), умеет отдавать fallback-ответ, а сетевые тесты сериализованы мьютексом — прогон стабилен 8/8 в параллельном режиме.
- Версия 0.8.10: `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 18` / `versionName = 0.8.10`, demo-версия mock.

## [0.8.9] — 2026-12-13 — прогресс скачивания обновления в GUI

### Added
- `UpdateClient::download_with_progress(manifest, platform, progress)` — колбэк `(принято_байт, ожидаемый_размер)`; размер берётся из `Content-Length` (`None`, если сервер его не сообщил), при докачке `206` учитывается уже принятая часть. `download()` остался прежним API и делегирует вызов с пустым колбэком.
- Tauri-команда `update_apply` публикует событие `update-progress` (`{ downloaded, total }`), фронтенд слушает его через `onUpdateProgress()`.
- «Настройки» → «Обновления»: при скачивании показывается `ProgressBar` и подпись «12,4 МБ из 388 МБ · 3 %»; если размер неизвестен — индикатор без процента.

### Changed
- Версия 0.8.9: `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 17` / `versionName = 0.8.9`, demo-версия mock.

## [0.8.8] — 2026-12-13 — повтор запроса манифеста обновления

### Fixed
- Манифест обновления (`releases/latest/download/manifest.json`) больше не теряется из‑за одного сетевого сбоя: до **3 попыток** с паузами 0.5 → 1 с. Повторяются сетевые/TLS-обрывы и ответы `5xx`; `4xx` (404 «релиза нет», 403 «нет доступа») не повторяются, чтобы не тратить попытки.
- Ветка провайдеров `fetch_json` переведена на `UpdateError::Http(u16)` для HTTP-ошибок — раньше они шли как сетевые и неотличимо смешивались с обрывами.

### Added
- Тесты на мини-HTTP-сервере: обрыв тела манифеста → 2 попытки и успешный разбор; `404` → ровно один запрос; `503` → повтор и успех.

### Changed
- Версия 0.8.8: `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 16` / `versionName = 0.8.8`, demo-версия mock.

## [0.8.7] — 2026-12-12 — докачка обновления после обрыва связи

### Fixed
- Скачивание артефакта обновления (388 MiB установщик) больше не падает от обрыва соединения: на один URL до **5 попыток**, каждая следующая продолжает с уже принятых байт через `Range: bytes=N-` (ответ `206`). Если сервер не поддерживает диапазоны и отвечает `200` — буфер перезаписывается с нуля; `416 Range Not Satisfiable` считается признаком полного файла (полноту всё равно проверяет sha256). Пауза между попытками растёт: 0.5 → 1 → 1.5 → 2 с. Ранее один запрос без повторов: на медленном/нестабильном канале скачивание обрывалось и обновление не устанавливалось.
- HTTP-ошибки (`404`/`403`/`5xx`) не повторяются: новая ошибка `UpdateError::Http(u16)` отделяет их от сетевых (`Network`), которые и докачиваются.

### Added
- Тесты на мини-HTTP-сервере (`TestServer` на `std::net`, без tokio-фич): обрыв на 16 KiB → докачка собирает полный файл; `404` не повторяется (ровно один запрос); сервер без поддержки `Range` возвращает всё тело и буфер перезаписывается.

### Changed
- Версия 0.8.7: `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 15` / `versionName = 0.8.7`, demo-версия mock.

## [0.8.6] — 2026-12-12 — текущая версия видна всегда

### Added
- Tauri-команда `app_version` (`update::current_version()`, без сети) и `appVersion()` во фронтенд-сервисе: версия доступна сразу при открытии раздела, а не только после «Проверить».
- «Настройки» → «Обновления»: в шапке карточки сразу `v<версия>` (вместо «версия не проверена»), добавлены строки «Текущая версия» и «Проверка обновлений: не выполнялась/выполнена».
- Сайдбар: внизу меню подпись `Finance v<версия>` (отделена линией, цвет — `--p-text-muted-color`).

### Changed
- Версия 0.8.6: `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 14` / `versionName = 0.8.6`, demo-версия mock.

## [0.8.5] — 2026-12-12 — переводы строк миграций: одна БД для всех сборок

### Fixed
- **Сборка не открывала существующую БД** («migration 1 was previously applied but has been modified»), если `finance.db` создана сборкой из чекаута с другими переводами строк: sqlx хеширует sha384 от байтов файла миграции, и Windows-CI (`core.autocrlf=true`) вшивал CRLF, а локальные сборки — LF. Теперь `.gitattributes` фиксирует `core/migrations/*.sql text eol=lf`, а в `core/src/db.rs` добавлен тест `embedded_migrations_are_lf_only`, который валит сборку, если миграция вшита с `\r`.
- При `VersionMismatch` ошибка открытия БД теперь содержит подсказку (`DbError::MigrateChanged`): БД цела, расходится только текст миграции, причина — CRLF/LF, лечение — сборка из того же чекаута или бэкап из `backups/`.

### Changed
- Версия 0.8.5: `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 13` / `versionName = 0.8.5`, demo-версия mock. Релиз `v0.8.4` удалён (Windows-артефакт той сборки вшивал CRLF-миграции), вместо него публикуется `v0.8.5`.

## [0.8.4] — 2026-12-12 — канал обновлений: GitHub Releases

### Added
- `cargo xtask release` по умолчанию целится в GitHub Releases: артефакты пинятся к тегу (`https://github.com/<repo>/releases/download/v<version>/<file>`), а клиент берёт манифест из `https://github.com/<repo>/releases/latest/download/manifest.json`. Зеркала манифеста — пин-тег и `latest` (взаимный fallback), URL-ы артефактов подставляются из зеркал автоматически.
- Аргументы `xtask release`: `--repo <owner/name>`, `--tag <vX.Y.Z>`, `--version <X.Y.Z>` (локальный прогон на уже собранных артефактах прошлой версии). `--base-url`/`FINANCE_RELEASE_BASE_URL` остались для VPS/S3. Если репозиторий не задан и `--base-url` пуст — ошибка вместо заглушки `example.invalid`.
- Workflow `release.yml`, job `publish` (`permissions: contents: write`): создаёт или обновляет GitHub Release `v<version>`, загружает exe/AppImage/deb/APK + `manifest.json` и `.sig`/`.sha256`, notes берёт из секции CHANGELOG, затем проверяет, что `releases/latest/download/manifest.json` отдаёт опубликованную версию.
- Вход `publish` (boolean, по умолчанию `true`) — сборка без публикации, если нужно только проверить артефакты.

### Changed
- Источник обновлений по умолчанию: `update.github.repo = alexrzl/home-accounting` (`DEFAULT_GITHUB_REPO` в `core/src/config.rs`); `Config::load` подставляет его, если в `config.toml` поле пустое (миграция конфигов прежних версий).
- Android: `UPDATE_MANIFEST_URL` по умолчанию — GitHub latest manifest проекта (переопределяется `FINANCE_UPDATE_URL`); `versionCode = 12`, `versionName = 0.8.4`.
- Версия 0.8.4: `Cargo.toml` (workspace), `tauri.conf.json`, Android, demo-версия mock.

### Fixed
- «Проверить обновления» (CLI `update check`, GUI «Настройки») работает без ручной настройки источника: пустой `update.github.repo` больше не ломает источник `github` молча.

## [0.8.3] — 2026-12-12 — иконки интерфейса (line 1.5)

### Added
- `branding/ui-icons/` — набор иконок интерфейса: `sprite-line.svg` (20 иконок, `fi-*`), `sprite-duotone.svg` (те же 20, `fd-*`), `preview.html`, `README.md`. Сетка 24×24, обводка 1.5, `currentColor`, торцы/углы round.
- `gui/src/components/AppIcon.vue` — `<AppIcon name="receipt" :size="20" />` (ссылка на `#fi-…`), `AppSprite.vue` — спрайт инлайном в `App.vue` (Tauri/CSP-safe, без внешних запросов).

### Changed
- Меню и шапка переведены с юникод-глифов на иконки: `navigation.ts` — поле `symbol` → `icon`; `AppSidebar` (20 px), `AppBottomNav` (18 px), `AppHeader` — гамбургер `fi-menu`, сворачивание сайдбара `fi-sidebar`, тема `fi-sun`/`fi-moon`.
- Активный пункт — line-иконка на подложке `--p-primary-color` (по согласованию: 1.5, без duotone). Размеры: 20 px — сайдбар/шапка, 18 px — bottom-nav и мелкие действия.
- Версия 0.8.3: `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 11` / `versionName = 0.8.3`, demo-версия mock.
- `branding/ui-icons/README.md` — статус «утверждено и подставлено», зафиксированы решения по стилю и размерам.

## [0.8.2] — 2026-12-12 — иконки: утверждён вариант B (скан чека)

### Added
- `branding/icons/` — набор иконок (мастера SVG, PNG 16…1024, ICO, `preview.html`, `README.md`): вариант A (чек с ₽) и утверждённый B (чек в рамке видоискателя + линия скана).
- Desktop: `gui/src-tauri/icons/` пересобраны через `npx tauri icon` из `png/B/tile/1024.png` — иконка окна, EXE, NSIS-установщика, deb/AppImage (32/128/128@2x/icon.png/icns/ico).
- Web: favicon `gui/index.html` — B-tile в data-URI вместо изумрудной литеры «F».
- Android: launcher-иконки `mipmap-*` (tile → `ic_launcher`, circle → `ic_launcher_round`) и adaptive icon (`mipmap-anydpi-v26` + `drawable/ic_launcher_background.xml` — индиго-градиент, foreground — белый B-mono с безопасной зоной); в `AndroidManifest.xml` добавлены `android:icon`/`android:roundIcon` (раньше иконки не было вовсе).

### Changed
- Версия 0.8.2: `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 10` / `versionName = 0.8.2`, demo-версия mock.
- `branding/icons/README.md` — статус «утверждён B», отмечено, куда иконки подставлены.

## [0.8.1] — 2026-12-12 — визард: валюта и счета, полная тёмная тема

### Added
- Первый запуск: шаг «Валюта» сохраняет базовую валюту (`config.base_currency`), шаг «Счета» создаёт счёт через Tauri `account_add` и показывает список созданных счетов с балансами. Оба шага используют общий список валют `gui/src/utils/currencies.ts`.
- «Настройки» → карточка «Основные»: выбор и сохранение базовой валюты (раньше её можно было задать только через конфиг/CLI/`FINANCE_BASE_CURRENCY`).

### Changed
- Неиспользуемые шаги визарда (язык, облако, pairing, демо-импорт) больше не показывают скелетоны-заглушки: честное сообщение «появится в следующих версиях» с переходом дальше.
- Версия 0.8.1: `Cargo.toml` (workspace), `tauri.conf.json`, Android `versionCode = 9` / `versionName = 0.8.1`, demo-версия mock-бэкенда.

### Fixed
- Остатки палитры `--p-surface-50/100/200/300` в scoped-стилях разделов (настройки, импорт, чеки, отчёты, бюджеты, облако) заменены на семантические `--p-content-*`: карточки и таблицы больше не остаются светлыми в тёмной теме.
- `CHANGELOG`: зафиксировано, что предыдущий NSIS-инсталлятор собирался до фикса темы — переустановка из него возвращала светлый интерфейс.

## [Unreleased] — GUI-OCR и slim-инсталлятор (2026-12-10)

### Added
- GUI-OCR: Tauri `ocr_available`/`ocr_run`, `import_run` автоматически распознаёт скачанные чеки до матчинга; кнопка «Распознать чеки» в ImportView, счётчики и outcomes; ошибка OCR не срывает импорт (показывается `ocr_error`); standalone OCR публикует outbox.
- `ocr::available()` — признак сборки с PyO3.
- CI release-workflow `.github/workflows/release.yml`: Windows NSIS (portable Python/Tesseract), Linux deb/AppImage, Android APK, подписанный Ed25519 `manifest.json`; **без публикации** — artifacts запуска. `xtask release` принимает `FINANCE_UPDATE_KEY` как base64-содержимое (не только путь). Документация — [`docs/RELEASE_CI.md`](docs/RELEASE_CI.md). Проверено: unsigned run `48828665202`, signed run `48835104081` (4/4 job success, `release-signed` 525.6 MB).

### Changed
- Установщик: Python site-packages собирается по allowlist (`cv2/numpy/numpy.libs/PIL/pytesseract/pyzbar/qrcode` + `packaging/typing_extensions`), без PyQt6/openai/litellm/mypy/pytest/pip/setuptools.
- Raw resources 679 → 415 MB, NSIS **451.6 → 387.8 MiB**; OCR из установленного бандла проверен.
- Версия пока 0.8.0 (релиз не публикуется).

### Fixed
- `backup::restore` повторяет `remove/rename` при transient Windows sharing violation (флейк CI `backup_and_restore_roundtrip`, код 32).
- `test-install.ps1`: NSIS запоминал `/D=%TEMP%\finance-install-test` в `HKCU\Software\homefinance\Finance`, из-за чего обычная установка шла во временную папку. Теперь тест чистит ключ реестра (и uninstall-запись), отказывается работать при реальной установке; default-путь — `%LOCALAPPDATA%\Finance`.
- Тёмная тема: кастомный CSS использовал палитру `--p-surface-0/100/200`, которая в dark-режиме остаётся светлой; переведён на семантические `--p-content-background`, `--p-content-border-color`, `--p-content-hover-background`. Body/header/sidebar/карточки теперь действительно тёмные.
- Кнопка-гамбургер в header скрыта на desktop (`≥768px`) — медиа-правило перебивалось `.p-button` из PrimeVue; добавлена специфичность `.app-header .header-menu-button`. На мобильном остаётся только гамбургер (drawer), на desktop — только сворачивание sidebar.

## [0.8.0] - 2026-12-09 — Спринт 8

Коммит: `f3649f1` (код + docs).

### Added
- **Updater (FR-UPD-01..07):** `core/src/update.rs` — провайдеры GitHub Releases / StaticHttp (VPS) / S3 / LocalFile, fallback по `update.sources`, проверка semver, sha256 и Ed25519-подписи артефакта (подпись привязана к версии: `version\n + bytes`) до запуска, mirrors (sibling-артефакты), notify-only `launch_installer`; CLI `finance update check|apply|set-source` (`--from-file`, `--verify`); GUI-карточка «Обновления».
- **Ключ подписи:** `xtask keygen` (Ed25519, приватный ключ `~/.finance/keys/update-signing.key` вне git), `xtask sign <file>`; pubkey вшит в `update::UPDATE_PUBKEY_HEX`.
- **Doctor (FR-DEP-08):** `core/src/doctor.rs` — БД/integrity, config, cloud, OCR/tesseract/пакет, курсы, update, backups; CLI `finance doctor`, GUI.
- **Backup/restore (FR-DEP-09):** `core/src/backup.rs` — VACUUM INTO, safety-бэкап, проверка SQLite-заголовка, temp+rename; CLI `backup create|restore`; GUI отложенное восстановление через `restore-pending.db` до открытия БД.
- **Windows packaging:** Tauri NSIS per-user, WebView2 offlineInstaller, ресурсы `python/`, `tesseract/`, `ocr/`, `bin/finance.exe` + runtime DLL в корне; `scripts/{prepare-resources,build-windows,test-install}.ps1`; portable Python 3.13 + OCR-пакеты, Tesseract rus/eng/osd; `ocr::configure_bundled_runtime` (PATH/PYTHONHOME/PYTHONPATH/FINANCE_OCR_DIR/TESSERACT_CMD), поиск ресурсов из GUI и CLI (`bin/`).
- **xtask release:** сбор артефактов (NSIS/AppImage/deb/APK), `.sha256`/`.sig`, `manifest.json` §7.6 с platforms/mirrors; версия 0.8.0 (workspace/Tauri/Android versionCode 8).
- **Android FR-AND-07:** in-app проверка APK-манифеста (`BuildConfig.UPDATE_MANIFEST_URL`/`UPDATE_PUBKEY_HEX`), semver, download+sha256+Ed25519 (BouncyCastle), FileProvider/`ACTION_VIEW` + `REQUEST_INSTALL_PACKAGES`, UI-диалог с notes/прогрессом; 17 JVM-тестов + instrumented FileProvider.

### Fixed (ревью Спринта 8)
- B1: миграция 0007 возвращена к состоянию С7 (с `outbox_hash`), 0008 удалена — БД, созданные под С7, открываются (нет VersionMismatch).
- M1: safety-бэкап перед restore сохраняет `-wal/-shm`; restore читает только 16-байтовый заголовок.
- M2: updater скачивает артефакт потоково с досрочным лимитом 2 ГБ (не буферизует весь ответ).
- m1: имя скачанного артефакта санитизируется, temp-каталог уникальный (uuid).
- m2: `xtask sign` требует `--version` (подпись версионная).
- m3/m4: `xtask release` фильтрует артефакты по версии, не публикует debug-APK и deb в `platforms`; Android release APK подписывается отдельным release-ключом (env, ключ вне git).
- m6: doctor показывает число бэкапов, «нет бэкапов» — warn, не fail.
- m7: `update set-source manual` отклоняется; `apply --from-file` печатает предупреждение о непроверенном файле.
- m8: включён CSP Tauri (F11): `default-src 'self'; script-src 'self'; ...`.
- m9: политика только стабильных `x.y.z` в Rust/Android/xtask release.
- n5: Android проверяет `canRequestPackageInstalls()` и ведёт в настройки; n1: текст GUI про закрытие приложения исправлен.

### Verified
- Rust: `cargo fmt`; `cargo clippy --workspace --all-targets -D warnings` — 0; `cargo test --workspace` — **150/150**.
- GUI: `npm run build` (vue-tsc strict + vite); `cargo check -p finance-gui`.
- Android: `assembleDebug`/`assembleDebugAndroidTest`; JVM **23/23**; instrumented **42/42** (28 старых + 14 новых).
- Updater e2e (local HTTP): github (пустой repo) → fallback vps; `update check` available 0.8.0→0.8.1; `--verify` скачал и проверил sha256+Ed25519 вшитым pubkey; ручной manifest; подделанная подпись отклонена.
- Windows installer: `Finance_0.8.0_x64-setup.exe` 473.6 MB, тихая установка `/S /D=...` → все файлы, `bin\finance.exe --version`, GUI стартует 10 с с CSP, bundled OCR на синтетическом чеке (QR ФНС, total 250.00, 2 позиции) при пустом PATH/PYTHONHOME; `xtask release` → подписанный version-bound manifest (windows+linux+android), реальный installer проверен `update check --verify`.
- Linux (Kubuntu 26.04 VM): deb `Finance_0.8.0_amd64.deb` 8.0 MB (`dpkg-deb -c/-I`, control `finance 0.8.0`), AppImage 87.3 MB (Xvfb 25 с, exit 124, БД создана, паник нет); `cargo test --workspace` 150/150 в VM.
- Android: `assembleRelease` — `app-release.apk` 37.3 MB, подписан отдельным release-ключом (apksigner V2, ключ вне git); `assembleDebug`/androidTest — OK.

### Unverified
- Чистая машина без сети/WebView2 (offline installer вшит, но проверен на машине с WebView2).
- AppImage/deb установка на реальном десктопе (VM smoke — отдельно); Android install-prompt на устройстве; Excel/LibreOffice.
- Android проверка подписи реальным ключом (тесты — отказ чужой подписи); реальный fetch манифеста.
- Сборка `npx tauri build` требует сети для первого скачивания WebView2/NSIS (готовый installer — офлайн).

## [0.7.0] - 2026-12-09 — Спринт 7

Коммит: `94499dc` (код + docs).

### Added
- **Бюджеты (FR-BUD-01/02):** `core/src/budgets.rs` — месячные лимиты по категориям (с подкатегориями) и общий лимит, прогресс 80%/100%, мультивалютный факт по курсу на дату; миграция `0007_budgets_outbox.sql` (period `YYYY-MM`, частичные UNIQUE-индексы); CLI `finance budgets list|overview|add|update|delete`; GUI-экран «Бюджеты» с ProgressBar/Tag.
- **Отчёты (FR-RPT-01..03):** `core/src/reports.rs` — доход/расход/сальдо, суммы по категориям и счетам, динамика баланса по дням, фильтры период/счёт/категория(поддерево)/тег, конвертация по курсу на дату; CLI `finance reports`; GUI-экран «Отчёты» (chart.js: pie расходов, line баланса).
- **Excel-экспорт (FR-EXP-01):** `export::transactions_xlsx` на `rust_xlsxwriter` (11 колонок, шапка, ширины, денежный формат, freeze/autofilter); CLI `finance export --format xlsx --out`; GUI-кнопка «Экспорт Excel» (base64 → blob). CSV сохранён.
- **Outbox PC→Android (FR-CLD-09):** `core/src/outbox.rs` — `outbox/categories.json`, `rules.json`, `status/<batch_id>.json` (контракт §7.4/7.5 + аддитивные поля); идемпотентность через `import_batches.outbox_status`/`outbox_state`; публикация после `finance import`, `receipts match/commit/reject/link`, GUI-команд импорта/решения; CLI `finance outbox publish|directories|status`.
- **Android (FR-AND-04):** `CloudClient.get` (local/WebDAV), HFE1-decrypt, `StatusRepository` + `BatchStatusParser`, Room v3 (`batch_statuses`), экран «Мои чеки» со статусами на русском и обновлением; 13 новых instrumented + 6 JVM-тестов.
- **GUI-импорт:** экран «Импорт» — батчи, запуск импорта без OCR, дочистка `committed`, публикация outbox; Tauri-команды `budgets_*`, `reports_summary`, `export_xlsx`, `matching_config`, `import_batches/run/finalize`, `outbox_publish`; `matching_config` закрывает m5 §20 (GUI-сплит по конфигу).

### Fixed (ревью Спринта 7, PASS WITH MINOR)
- GUI `receipt_commit/receipt_reject/receipt_link` публикуют outbox best-effort (Android видит статус без ручной кнопки).
- `budgets::current_period`/default-период отчётов — локальная дата (`chrono::Local`), паритет CLI/GUI.
- Android `StatusRepository.refresh` возвращает `{updated, failed, errors}`, экран истории показывает ошибки сети/ключа/парсинга.
- Предупреждение бюджета 80/100 считается по округлённому проценту.
- Отчёты: подпись про график баланса, «Валюта счёта» и базовые суммы; Tauri `transactions_set_category` → `categoryId`.
- Outbox: `outbox_hash` + перепубликация при изменении items (не только статуса батча), промежуточная публикация после OCR.
- Android `retry_queue` → «Повтор»; `period_bounds` без произвольного диапазона года.

### Verified
- Rust: `cargo fmt`; `cargo clippy --workspace --all-targets -D warnings` — 0; `cargo test --workspace` — **144/144**.
- GUI: `npm run build` (vue-tsc strict + vite) — OK; `cargo check -p finance-gui` — OK.
- Android: `assembleDebug`/`assembleDebugAndroidTest` — OK; `testDebugUnitTest` — 6/6; `connectedDebugAndroidTest` — **41/41** (28 старых + 13 новых).
- CLI e2e (local-folder): бюджеты 2000/1500 → 133% + warning 100, общий 10000 (20%); отчёт income 50000/expense 2000/net 48000, 31 день, баланс 60000→58000; .xlsx открыт openpyxl (4 строки × 11 колонок); outbox опубликовал categories/rules, импорт expense-батча → `cloud_deleted`, status JSON с transaction item; облако пусто.

### Unverified
- Живые WebDAV/S3 и чтение outbox на реальном облаке; GUI runtime в Tauri (сборка/mock); Android на реальном устройстве (эмулятор + тесты); Excel в Excel/LibreOffice (проверен openpyxl); устойчивость dHash к повторной съёмке.

## [0.6.0] - 2026-12-09 — Спринт 6

Коммит: `0e319a8` (код + docs).

### Added
- `core/src/matching/` — дедуп чеков (QR `sha256(fn|i|fp)`, fallback `sha256(merchant|date|total)`, dHash-расстояние), fuzzy-матчинг с транзакциями (сумма ±допуск, дата ±3 дня, Jaro-Winkler продавца), правила (`fuzzy`/`regex`/`exact`, приоритет, теги), авто-коммит (FR-MAT-05), мастер «Новая позиция» (single/split/transfer/manual), связывание с существующей операцией, отклонение, обучение правилам.
- Миграция `0006_matching.sql`: `receipts.dedup_key/duplicate_of/transaction_id/match_json/matched_at`, `matching_rule_tags`, индексы.
- Конфиг `matching.{amount_tolerance,fuzzy_threshold,phash_distance,auto_commit}` + env `FINANCE_MATCHING_*`; `matching.amount_tolerance` получил валидацию 0..=1.
- CLI: `finance receipts match|review|commit|reject|link`, алиас `manual` (ручной ввод при сбое OCR), `finance rules list|add|remove`; `finance import` автоматически запускает матчинг после OCR и возвращает `matching` в headless-отчёте.
- `import::finalize_committed` — двухфазное удаление батча, закоммиченного матчингом; терминальный батч (`auto_committed/committed/duplicate/rejected`) удаляется из облака, `new_item/needs_review` остаются.
- GUI: экран «Чеки» со статусами/фильтром, мастер «Новая позиция» (превью фото, позиции, кандидаты, сплит, теги, создание правила), управление правилами; Tauri-команды `receipts_list/receipt_detail/receipt_commit/receipt_reject/receipt_link/receipt_image/rules_list/rule_add/rule_delete`; mock-режим для browser-smoke.

### Fixed / Design notes
- Разные QR-ключи двух чеков исключают phash-дубликат (иначе одинаковые магазин/сумма/день давали ложный duplicate); phash работает, когда QR хотя бы у одного отсутствует.
- Кандидаты-транзакции блокируют авто-коммит: при неоднозначности чек уходит в `needs_review`, а не создаёт дубль расхода.
- Правила применяются и к позициям чека (подсказка категории для мастера/сплита), merchant-правило решает авто-коммит.
- `transactions::prepare`/`insert` вынесены для атомарной вставки из матчинга (receipt_id/receipt_item_id, теги) без дублирования денежной логики.

### Verified
- Rust: `cargo fmt`; `cargo clippy --workspace --all-targets -D warnings` — 0; `cargo test --workspace` — **133/133** (включая 33 новых теста матчинга: дедуп QR/phash/fallback, авто-коммит, кандидаты, дубликаты, сплит, перевод, ручной ввод, правила, удаление облака).
- Frontend: `npm run build` (vue-tsc strict + vite) — OK.
- CLI e2e (local-folder + реальный Tesseract/PyO3, синтетические чеки): OCR 0.9507 → авто-коммит по правилу, облако очищено; чек без правила → `new_item`; ручной коммит + созданное правило → следующий чек авто-коммитится; повтор фото → `duplicate`; все батчи `cloud_deleted`, файлов в облаке 0.

### Unverified
- Живые WebDAV/S3 (нет endpoint'ов); GUI-операции в Tauri-режиме (проверена сборка; e2e — вручную).
- Реальные фото/чеки и устойчивость dHash к повторной съёмке; Android-батчи с устройства.
- Outbox `status/<batch_id>.json`/`rules.json` для Android — Спринт 7.

## [0.5.0] - 2026-12-08 — Спринт 5

Коммит: `fdc4698` (код + docs).

### Added
- Python OCR-пакет `ocr/finance_ocr`: OpenCV-препроцессинг (perspective/deskew/denoise/CLAHE), QR ФНС через pyzbar + OpenCV, Tesseract rus+eng, парсинг продавца/ИНН/даты/итога/позиций/оплаты, confidence, dHash, JSON `RecognizedReceipt` (§7.3 + аддитивные `payment_type`/`field_confidence`/`preprocess_steps`).
- Rust PyO3-мост `core/src/ocr/mod.rs` (auto-initialize, `sys.path`, `spawn_blocking`, валидация контракта/sha256/лимитов); OCR-обработка `core/src/ocr/receipts.rs` (downloaded/ocr_failed → recognized/needs_review, receipt_items, ocr_json, статус батча).
- Миграция `0005_ocr.sql` (`receipts.payment_type/ocr_json/error/updated_at`, индекс статуса).
- Конфиг `ocr.{enabled,tesseract_cmd,lang,psm,min_confidence,currency}` + env `FINANCE_OCR_*`; feature `ocr` (CLI — да, GUI — без PyO3).
- CLI `finance ocr <image>`, `finance receipts list|ocr`, `finance import --no-ocr`; автоматический OCR после импорта, headless-отчёт дополнен `ocr`/`ocr_error`.
- CI job `ocr-python` (Tesseract rus, ruff/mypy/pytest); `setup-python 3.13` для PyO3 в основной job.

### Verified
- Rust: `cargo fmt`, `cargo clippy --workspace --all-targets -D warnings` — 0, `cargo test --workspace` — **100/100**.
- Python: `pytest ocr/tests` — **9/9**, `ruff check ocr` — 0, `mypy --config-file ocr/pyproject.toml ocr/finance_ocr` — 0.
- Linux (Kubuntu 26.04 VM, 2026-12-09): fmt/clippy 0, `cargo test --workspace` **100/100**, real PyO3 OCR, CLI import+OCR, `npm ci/build`, Tauri build + Xvfb-старт; см. `docs/LINUX_VM.md`.
- Реальный PyO3-тест `FINANCE_OCR_TEST=1` — PASS; `finance ocr` на синтетическом чеке: QR `fn=9289000100123456`, total 250.00, дата, 2 позиции.
- E2E `finance import` фото-батча: OCR выполнился, receipt/batch `recognized` (confidence 0.9493), items milk/bread, облако не удалено до С6.

### Unverified
- Реальные фото чеков и качество Tesseract rus+eng; GUI-OCR (не подключён); упаковка Python/Tesseract в инсталлятор (С8); визуальный GUI-смоук (проверен только Xvfb-старт).
- Матчинг/commit чеков и удаление облака — Спринт 6.

## [0.4.0] - 2026-12-08 — Спринт 4

Коммит: `afc4b49` (код + docs).

### Added
- PC-импорт `core/src/import.rs`: обнаружение `home-finance/inbox/<device>/<batch>`, чтение manifest через `CloudProvider` (включая E2E HFE1), валидация schema_version/batch_id/device_id/имён/sha256/size, скачивание файлов в `<data_dir>/inbox/...`, импорт `expenses.jsonl` с округлением, курсом на дату, категорией и продавцом, `receipts.status='downloaded'` для фото.
- State machine: `downloaded → validated → ocr_pending → committed → cloud_deleted`; `retry_queue` с лимитом попыток, `manual_entry` для ошибок валидации/исчерпания; повторный проход не дублирует импорт.
- Двухфазное удаление: коммит в БД, затем удаление файлов, `manifest.json` — последним; сбой удаления оставляет `committed` и повторяется; удаление без `import_files` — по листингу каталога.
- Идемпотентность/дедуп: PK `import_batches`, `UNIQUE(batch_id, client_tx_id)`, индекс `(source_device, client_tx_id)`, upsert `import_files` по `(batch_id, filename)`.
- Миграция `0003_import.sql`: колонки состояния/ошибок/попыток/локальных путей, `receipts.image_path`, уникальные индексы.
- Конфиг `import.account_id/cloud_id/interval_secs/max_attempts`, env `FINANCE_IMPORT_*`; CLI `finance import --once|--watch|--headless --cloud --account --interval`.
- Hardening (DECISIONS §12): `cloud::validate_path`/`validate_entry_name`/`validate_token`, WebDAV absolute/percent-encoded `href`, отбрасывание небезопасных имён, S3-ошибки с усечённым телом, `sha2` для sha256.

### Verified
- `cargo fmt`; `cargo clippy --workspace --all-targets -D warnings` — 0; `cargo test --workspace` — **84/84**; Android `assembleDebug` (фикс `LocalDate`).
- CLI e2e smoke local-folder: 3 батча → 5 транзакций; expense-батч удалён из облака, два фото-батча `ocr_pending` (файлы локально, `receipts.downloaded`, у смешанного зафиксирована ошибка строки), повторный проход — 0 импортов; двухфазное удаление с инъекцией сбоя — тест.

### Fixed (ревью Спринта 4, PASS WITH MINOR)
- Android `date` — локальный `LocalDate.now()` вместо UTC `Instant` (M1); импортёр принимает offset-aware RFC3339.
- `attempts` не сбрасывается при crash-resume; успешный импорт сбрасывает его перед фазой удаления.
- Миграция `0004`: UNIQUE `(source_device, client_tx_id)` для импортированных позиций.
- Смешанный фото-батч с ошибками строк остаётся `ocr_pending` (фото забирает OCR С5), ошибки — в `error`.
- `validate_entry_name` отвергает `? # %`; S3 `strip_prefix` требует границу `/`; `0.001 RUB` не превращается в 0.00; `--once` учитывается.

### Unverified
- Живые WebDAV/S3 (нет endpoint'ов), `finance import` на реальном облаке и watch-режим под нагрузкой.
- Android-батч с реального устройства; дата `Instant.now()` (UTC) vs локальная дата пользователя — уточнить в С5.
- Фото-батчи остаются в облаке до OCR-коммита Спринта 5 (осознанно).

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
