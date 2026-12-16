use clap::{Parser, Subcommand};
use finance_core::cli_logic::{self, InitOptions};
use finance_core::config::resolve_data_dir;
use finance_core::matching::commit::{self as receipt_commit, CommitInput, SplitInput};
use finance_core::matching::rules::{self as matching_rules, NewRule};
use finance_core::ocr::{self, receipts, OcrAiConfig, OcrConfig};
use finance_core::{
    accounts, backup, budgets, categories, cloud, doctor, export, matching, outbox, payees, rates,
    reports, tags, transactions, update,
};
use std::path::PathBuf;
use std::process::ExitCode;

/// Exit codes: 0 — успех; 1 — runtime-ошибка; 2 — ошибка использования (clap).
#[derive(Parser)]
#[command(
    name = "finance",
    version,
    about = "Finance — local-first домашняя бухгалтерия"
)]
struct Cli {
    /// Каталог данных (приоритет выше env FINANCE_DATA_DIR и config)
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Первый запуск: конфиг + БД с миграциями
    Init {
        #[arg(long)]
        base_currency: Option<String>,
        #[arg(long)]
        language: Option<String>,
        #[arg(long)]
        theme: Option<String>,
    },
    /// Чтение/запись настроек (config.toml)
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    Accounts {
        #[command(subcommand)]
        action: AccountsAction,
    },
    Categories {
        #[command(subcommand)]
        action: CategoriesAction,
    },
    Tags {
        #[command(subcommand)]
        action: TagsAction,
    },
    Payees {
        #[command(subcommand)]
        action: PayeesAction,
    },
    Transactions {
        #[command(subcommand)]
        action: TransactionsAction,
    },
    Rates {
        #[command(subcommand)]
        action: RatesAction,
    },
    /// Экспорт транзакций в CSV (FR-EXP-01)
    Export {
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        account: Option<String>,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long, value_enum, default_value_t = ExportFormat::Csv)]
        format: ExportFormat,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Балансы счетов и общий баланс в базовой валюте
    Balances {
        #[arg(long)]
        date: Option<String>,
    },
    /// Облачные конфиги и pairing (FR-CLD-01..05)
    Cloud {
        #[command(subcommand)]
        action: CloudAction,
    },
    /// PC-импорт inbox-батчей (FR-IMP-01..03): download/validate/dedup/commit/delete
    Import {
        /// Один проход (по умолчанию)
        #[arg(long, conflicts_with = "watch")]
        once: bool,
        /// Повторять проходы с интервалом (для планировщика/демона)
        #[arg(long)]
        watch: bool,
        /// Компактный JSON-отчёт без интерактива (для планировщика)
        #[arg(long)]
        headless: bool,
        /// Облачный конфиг (иначе import.cloud_id / единственный конфиг)
        #[arg(long)]
        cloud: Option<String>,
        /// Счёт для импортированных расходов (иначе import.account_id / первый счёт валюты)
        #[arg(long)]
        account: Option<String>,
        /// Интервал watch, секунды (иначе import.interval_secs)
        #[arg(long)]
        interval: Option<u64>,
        /// Не запускать OCR после импорта (фото останутся downloaded)
        #[arg(long)]
        no_ocr: bool,
    },
    /// Отладка OCR: распознать один чек и вывести RecognizedReceipt (FR-OCR-06)
    Ocr {
        image: PathBuf,
        #[arg(long)]
        lang: Option<String>,
        #[arg(long)]
        psm: Option<u32>,
        #[arg(long)]
        tesseract_cmd: Option<String>,
        #[arg(long)]
        currency: Option<String>,
        /// Не использовать AI-движок для этого чека (только Tesseract/QR)
        #[arg(long)]
        no_ai: bool,
        /// Использовать AI-движок принудительно (иначе — ocr.ai.enabled)
        #[arg(long, conflicts_with = "no_ai")]
        ai: bool,
    },
    /// Чеки: список, OCR, матчинг, ручное решение (Спринты 5–6)
    Receipts {
        #[command(subcommand)]
        action: ReceiptsAction,
    },
    /// Правила матчинга (FR-MAT-03/07)
    Rules {
        #[command(subcommand)]
        action: RulesAction,
    },
    /// Бюджеты: лимиты по категориям и общий (FR-BUD-01/02)
    Budgets {
        #[command(subcommand)]
        action: BudgetsAction,
    },
    /// Отчёты: метрики, категории, динамика баланса (FR-RPT-01..03)
    Reports {
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        account: Option<String>,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        tag: Option<String>,
    },
    /// Outbox для Android: categories.json/rules.json/status (FR-CLD-09)
    Outbox {
        #[command(subcommand)]
        action: OutboxAction,
    },
    /// Обновления: check/apply/set-source (FR-UPD-01..06)
    Update {
        #[command(subcommand)]
        action: UpdateAction,
    },
    /// Диагностика: БД/конфиг/облако/OCR/курсы/обновления (FR-DEP-08)
    Doctor,
    /// Бэкап и восстановление SQLite (FR-DEP-09)
    Backup {
        #[command(subcommand)]
        action: BackupAction,
    },
}

