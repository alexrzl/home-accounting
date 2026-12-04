use clap::{Parser, Subcommand};
use finance_core::cli_logic::{self, InitOptions};
use finance_core::config::resolve_data_dir;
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
}

#[derive(Subcommand)]
enum ConfigAction {
    Get { key: String },
    Set { key: String, value: String },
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

async fn run(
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
    }
    Ok(())
}
