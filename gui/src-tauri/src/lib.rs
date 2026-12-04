use finance_core::config::{self, Config};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, State};

struct AppState {
    data_dir: PathBuf,
    config: Mutex<Config>,
}

#[derive(Serialize)]
struct ConfigDto {
    language: String,
    theme: String,
    base_currency: String,
    first_run_done: bool,
}

impl From<&Config> for ConfigDto {
    fn from(config: &Config) -> Self {
        Self {
            language: config.general.language.clone(),
            theme: config.general.theme.clone(),
            base_currency: config.general.base_currency.clone(),
            first_run_done: config.general.first_run_done,
        }
    }
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> Result<ConfigDto, String> {
    let config = state.config.lock().map_err(|e| e.to_string())?;
    Ok(ConfigDto::from(&*config))
}

#[tauri::command]
fn set_config(key: String, value: String, state: State<'_, AppState>) -> Result<(), String> {
    finance_core::cli_logic::config_set(&state.data_dir, &key, &value)
        .map_err(|e| e.to_string())?;
    let mut config = state.config.lock().map_err(|e| e.to_string())?;
    *config = Config::load(&state.data_dir).map_err(|e| e.to_string())?;
    config.apply_env();
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = config::resolve_data_dir(None);
            let mut config = Config::load(&data_dir).unwrap_or_default();
            config.apply_env();
            tauri::async_runtime::block_on(finance_core::db::open(&data_dir))
                .map_err(|e| e.to_string())?;
            app.manage(AppState {
                data_dir,
                config: Mutex::new(config),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_config, set_config])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