#[derive(Subcommand)]
enum UpdateAction {
    /// Проверить обновления (--from-file — локальный manifest)
    Check {
        #[arg(long)]
        from_file: Option<PathBuf>,
        /// Скачать артефакт и проверить sha256 + Ed25519-подпись
        #[arg(long)]
        verify: bool,
    },
    /// Скачать/проверить (подпись+sha256) и запустить установщик
    Apply {
        /// Установить локальный файл без проверки подписи (manual)
        #[arg(long)]
        from_file: Option<PathBuf>,
    },
    /// Переключить первый источник обновлений: github|vps|s3|manual
    SetSource { name: String },
}

#[derive(Subcommand)]
enum BackupAction {
    Create,
    Restore { path: PathBuf },
}

#[derive(Subcommand)]
enum BudgetsAction {
    List {
        #[arg(long)]
        period: Option<String>,
    },
    /// Лимиты + факт + предупреждения 80/100
    Overview {
        #[arg(long)]
        period: Option<String>,
    },
    Add {
        #[arg(long)]
        period: String,
        #[arg(long)]
        limit: f64,
        /// Категория (иначе общий лимит на месяц)
        #[arg(long)]
        category: Option<String>,
    },
    Update {
        id: String,
        #[arg(long)]
        period: String,
        #[arg(long)]
        limit: f64,
        #[arg(long)]
        category: Option<String>,
    },
    Delete {
        id: String,
    },
}

#[derive(Subcommand)]
enum OutboxAction {
    /// Опубликовать всё: справочники + изменившиеся статусы
    Publish,
    /// Только categories.json/rules.json
    Directories,
    /// Только изменившиеся status/<batch_id>.json
    Status,
}

#[derive(Subcommand)]
enum RulesAction {
    List,
    Add {
        #[arg(long)]
        pattern: String,
        #[arg(long, value_enum, default_value_t = RuleMatchType::Fuzzy)]
        match_type: RuleMatchType,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        account: Option<String>,
        #[arg(long, default_value_t = 10)]
        priority: i64,
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,
    },
    Remove {
        id: String,
    },
}

#[derive(Clone, clap::ValueEnum)]
enum RuleMatchType {
    Fuzzy,
    Regex,
    Exact,
}

impl RuleMatchType {
    fn as_str(&self) -> &'static str {
        match self {
            RuleMatchType::Fuzzy => "fuzzy",
            RuleMatchType::Regex => "regex",
            RuleMatchType::Exact => "exact",
        }
    }
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)]
enum ReceiptsAction {
    List {
        #[arg(long)]
        status: Option<String>,
    },
    /// Распознать чеки в статусе downloaded/ocr_failed (--review — needs_review; --id — один чек)
    Ocr {
        #[arg(long, default_value_t = 50)]
        limit: usize,
        /// Пере-распознать чеки в статусе needs_review
        #[arg(long, conflicts_with = "id")]
        review: bool,
        /// Пере-распознать один чек по id (downloaded/ocr_failed/needs_review/recognized)
        #[arg(long)]
        id: Option<String>,
    },
    /// Матчинг: дедуп, транзакции, правила, авто-коммит (FR-MAT-01..05)
    Match {
        #[arg(long, default_value_t = 100)]
        limit: usize,
        /// Не удалять завершённые батчи из облака (оставить committed)
        #[arg(long)]
        no_delete: bool,
    },
    /// Разбор чека: поля, позиции, кандидаты, подсказки (FR-MAT-02/06)
    #[command(alias = "show")]
    Review { id: String },
    /// Мастер «Новая позиция»: коммит чека расходом/доходом/переводом,
    /// сплит, создание правила; алиас "manual" — ручной ввод при сбое OCR.
    #[command(alias = "manual")]
    Commit {
        id: String,
        #[arg(long, default_value = "expense")]
        kind: String,
        #[arg(long)]
        account: Option<String>,
        #[arg(long)]
        to_account: Option<String>,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        new_category: Option<String>,
        #[arg(long)]
        date: Option<String>,
        #[arg(long)]
        payee: Option<String>,
        #[arg(long)]
        comment: Option<String>,
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,
        /// Сплит: AMOUNT[:CATEGORY][@RECEIPT_ITEM_ID], можно повторять
        #[arg(long = "split", value_name = "AMOUNT[:CATEGORY][@ITEM]")]
        splits: Vec<String>,
        #[arg(long)]
        create_rule: bool,
        #[arg(long)]
        rule_pattern: Option<String>,
        #[arg(long)]
        rule_match_type: Option<String>,
        /// Сумма для ручного ввода/коррекции (FR-MAT-08)
        #[arg(long)]
        amount: Option<f64>,
        /// Не удалять завершённый батч из облака
        #[arg(long)]
        no_delete: bool,
    },
    Reject {
        id: String,
        #[arg(long)]
        no_delete: bool,
    },
    /// Связать чек с существующей транзакцией (FR-MAT-02)
    Link {
        id: String,
        #[arg(long)]
        transaction: String,
        #[arg(long)]
        no_delete: bool,
    },
}

