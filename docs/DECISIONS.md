# DECISIONS.md — реестр решений проекта «Finance»

Источник истины по требованиям: `docs/AI_SPEC.md` v2.1. Этот файл фиксирует согласованные отклонения/уточнения и технические решения исполнителя. Дата основания: 2026-12-04.

## 1. Решения пользователя (утверждены 2026-12-04)

| # | Вопрос | Решение |
|---|--------|---------|
| 1 | Режим исполнения | Оркестратор (основная сессия) + субагенты по ролям |
| 2 | Раскладка моделей | Qwen 3.8 max — оркестрация/Rust core/release (изменено 2026-12-05, ранее qwen4-max); deepseek-v4-pro — Android/OCR/сложная логика; deepseek-flash — рутина/UI/QA; промежуточное ревью — модель, отличная от автора кода; финальное ревью — qwen4-max (добавлено 2026-12-05). Переключение модели основной сессии выполняет пользователь в хосте |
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