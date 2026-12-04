# DECISIONS.md — реестр решений проекта «Finance»

Источник истины по требованиям: `docs/AI_SPEC.md` v2.1. Этот файл фиксирует согласованные отклонения/уточнения и технические решения исполнителя. Дата основания: 2026-12-04.

## 1. Решения пользователя (утверждены 2026-12-04)

| # | Вопрос | Решение |
|---|--------|---------|
| 1 | Режим исполнения | Оркестратор (qwen4-max) + субагенты по ролям |
| 2 | Раскладка моделей | qwen4-max — оркестрация/Rust core/release; deepseek-v4-pro — Android/OCR/сложная логика; deepseek-flash — рутина/UI/QA; ревьюер — модель, отличная от автора кода |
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
7. НЕПРОВЕРЕНО (проверить при реализации Спринта 1): ЦБ РФ публикует курсы за номинал (JPY — за 100); нормализация `rate = value / nominal`.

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
- Спринт 1: не начат; старт по явному подтверждению пользователя.
- Linux-верификация отложена пользователем 2026-12-04 (VM позже). Окружение проверено: Win10 Pro, Hyper-V включён (vmms Running), VirtualBox 7.1.6 установлен. Рекомендация: VirtualBox-гость Ubuntu 24.04 LTS (4 vCPU/8GB/64GB, Guest Additions) только для install/smoke по ТЗ 12.3; Linux-сборки — CI; Hyper-V не отключать. libfuse2 для AppImage на 24.04 — непроверено, проверить при smoke.

## 6. Disposition кросс-ревью Спринта 0 (deepseek-v4-pro, 2026-12-04)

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