#[derive(Subcommand)]
enum CloudAction {
    /// Добавить конфиг провайдера (токен — в keyring, не в БД)
    Add {
        #[arg(long)]
        provider: String,
        #[arg(long)]
        url: String,
        #[arg(long, default_value = "")]
        root: String,
        #[arg(long)]
        token: Option<String>,
    },
    List,
    /// Проверка доступности и создание структуры home-finance/ (FR-CLD-02)
    Test {
        id: String,
    },
    Remove {
        id: String,
    },
    /// Pairing-параметры для Android (FR-CLD-03); --qr — ASCII-QR в терминал
    Pair {
        id: String,
        #[arg(long)]
        qr: bool,
    },
    /// Получить OAuth-токен Яндекса по коду подтверждения (для `cloud add --token oauth:...`)
    YandexToken {
        /// ClientID приложения Яндекс OAuth
        #[arg(long)]
        client_id: String,
        /// Client secret приложения Яндекс OAuth
        #[arg(long)]
        client_secret: String,
        /// Код подтверждения из браузера; без флага читается из stdin
        #[arg(long)]
        code: Option<String>,
    },
}

#[derive(Subcommand)]
enum ConfigAction {
    Get { key: String },
    Set { key: String, value: String },
}

/// Excel — Спринт 7; неизвестный формат clap отклоняет с exit 2.
#[derive(Clone, clap::ValueEnum)]
enum ExportFormat {
    Csv,
    Xlsx,
}

#[derive(Subcommand)]
enum AccountsAction {
    List {
        #[arg(long)]
        all: bool,
    },
    Add {
        name: String,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        currency: String,
        #[arg(long, default_value_t = 0.0)]
        initial_balance: f64,
    },
    Update {
        id: String,
        name: String,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        currency: String,
        #[arg(long, default_value_t = 0.0)]
        initial_balance: f64,
        #[arg(long)]
        archived: Option<bool>,
    },
    Archive {
        id: String,
        #[arg(long)]
        off: bool,
    },
}

#[derive(Subcommand)]
enum CategoriesAction {
    List,
    Add {
        name: String,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        parent: Option<String>,
        #[arg(long)]
        color: Option<String>,
    },
    Update {
        id: String,
        name: String,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        parent: Option<String>,
        #[arg(long)]
        color: Option<String>,
    },
    Delete {
        id: String,
    },
}

#[derive(Subcommand)]
enum TagsAction {
    List,
    Add { name: String },
    Update { id: String, name: String },
    Delete { id: String },
}

#[derive(Subcommand)]
enum PayeesAction {
    List,
    Add {
        name: String,
        #[arg(long)]
        inn: Option<String>,
    },
    Update {
        id: String,
        name: String,
        #[arg(long)]
        inn: Option<String>,
    },
    Delete {
        id: String,
    },
}

#[derive(Subcommand)]
enum TransactionsAction {
    List {
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        account: Option<String>,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        limit: Option<i64>,
        #[arg(long)]
        offset: Option<i64>,
    },
    Add {
        #[arg(long)]
        account: String,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        amount: f64,
        #[arg(long)]
        currency: String,
        #[arg(long)]
        date: String,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        payee: Option<String>,
        #[arg(long)]
        comment: Option<String>,
        #[arg(long)]
        tags: Vec<String>,
    },
    Transfer {
        #[arg(long)]
        from: String,
        #[arg(long)]
        to: String,
        #[arg(long)]
        amount: f64,
        #[arg(long)]
        date: String,
        #[arg(long)]
        comment: Option<String>,
    },
    Update {
        id: String,
        #[arg(long)]
        date: String,
        #[arg(long)]
        amount: f64,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        payee: Option<String>,
        #[arg(long)]
        comment: Option<String>,
        #[arg(long)]
        tags: Vec<String>,
    },
    Delete {
        ids: Vec<String>,
    },
    SetCategory {
        ids: Vec<String>,
        #[arg(long)]
        category: Option<String>,
    },
}

