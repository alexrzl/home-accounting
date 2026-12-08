use clap::{Parser, Subcommand};
use finance_core::cli_logic::{self, InitOptions};
use finance_core::config::resolve_data_dir;
use finance_core::{accounts, categories, cloud, export, payees, rates, tags, transactions};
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
}

#[derive(Subcommand)]
enum ConfigAction {
    Get { key: String },
    Set { key: String, value: String },
}

/// Excel — Спринт 7 (DECISIONS §6); неизвестный формат clap отклоняет с exit 2.
#[derive(Clone, clap::ValueEnum)]
enum ExportFormat {
    Csv,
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
        _ => unreachable!(),
    }
    Ok(())
}

async fn run(
    data_dir: &std::path::Path,
    command: Command,
) -> Result<(), finance_core::cli_logic::CoreError> {
    if matches!(command, Command::Init { .. } | Command::Config { .. }) {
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
            let ExportFormat::Csv = format;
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
            loop {
                let report = finance_core::import::run_once(
                    &pool,
                    provider.as_ref(),
                    data_dir,
                    &config,
                    &options,
                )
                .await?;
                if headless {
                    println!("{}", serde_json::to_string(&report)?);
                } else {
                    print_json(&report)?;
                }
                if !watch {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
            }
        }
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
        },
    }
    pool.close().await;
    Ok(())
}
