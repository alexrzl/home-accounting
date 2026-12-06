use finance_core::config::{self, Config};
use finance_core::{accounts, categories, cloud, export, payees, rates, tags, transactions};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, State};

struct AppState {
    data_dir: PathBuf,
    config: Mutex<Config>,
    pool: SqlitePool,
    secrets: cloud::KeyringStore,
}

fn base_currency(state: &State<'_, AppState>) -> Result<String, String> {
    let config = state.config.lock().map_err(|e| e.to_string())?;
    Ok(config.general.base_currency.clone())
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

#[derive(Deserialize)]
struct AccountInput {
    name: String,
    kind: String,
    currency: String,
    initial_balance: f64,
}

#[derive(Deserialize)]
struct AccountUpdateInput {
    id: String,
    name: String,
    kind: String,
    currency: String,
    initial_balance: f64,
    is_archived: bool,
}

#[tauri::command]
async fn accounts_list(
    state: State<'_, AppState>,
) -> Result<Vec<accounts::AccountWithBalance>, String> {
    accounts::list_with_balances(&state.pool, true)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn account_add(
    input: AccountInput,
    state: State<'_, AppState>,
) -> Result<accounts::AccountRow, String> {
    accounts::add(
        &state.pool,
        &input.name,
        &input.kind,
        &input.currency,
        input.initial_balance,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn account_update(
    input: AccountUpdateInput,
    state: State<'_, AppState>,
) -> Result<(), String> {
    accounts::update(
        &state.pool,
        &input.id,
        &input.name,
        &input.kind,
        &input.currency,
        input.initial_balance,
        input.is_archived,
    )
    .await
    .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct CategoryInput {
    name: String,
    kind: String,
    parent_id: Option<String>,
    color: Option<String>,
}

#[derive(Deserialize)]
struct CategoryUpdateInput {
    id: String,
    name: String,
    kind: String,
    parent_id: Option<String>,
    color: Option<String>,
}

#[tauri::command]
async fn categories_list(
    state: State<'_, AppState>,
) -> Result<Vec<categories::CategoryRow>, String> {
    categories::list(&state.pool)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn category_add(
    input: CategoryInput,
    state: State<'_, AppState>,
) -> Result<categories::CategoryRow, String> {
    categories::add(
        &state.pool,
        &input.name,
        &input.kind,
        input.parent_id.as_deref(),
        input.color.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn category_update(
    input: CategoryUpdateInput,
    state: State<'_, AppState>,
) -> Result<(), String> {
    categories::update(
        &state.pool,
        &input.id,
        &input.name,
        &input.kind,
        input.parent_id.as_deref(),
        input.color.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn category_delete(id: String, state: State<'_, AppState>) -> Result<(), String> {
    categories::delete(&state.pool, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tags_list(state: State<'_, AppState>) -> Result<Vec<tags::TagRow>, String> {
    tags::list(&state.pool).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn tag_add(name: String, state: State<'_, AppState>) -> Result<tags::TagRow, String> {
    tags::add(&state.pool, &name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tag_update(
    id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<tags::TagRow, String> {
    tags::update(&state.pool, &id, &name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tag_delete(id: String, state: State<'_, AppState>) -> Result<(), String> {
    tags::delete(&state.pool, &id)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct PayeeInput {
    name: String,
    inn: Option<String>,
}

#[derive(Deserialize)]
struct PayeeUpdateInput {
    id: String,
    name: String,
    inn: Option<String>,
}

#[tauri::command]
async fn payees_list(state: State<'_, AppState>) -> Result<Vec<payees::PayeeRow>, String> {
    payees::list(&state.pool).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn payee_add(
    input: PayeeInput,
    state: State<'_, AppState>,
) -> Result<payees::PayeeRow, String> {
    payees::add(&state.pool, &input.name, input.inn.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn payee_update(input: PayeeUpdateInput, state: State<'_, AppState>) -> Result<(), String> {
    payees::update(&state.pool, &input.id, &input.name, input.inn.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn payee_delete(id: String, state: State<'_, AppState>) -> Result<(), String> {
    payees::delete(&state.pool, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn transactions_list(
    filter: transactions::TxnFilter,
    state: State<'_, AppState>,
) -> Result<Vec<transactions::TxnRow>, String> {
    transactions::list(&state.pool, &filter)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn transaction_add(
    input: transactions::NewTxn,
    state: State<'_, AppState>,
) -> Result<transactions::TxnRow, String> {
    let base = base_currency(&state)?;
    transactions::add(&state.pool, &base, &input)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn transfer_add(
    input: transactions::TransferInput,
    state: State<'_, AppState>,
) -> Result<Vec<transactions::TxnRow>, String> {
    let base = base_currency(&state)?;
    transactions::transfer(&state.pool, &base, &input)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn transaction_update(
    input: transactions::TxnUpdate,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let base = base_currency(&state)?;
    transactions::update(&state.pool, &base, &input)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn transactions_delete(ids: Vec<String>, state: State<'_, AppState>) -> Result<(), String> {
    transactions::delete(&state.pool, &ids)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn transactions_set_category(
    ids: Vec<String>,
    category_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    transactions::set_category(&state.pool, &ids, category_id.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn rates_list(
    date: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<rates::RateRow>, String> {
    let base = base_currency(&state)?;
    let date = date
        .map(|d| rates::parse_date(&d))
        .transpose()
        .map_err(|e| e.to_string())?;
    rates::list_rates(&state.pool, &base, date)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn rates_fetch(
    date: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<rates::RateRow>, String> {
    let base = base_currency(&state)?;
    let date = match date {
        Some(d) => rates::parse_date(&d).map_err(|e| e.to_string())?,
        None => rates::today(),
    };
    rates::fetch_rates(&state.pool, &base, date)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct RateInput {
    quote: String,
    date: String,
    rate: f64,
}

#[tauri::command]
async fn rate_set(input: RateInput, state: State<'_, AppState>) -> Result<(), String> {
    let base = base_currency(&state)?;
    let date = rates::parse_date(&input.date).map_err(|e| e.to_string())?;
    rates::set_rate(&state.pool, &base, &input.quote, date, input.rate)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn export_csv(
    filter: transactions::TxnFilter,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let base = base_currency(&state)?;
    export::transactions_csv(&state.pool, &base, &filter)
        .await
        .map_err(|e| e.to_string())
}

/// Семантика: текущий баланс (все транзакции), пересчитанный по курсу НА ДАТУ.
#[tauri::command]
async fn balances(
    date: Option<String>,
    state: State<'_, AppState>,
) -> Result<accounts::Balances, String> {
    let base = base_currency(&state)?;
    let date = match date {
        Some(d) => rates::parse_date(&d).map_err(|e| e.to_string())?,
        None => rates::today(),
    };
    accounts::balances(&state.pool, &base, date)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct CloudAddInput {
    provider: String,
    url: String,
    root: String,
    token: Option<String>,
}

#[derive(Serialize)]
struct PairDto {
    payload: String,
    qr_svg_base64: String,
}

#[tauri::command]
async fn cloud_list(state: State<'_, AppState>) -> Result<Vec<cloud::CloudConfigRow>, String> {
    cloud::list_configs(&state.pool)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cloud_add(
    input: CloudAddInput,
    state: State<'_, AppState>,
) -> Result<cloud::CloudConfigRow, String> {
    cloud::add_config(
        &state.pool,
        &state.secrets,
        &input.provider,
        &input.url,
        &input.root,
        input.token.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cloud_remove(id: String, state: State<'_, AppState>) -> Result<(), String> {
    cloud::remove_config(&state.pool, &state.secrets, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cloud_test(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let prefs = {
        let config = state.config.lock().map_err(|e| e.to_string())?;
        config.clone()
    };
    cloud::test_config(&state.pool, &state.secrets, &prefs, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cloud_pair(id: String, state: State<'_, AppState>) -> Result<PairDto, String> {
    let payload = cloud::pairing::build_payload(&state.pool, &state.secrets, &id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(PairDto {
        payload: cloud::pairing::payload_json(&payload).map_err(|e| e.to_string())?,
        qr_svg_base64: cloud::pairing::render_svg_base64(&payload).map_err(|e| e.to_string())?,
    })
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = config::resolve_data_dir(None);
            let mut config = Config::load(&data_dir).unwrap_or_default();
            config.apply_env();
            let pool = tauri::async_runtime::block_on(finance_core::db::open(&data_dir))
                .map_err(|e| e.to_string())?;
            tauri::async_runtime::block_on(accounts::ensure_household(
                &pool,
                &config.general.base_currency,
            ))
            .map_err(|e| e.to_string())?;
            app.manage(AppState {
                data_dir,
                config: Mutex::new(config),
                pool,
                secrets: cloud::KeyringStore,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            set_config,
            accounts_list,
            account_add,
            account_update,
            categories_list,
            category_add,
            category_update,
            category_delete,
            tags_list,
            tag_add,
            tag_update,
            tag_delete,
            payees_list,
            payee_add,
            payee_update,
            payee_delete,
            transactions_list,
            transaction_add,
            transfer_add,
            transaction_update,
            transactions_delete,
            transactions_set_category,
            rates_list,
            rates_fetch,
            rate_set,
            export_csv,
            balances,
            cloud_list,
            cloud_add,
            cloud_remove,
            cloud_test,
            cloud_pair
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