#[derive(Subcommand)]
enum RatesAction {
    List {
        #[arg(long)]
        date: Option<String>,
    },
    Fetch {
        #[arg(long)]
        date: Option<String>,
    },
    Set {
        quote: String,
        date: String,
        rate: f64,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    finance_core::ocr::configure_bundled_runtime();
    let cli = Cli::parse();
    let data_dir = resolve_data_dir(cli.data_dir.as_deref());
    match run(&data_dir, cli.command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), cli_logic::CoreError> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

/// `AMOUNT[:CATEGORY][@RECEIPT_ITEM_ID]` → SplitInput мастера «Новая позиция».
fn parse_splits(raw: &[String]) -> Result<Vec<SplitInput>, cli_logic::CoreError> {
    let mut splits = Vec::with_capacity(raw.len());
    for value in raw {
        let (amount_part, receipt_item_id) = match value.split_once('@') {
            Some((amount, item)) => (amount, Some(item.to_string())),
            None => (value.as_str(), None),
        };
        let (amount_raw, category_id) = match amount_part.split_once(':') {
            Some((amount, category)) => (
                amount,
                (!category.trim().is_empty()).then(|| category.to_string()),
            ),
            None => (amount_part, None),
        };
        let amount = amount_raw.trim().parse::<f64>().map_err(|_| {
            finance_core::matching::MatchError::InvalidInput(format!(
                "invalid --split amount: {value}"
            ))
        })?;
        if !amount.is_finite() || amount <= 0.0 {
            return Err(finance_core::matching::MatchError::InvalidInput(format!(
                "--split amount must be positive: {value}"
            ))
            .into());
        }
        splits.push(SplitInput {
            amount,
            category_id,
            new_category_name: None,
            comment: None,
            receipt_item_id,
        });
    }
    Ok(splits)
}

/// Отчёт импорта + OCR + матчинг одного прохода (headless-контракт).
#[derive(serde::Serialize)]
struct ImportRun {
    #[serde(flatten)]
    report: finance_core::import::ImportReport,
    #[serde(skip_serializing_if = "Option::is_none")]
    ocr: Option<receipts::OcrReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ocr_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    matching: Option<matching::MatchReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    matching_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outbox: Option<outbox::OutboxReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outbox_error: Option<String>,
}

/// Init/Config не требуют pool (ревью findings 16/28): household создаётся в init
/// уже с базой после применения flags.
async fn run_no_db(
    data_dir: &std::path::Path,
    command: Command,
) -> Result<(), finance_core::cli_logic::CoreError> {
    match command {
        Command::Init {
            base_currency,
            language,
            theme,
        } => {
            let config = cli_logic::init(
                data_dir,
                InitOptions {
                    base_currency,
                    language,
                    theme,
                },
            )
            .await?;
            println!(
                "initialized: data_dir={} base_currency={} language={} theme={}",
                data_dir.display(),
                config.general.base_currency,
                config.general.language,
                config.general.theme
            );
        }
        Command::Config { action } => match action {
            ConfigAction::Get { key } => {
                println!("{}", cli_logic::config_get(data_dir, &key)?);
            }
            ConfigAction::Set { key, value } => {
                cli_logic::config_set(data_dir, &key, &value)?;
                println!("ok");
            }
        },
        Command::Ocr {
            image,
            lang,
            psm,
            tesseract_cmd,
            currency,
            no_ai,
            ai,
        } => run_ocr(
            data_dir,
            image,
            OcrRunOptions {
                lang,
                psm,
                tesseract_cmd,
                currency,
                no_ai,
                ai,
            },
        )?,
        Command::Backup {
            action: BackupAction::Restore { path },
        } => {
            let outcome = backup::restore(data_dir, &path)?;
            print_json(&outcome)?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

struct OcrRunOptions {
    lang: Option<String>,
    psm: Option<u32>,
    tesseract_cmd: Option<String>,
    currency: Option<String>,
    no_ai: bool,
    ai: bool,
}

fn run_ocr(
    data_dir: &std::path::Path,
    image: PathBuf,
    options: OcrRunOptions,
) -> Result<(), cli_logic::CoreError> {
    let OcrRunOptions {
        lang,
        psm,
        tesseract_cmd,
        currency,
        no_ai,
        ai,
    } = options;
    let mut config = finance_core::config::Config::load(data_dir)?;
    config.apply_env();
    let mut ocr_config = OcrConfig::from_prefs(&config);
    if no_ai {
        ocr_config.ai = None;
    } else if ai && ocr_config.ai.is_none() {
        let ai_prefs = &config.ocr.ai;
        ocr_config.ai = Some(OcrAiConfig {
            base_url: ai_prefs.base_url.clone(),
            model: ai_prefs.model.clone(),
            api_key: ocr::resolve_ai_api_key(&finance_core::cloud::KeyringStore),
            timeout_secs: ai_prefs.timeout_secs.clamp(5, 600),
        });
    }
    if let Some(lang) = lang {
        ocr_config.lang = lang;
    }
    if let Some(psm) = psm {
        if psm > 13 {
            return Err(finance_core::config::ConfigError::InvalidValue {
                key: "ocr.psm".to_string(),
                value: psm.to_string(),
            }
            .into());
        }
        ocr_config.psm = psm;
    }
    if let Some(command) = tesseract_cmd {
        ocr_config.tesseract_cmd = Some(command);
    }
    if let Some(currency) = currency {
        ocr_config.currency = currency.to_ascii_uppercase();
    }
    let envelope = ocr::recognize(&image, &ocr_config)?;
    print_json(&envelope)?;
    Ok(())
}

async fn run(
    data_dir: &std::path::Path,
    command: Command,
) -> Result<(), finance_core::cli_logic::CoreError> {
    if matches!(
        command,
        Command::Init { .. } | Command::Config { .. } | Command::Ocr { .. }
    ) {
        return run_no_db(data_dir, command).await;
    }
    // restore нельзя выполнять при открытом пуле: сначала закрываем БД.
    if matches!(
        &command,
        Command::Backup {
            action: BackupAction::Restore { .. }
        }
    ) {
        return run_no_db(data_dir, command).await;
    }
    let mut config = finance_core::config::Config::load(data_dir)?;
    config.apply_env();
    let base = config.general.base_currency.clone();
    let pool = finance_core::db::open(data_dir).await?;
    accounts::ensure_household(&pool, &base).await?;
    match command {
        Command::Init { .. } | Command::Config { .. } => unreachable!(),
        Command::Accounts { action } => match action {
            AccountsAction::List { all } => {
                print_json(&accounts::list_with_balances(&pool, all).await?)?
            }
            AccountsAction::Add {
                name,
                kind,
                currency,
                initial_balance,
            } => {
                print_json(&accounts::add(&pool, &name, &kind, &currency, initial_balance).await?)?
            }
            AccountsAction::Update {
                id,
                name,
                kind,
                currency,
                initial_balance,
                archived,
            } => {
                let current = accounts::get(&pool, &id).await?;
                accounts::update(
                    &pool,
                    &id,
                    &name,
                    &kind,
                    &currency,
                    initial_balance,
                    archived.unwrap_or(current.is_archived),
                )
                .await?;
                println!("ok");
            }
            AccountsAction::Archive { id, off } => {
                accounts::set_archived(&pool, &id, !off).await?;
                println!("ok");
            }
        },
        Command::Categories { action } => match action {
            CategoriesAction::List => print_json(&categories::list(&pool).await?)?,
            CategoriesAction::Add {
                name,
                kind,
                parent,
                color,
            } => print_json(
                &categories::add(&pool, &name, &kind, parent.as_deref(), color.as_deref()).await?,
            )?,
            CategoriesAction::Update {
                id,
                name,
                kind,
                parent,
                color,
            } => {
                categories::update(
                    &pool,
                    &id,
                    &name,
                    &kind,
                    parent.as_deref(),
                    color.as_deref(),
                )
                .await?;
                println!("ok");
            }
            CategoriesAction::Delete { id } => {
                categories::delete(&pool, &id).await?;
                println!("ok");
            }
        },
        Command::Tags { action } => match action {
            TagsAction::List => print_json(&tags::list(&pool).await?)?,
            TagsAction::Add { name } => print_json(&tags::add(&pool, &name).await?)?,
            TagsAction::Update { id, name } => print_json(&tags::update(&pool, &id, &name).await?)?,
            TagsAction::Delete { id } => {
                tags::delete(&pool, &id).await?;
                println!("ok");
            }
        },
        Command::Payees { action } => match action {
            PayeesAction::List => print_json(&payees::list(&pool).await?)?,
            PayeesAction::Add { name, inn } => {
                print_json(&payees::add(&pool, &name, inn.as_deref()).await?)?
            }
            PayeesAction::Update { id, name, inn } => {
                payees::update(&pool, &id, &name, inn.as_deref()).await?;
                println!("ok");
            }
            PayeesAction::Delete { id } => {
                payees::delete(&pool, &id).await?;
                println!("ok");
            }
        },
        Command::Transactions { action } => match action {
            TransactionsAction::List {
                from,
                to,
                account,
                category,
                tag,
                kind,
                limit,
                offset,
            } => {
                let filter = transactions::TxnFilter {
                    from,
                    to,
                    account_id: account,
                    category_id: category,
                    tag_id: tag,
                    kind,
                    limit,
                    offset,
                };
                print_json(&transactions::list(&pool, &filter).await?)?
            }
            TransactionsAction::Add {
                account,
                kind,
                amount,
                currency,
                date,
                category,
                payee,
                comment,
                tags,
            } => {
                let input = transactions::NewTxn {
                    account_id: account,
                    kind,
                    amount,
                    currency,
                    date,
                    category_id: category,
                    payee_id: payee,
                    comment,
                    tag_ids: tags,
                };
                print_json(&transactions::add(&pool, &base, &input).await?)?
            }
            TransactionsAction::Transfer {
                from,
                to,
                amount,
                date,
                comment,
            } => {
                let input = transactions::TransferInput {
                    from_account_id: from,
                    to_account_id: to,
                    amount,
                    date,
                    comment,
                };
                print_json(&transactions::transfer(&pool, &base, &input).await?)?
            }
            TransactionsAction::Update {
                id,
                date,
                amount,
                category,
                payee,
                comment,
                tags,
            } => {
                let input = transactions::TxnUpdate {
                    id,
                    date,
                    amount,
                    category_id: category,
                    payee_id: payee,
                    comment,
                    tag_ids: tags,
                };
                transactions::update(&pool, &base, &input).await?;
                println!("ok");
            }
            TransactionsAction::Delete { ids } => {
                transactions::delete(&pool, &ids).await?;
                println!("ok");
            }
            TransactionsAction::SetCategory { ids, category } => {
                transactions::set_category(&pool, &ids, category.as_deref()).await?;
                println!("ok");
            }
        },
        Command::Rates { action } => match action {
            RatesAction::List { date } => {
                let date = date.map(|d| rates::parse_date(&d)).transpose()?;
                print_json(&rates::list_rates(&pool, &base, date).await?)?
            }
            RatesAction::Fetch { date } => {
                let date = match date {
                    Some(d) => rates::parse_date(&d)?,
                    None => rates::today(),
                };
                print_json(&rates::fetch_rates(&pool, &base, date).await?)?
            }
            RatesAction::Set { quote, date, rate } => {
                rates::set_rate(&pool, &base, &quote, rates::parse_date(&date)?, rate).await?;
                println!("ok");
            }
        },
        Command::Export {
            from,
            to,
            account,
            category,
            tag,
            kind,
            format,
            out,
        } => {
            let filter = transactions::TxnFilter {
                from,
                to,
                account_id: account,
                category_id: category,
                tag_id: tag,
                kind,
                limit: None,
                offset: None,
            };
            match format {
                ExportFormat::Csv => {
                    let csv = export::transactions_csv(&pool, &base, &filter).await?;
                    match out {
                        Some(path) => {
                            // BOM для кириллицы в Excel Windows (паритет с GUI-экспортом)
                            std::fs::write(&path, format!("\u{FEFF}{csv}"))?;
                            println!("written: {}", path.display());
                        }
                        None => print!("{csv}"),
                    }
                }
                ExportFormat::Xlsx => {
                    let bytes = export::transactions_xlsx(&pool, &base, &filter).await?;
                    let Some(path) = out else {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "--out <file.xlsx> is required for --format xlsx",
                        )
                        .into());
                    };
                    std::fs::write(&path, bytes)?;
                    println!("written: {}", path.display());
                }
            }
        }
        Command::Balances { date } => {
            let date = match date {
                Some(d) => rates::parse_date(&d)?,
                None => rates::today(),
            };
            print_json(&accounts::balances(&pool, &base, date).await?)?
        }
        Command::Import {
            once,
            watch,
            headless,
            cloud,
            account,
            interval,
            no_ocr,
        } => {
            // --once конфликтует с --watch в clap; флаг оставлен для явного контракта.
            let watch = watch && !once;
            let interval = match interval {
                Some(0) => {
                    return Err(finance_core::import::ImportError::Config(
                        "--interval must be positive".to_string(),
                    )
                    .into())
                }
                Some(value) => value,
                None => config.import.interval_secs.max(1),
            };
            let cloud_config = cloud::resolve_import_config(
                &pool,
                cloud.as_deref(),
                config.import.cloud_id.as_deref(),
            )
            .await?;
            let provider = cloud::build_provider(&cloud_config, &cloud::KeyringStore, &config)?;
            let options = finance_core::import::ImportOptions {
                account_id: account.or_else(|| config.import.account_id.clone()),
                max_attempts: 0,
            };
            let run_ocr = !no_ocr && config.ocr.enabled;
            loop {
                let report = finance_core::import::run_once(
                    &pool,
                    provider.as_ref(),
                    data_dir,
                    &config,
                    &options,
                )
                .await?;
                let (ocr_report, ocr_error) = if run_ocr {
                    match receipts::process_pending(&pool, &config, 50).await {
                        Ok(report) => (Some(report), None),
                        Err(error) => (None, Some(error.to_string())),
                    }
                } else {
                    (None, None)
                };
                // Промежуточная публикация после OCR: Android видит
                // recognized/needs_review до матчинга.
                if run_ocr {
                    let _ = outbox::publish_changed_statuses(&pool, provider.as_ref(), 500).await;
                }
                let (match_report, match_error) = if run_ocr {
                    match matching::run_pending(
                        &pool,
                        &config,
                        data_dir,
                        Some(provider.as_ref()),
                        100,
                    )
                    .await
                    {
                        Ok(report) => (Some(report), None),
                        Err(error) => (None, Some(error.to_string())),
                    }
                } else {
                    (None, None)
                };
                // Outbox публикуется после каждого прохода: Android видит
                // загружено/распознано/проверка/проведено/удалено (FR-CLD-09).
                let (outbox_report, outbox_error) =
                    match outbox::publish_all(&pool, provider.as_ref()).await {
                        Ok(report) => (Some(report), None),
                        Err(error) => (None, Some(error.to_string())),
                    };
                let run = ImportRun {
                    report,
                    ocr: ocr_report,
                    ocr_error,
                    matching: match_report,
                    matching_error: match_error,
                    outbox: outbox_report,
                    outbox_error,
                };
                if headless {
                    println!("{}", serde_json::to_string(&run)?);
                } else {
                    print_json(&run)?;
                }
                if !watch {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
            }
        }
        Command::Ocr { .. } => unreachable!("handled by run_no_db"),
        Command::Receipts { action } => match action {
            ReceiptsAction::List { status } => {
                print_json(&receipts::list(&pool, status.as_deref()).await?)?
            }
            ReceiptsAction::Ocr { limit, review, id } => {
                let report = if let Some(id) = id {
                    receipts::reprocess(&pool, &config, &id).await?
                } else if review {
                    receipts::process_review(&pool, &config, limit).await?
                } else {
                    receipts::process_pending(&pool, &config, limit).await?
                };
                if let Some(provider) = cloud::optional_provider(&pool, &config).await {
                    let _ = outbox::publish_changed_statuses(&pool, provider.as_ref(), 500).await;
                }
                print_json(&report)?;
            }
            ReceiptsAction::Match { limit, no_delete } => {
                let provider = if no_delete {
                    None
                } else {
                    cloud::optional_provider(&pool, &config).await
                };
                let report =
                    matching::run_pending(&pool, &config, data_dir, provider.as_deref(), limit)
                        .await?;
                if let Some(provider) = provider.as_deref() {
                    let _ = outbox::publish_all(&pool, provider).await;
                }
                print_json(&report)?;
            }
            ReceiptsAction::Review { id } => {
                print_json(&matching::detail(&pool, &config, &id).await?)?
            }
            ReceiptsAction::Commit {
                id,
                kind,
                account,
                to_account,
                category,
                new_category,
                date,
                payee,
                comment,
                tags,
                splits,
                create_rule,
                rule_pattern,
                rule_match_type,
                amount,
                no_delete,
            } => {
                let input = CommitInput {
                    receipt_id: id,
                    kind,
                    account_id: account,
                    to_account_id: to_account,
                    category_id: category,
                    new_category_name: new_category,
                    date,
                    payee_name: payee,
                    comment,
                    tag_ids: tags,
                    splits: parse_splits(&splits)?,
                    create_rule,
                    rule_pattern,
                    rule_match_type,
                    amount,
                };
                let provider = if no_delete {
                    None
                } else {
                    cloud::optional_provider(&pool, &config).await
                };
                let result =
                    receipt_commit::commit(&pool, &config, data_dir, provider.as_deref(), &input)
                        .await?;
                if let Some(provider) = provider.as_deref() {
                    let _ = outbox::publish_all(&pool, provider).await;
                }
                print_json(&result)?;
            }
            ReceiptsAction::Reject { id, no_delete } => {
                let provider = if no_delete {
                    None
                } else {
                    cloud::optional_provider(&pool, &config).await
                };
                let result =
                    receipt_commit::reject(&pool, &config, data_dir, provider.as_deref(), &id)
                        .await?;
                if let Some(provider) = provider.as_deref() {
                    let _ = outbox::publish_all(&pool, provider).await;
                }
                print_json(&result)?;
            }
            ReceiptsAction::Link {
                id,
                transaction,
                no_delete,
            } => {
                let provider = if no_delete {
                    None
                } else {
                    cloud::optional_provider(&pool, &config).await
                };
                let result = receipt_commit::link_existing(
                    &pool,
                    &config,
                    data_dir,
                    provider.as_deref(),
                    &id,
                    &transaction,
                )
                .await?;
                if let Some(provider) = provider.as_deref() {
                    let _ = outbox::publish_all(&pool, provider).await;
                }
                print_json(&result)?;
            }
        },
        Command::Rules { action } => match action {
            RulesAction::List => print_json(&matching_rules::list(&pool).await?)?,
            RulesAction::Add {
                pattern,
                match_type,
                category,
                account,
                priority,
                tags,
            } => {
                let rule = NewRule {
                    pattern,
                    match_type: match_type.as_str().to_string(),
                    category_id: category,
                    account_id: account,
                    priority,
                    tag_ids: tags,
                    created_from: Some("cli".to_string()),
                };
                print_json(&matching_rules::add(&pool, &rule).await?)?;
            }
            RulesAction::Remove { id } => {
                matching_rules::delete(&pool, &id).await?;
                println!("ok");
            }
        },
        Command::Budgets { action } => match action {
            BudgetsAction::List { period } => {
                print_json(&budgets::list(&pool, period.as_deref()).await?)?
            }
            BudgetsAction::Overview { period } => {
                let period = period.unwrap_or_else(budgets::current_period);
                print_json(&budgets::overview(&pool, &base, &period).await?)?
            }
            BudgetsAction::Add {
                period,
                limit,
                category,
            } => {
                let input = budgets::BudgetInput {
                    category_id: category,
                    limit_amount: limit,
                    period,
                };
                print_json(&budgets::add(&pool, &base, &input).await?)?
            }
            BudgetsAction::Update {
                id,
                period,
                limit,
                category,
            } => {
                let input = budgets::BudgetInput {
                    category_id: category,
                    limit_amount: limit,
                    period,
                };
                print_json(&budgets::update(&pool, &base, &id, &input).await?)?
            }
            BudgetsAction::Delete { id } => {
                budgets::delete(&pool, &id).await?;
                println!("ok");
            }
        },
        Command::Reports {
            from,
            to,
            account,
            category,
            tag,
        } => {
            let filter = reports::ReportFilter {
                from,
                to,
                account_id: account,
                category_id: category,
                tag_id: tag,
            };
            print_json(&reports::summary(&pool, &base, &filter).await?)?
        }
        Command::Outbox { action } => {
            let provider = cloud::optional_provider(&pool, &config)
                .await
                .ok_or_else(|| {
                    finance_core::cloud::CloudError::ConfigSelection(
                        "no cloud config: run `finance cloud add` first".to_string(),
                    )
                })?;
            let report = match action {
                OutboxAction::Publish => outbox::publish_all(&pool, provider.as_ref()).await?,
                OutboxAction::Directories => {
                    outbox::publish_directories(&pool, provider.as_ref()).await?
                }
                OutboxAction::Status => {
                    outbox::publish_changed_statuses(&pool, provider.as_ref(), 500).await
                }
            };
            print_json(&report)?;
        }
        Command::Update { action } => match action {
            UpdateAction::Check { from_file, verify } => {
                let client = update::UpdateClient::new(&config.update)?;
                let info = match from_file {
                    Some(path) => client.check_file(&path, update::platform()).await?,
                    None => client.check(update::platform()).await?,
                };
                print_json(&info)?;
                if verify {
                    let downloaded = client.download(&info.manifest, update::platform()).await?;
                    print_json(&serde_json::json!({
                        "verified": true,
                        "version": downloaded.version,
                        "path": downloaded.path,
                        "sha256": downloaded.sha256,
                        "attempts": downloaded.attempts,
                    }))?;
                }
            }
            UpdateAction::Apply { from_file } => match from_file {
                Some(path) => {
                    eprintln!(
                        "warning: --from-file запускает локальный файл без проверки подписи (manual)"
                    );
                    update::launch_installer(&path)?;
                    println!("launched: {}", path.display());
                }
                None => {
                    let client = update::UpdateClient::new(&config.update)?;
                    let info = client.check(update::platform()).await?;
                    if !info.available {
                        println!(
                            "no update available (current {}, latest {})",
                            info.current_version, info.manifest.version
                        );
                    } else {
                        let downloaded =
                            client.download(&info.manifest, update::platform()).await?;
                        println!(
                            "downloaded {} (sha256 {})",
                            downloaded.path.display(),
                            downloaded.sha256
                        );
                        update::launch_installer(&downloaded.path)?;
                        println!("installer launched");
                    }
                }
            },
            UpdateAction::SetSource { name } => {
                let allowed = ["github", "vps", "s3"];
                if !allowed.contains(&name.as_str()) {
                    return Err(finance_core::config::ConfigError::InvalidValue {
                        key: "update.sources".to_string(),
                        value: name,
                    }
                    .into());
                }
                let mut sources: Vec<String> = config
                    .update
                    .sources
                    .iter()
                    .filter(|source| *source != &name)
                    .cloned()
                    .collect();
                sources.insert(0, name.clone());
                config.set("update.sources", &sources.join(","))?;
                config.save(data_dir)?;
                println!("update source: {name}");
            }
        },
        Command::Doctor => {
            let report = doctor::run(&pool, &config, data_dir).await;
            print_json(&report)?;
        }
        Command::Backup { action } => match action {
            BackupAction::Create => {
                let path = backup::create(&pool, data_dir).await?;
                print_json(&serde_json::json!({"backup": path}))?;
            }
            BackupAction::Restore { .. } => unreachable!("handled by run_no_db"),
        },
        Command::Cloud { action } => match action {
            CloudAction::Add {
                provider,
                url,
                root,
                token,
            } => print_json(
                &cloud::add_config(
                    &pool,
                    &cloud::KeyringStore,
                    &provider,
                    &url,
                    &root,
                    token.as_deref(),
                )
                .await?,
            )?,
            CloudAction::List => print_json(&cloud::list_configs(&pool).await?)?,
            CloudAction::Test { id } => {
                // config уже загружен и прошёл apply_env выше по run()
                cloud::test_config(&pool, &cloud::KeyringStore, &config, &id).await?;
                println!("ok");
            }
            CloudAction::Remove { id } => {
                cloud::remove_config(&pool, &cloud::KeyringStore, &id).await?;
                println!("ok");
            }
            CloudAction::Pair { id, qr } => {
                let payload =
                    cloud::pairing::build_payload(&pool, &cloud::KeyringStore, &id).await?;
                if qr {
                    println!("{}", cloud::pairing::render_ascii(&payload)?);
                }
                print_json(&payload)?;
            }
            CloudAction::YandexToken {
                client_id,
                client_secret,
                code,
            } => {
                let code = match code {
                    Some(code) => code,
                    None => {
                        let url = cloud::oauth::yandex_authorize_url(&client_id)?;
                        eprintln!("Откройте в браузере: {url}");
                        eprintln!("Код подтверждения (7 цифр):");
                        let mut line = String::new();
                        std::io::stdin().read_line(&mut line)?;
                        line.trim().to_string()
                    }
                };
                let tokens =
                    cloud::oauth::exchange_yandex_code(&client_id, &client_secret, &code).await?;
                print_json(&serde_json::json!({
                    "token": cloud::oauth::encode_oauth_token(&tokens.access_token),
                    "expires_in": tokens.expires_in,
                    "scope": tokens.scope,
                }))?;
            }
        },
    }
    pool.close().await;
    Ok(())
}
