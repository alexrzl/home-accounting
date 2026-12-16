use base64::Engine as _;
use finance_core::cloud::SecretStore;
use finance_core::config::{self, Config};
use finance_core::matching::commit::{CommitInput, CommitResult};
use finance_core::matching::rules::{NewRule, RuleRow};
use finance_core::matching::{self, ReceiptDetail};
use finance_core::ocr::{self, receipts};
use finance_core::{
    accounts, backup, budgets, categories, cloud, doctor, export, import, outbox, payees, rates,
    reports, tags, transactions, update,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::io::Read;
use std::path::{Path, PathBuf};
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

#[tauri::command]
fn yandex_oauth_authorize_url(client_id: String) -> Result<String, String> {
    cloud::oauth::yandex_authorize_url(&client_id).map_err(|e| e.to_string())
}

/// Открыть ссылку в системном браузере. Разрешена только страница авторизации
/// Яндекс OAuth: команда не должна превращаться в запуск произвольного URL.
#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let url = url.trim();
    let allowed = url.starts_with("https://oauth.yandex.ru/authorize?")
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '"');
    if !allowed {
        return Err("разрешено открывать только ссылку авторизации Яндекс OAuth".to_string());
    }
    spawn_browser(url).map_err(|e| format!("не удалось открыть браузер: {e}"))
}

#[cfg(target_os = "windows")]
fn spawn_browser(url: &str) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("cmd")
        .raw_arg(format!("/C start \"\" \"{url}\""))
        .spawn()
        .map(|_| ())
}

#[cfg(target_os = "macos")]
fn spawn_browser(url: &str) -> std::io::Result<()> {
    std::process::Command::new("open")
        .arg(url)
        .spawn()
        .map(|_| ())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn spawn_browser(url: &str) -> std::io::Result<()> {
    std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .map(|_| ())
}

#[tauri::command]
async fn yandex_oauth_exchange(
    client_id: String,
    client_secret: String,
    code: String,
) -> Result<cloud::oauth::OAuthTokens, String> {
    cloud::oauth::exchange_yandex_code(&client_id, &client_secret, &code)
        .await
        .map_err(|e| e.to_string())
}

fn current_prefs(state: &State<'_, AppState>) -> Result<Config, String> {
    state
        .config
        .lock()
        .map(|config| config.clone())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn receipts_list(
    status: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<receipts::ReceiptRow>, String> {
    receipts::list(&state.pool, status.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn receipt_detail(id: String, state: State<'_, AppState>) -> Result<ReceiptDetail, String> {
    let prefs = current_prefs(&state)?;
    matching::detail(&state.pool, &prefs, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn receipt_commit(
    input: CommitInput,
    state: State<'_, AppState>,
) -> Result<CommitResult, String> {
    let prefs = current_prefs(&state)?;
    let provider = cloud::optional_provider(&state.pool, &prefs).await;
    let result = matching::commit::commit(
        &state.pool,
        &prefs,
        &state.data_dir,
        provider.as_deref(),
        &input,
    )
    .await
    .map_err(|e| e.to_string())?;
    if let Some(provider) = provider.as_ref() {
        let _ = outbox::publish_all(&state.pool, provider.as_ref()).await;
    }
    Ok(result)
}

#[tauri::command]
async fn receipt_reject(id: String, state: State<'_, AppState>) -> Result<CommitResult, String> {
    let prefs = current_prefs(&state)?;
    let provider = cloud::optional_provider(&state.pool, &prefs).await;
    let result = matching::commit::reject(
        &state.pool,
        &prefs,
        &state.data_dir,
        provider.as_deref(),
        &id,
    )
    .await
    .map_err(|e| e.to_string())?;
    if let Some(provider) = provider.as_ref() {
        let _ = outbox::publish_all(&state.pool, provider.as_ref()).await;
    }
    Ok(result)
}

#[tauri::command]
async fn receipt_link(
    id: String,
    transaction_id: String,
    state: State<'_, AppState>,
) -> Result<CommitResult, String> {
    let prefs = current_prefs(&state)?;
    let provider = cloud::optional_provider(&state.pool, &prefs).await;
    let result = matching::commit::link_existing(
        &state.pool,
        &prefs,
        &state.data_dir,
        provider.as_deref(),
        &id,
        &transaction_id,
    )
    .await
    .map_err(|e| e.to_string())?;
    if let Some(provider) = provider.as_ref() {
        let _ = outbox::publish_all(&state.pool, provider.as_ref()).await;
    }
    Ok(result)
}

/// Превью фото чека для мастера (FR-MAT-06): data-URI, лимит 12 МБ.
#[tauri::command]
async fn receipt_image(id: String, state: State<'_, AppState>) -> Result<Option<String>, String> {
    let row = receipts::get(&state.pool, &id)
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = row.image_path else {
        return Ok(None);
    };
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    if bytes.len() > 12 * 1024 * 1024 {
        return Err("receipt image is too large for preview".to_string());
    }
    let mime = if path.to_ascii_lowercase().ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    };
    Ok(Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )))
}

#[tauri::command]
async fn rules_list(state: State<'_, AppState>) -> Result<Vec<RuleRow>, String> {
    matching::rules::list(&state.pool)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn rule_add(input: NewRule, state: State<'_, AppState>) -> Result<RuleRow, String> {
    matching::rules::add(&state.pool, &input)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn rule_delete(id: String, state: State<'_, AppState>) -> Result<(), String> {
    matching::rules::delete(&state.pool, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn budgets_list(
    period: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<budgets::BudgetRow>, String> {
    budgets::list(&state.pool, period.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn budgets_overview(
    period: Option<String>,
    state: State<'_, AppState>,
) -> Result<budgets::BudgetsOverview, String> {
    let base = base_currency(&state)?;
    let period = period.unwrap_or_else(budgets::current_period);
    budgets::overview(&state.pool, &base, &period)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn budget_add(
    input: budgets::BudgetInput,
    state: State<'_, AppState>,
) -> Result<budgets::BudgetRow, String> {
    let base = base_currency(&state)?;
    budgets::add(&state.pool, &base, &input)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn budget_update(
    id: String,
    input: budgets::BudgetInput,
    state: State<'_, AppState>,
) -> Result<budgets::BudgetRow, String> {
    let base = base_currency(&state)?;
    budgets::update(&state.pool, &base, &id, &input)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn budget_delete(id: String, state: State<'_, AppState>) -> Result<(), String> {
    budgets::delete(&state.pool, &id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn reports_summary(
    filter: reports::ReportFilter,
    state: State<'_, AppState>,
) -> Result<reports::ReportSummary, String> {
    let base = base_currency(&state)?;
    reports::summary(&state.pool, &base, &filter)
        .await
        .map_err(|e| e.to_string())
}

/// Excel-экспорт: base64 от `export::transactions_xlsx` (фронтенд сам скачивает blob).
#[tauri::command]
async fn export_xlsx(
    filter: transactions::TxnFilter,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let base = base_currency(&state)?;
    let bytes = export::transactions_xlsx(&state.pool, &base, &filter)
        .await
        .map_err(|e| e.to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

#[derive(Serialize)]
struct MatchingConfigDto {
    amount_tolerance: f64,
    fuzzy_threshold: f64,
    phash_distance: u32,
    auto_commit: bool,
}

#[tauri::command]
fn matching_config(state: State<'_, AppState>) -> Result<MatchingConfigDto, String> {
    let config = state.config.lock().map_err(|e| e.to_string())?;
    let matching = &config.matching;
    Ok(MatchingConfigDto {
        amount_tolerance: matching.amount_tolerance,
        fuzzy_threshold: matching.fuzzy_threshold,
        phash_distance: matching.phash_distance,
        auto_commit: matching.auto_commit,
    })
}

#[tauri::command]
async fn import_batches(state: State<'_, AppState>) -> Result<Vec<import::ImportBatchRow>, String> {
    import::list_batches(&state.pool)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct ImportRunDto {
    report: import::ImportReport,
    ocr: Option<receipts::OcrReport>,
    ocr_error: Option<String>,
    matching: matching::MatchReport,
    outbox: Option<outbox::OutboxReport>,
    outbox_error: Option<String>,
}

#[derive(Serialize)]
struct OcrRunDto {
    report: receipts::OcrReport,
    outbox: Option<outbox::OutboxReport>,
    outbox_error: Option<String>,
}

#[tauri::command]
fn ocr_available() -> bool {
    finance_core::ocr::available()
}

#[derive(Serialize)]
struct OcrAiSettingsDto {
    enabled: bool,
    base_url: String,
    model: String,
    timeout_secs: u64,
    has_api_key: bool,
}

fn ocr_ai_settings_dto(config: &Config, secrets: &cloud::KeyringStore) -> OcrAiSettingsDto {
    OcrAiSettingsDto {
        enabled: config.ocr.ai.enabled,
        base_url: config.ocr.ai.base_url.clone(),
        model: config.ocr.ai.model.clone(),
        timeout_secs: config.ocr.ai.timeout_secs,
        has_api_key: ocr::resolve_ai_api_key(secrets).is_some(),
    }
}

#[tauri::command]
fn ocr_ai_settings(state: State<'_, AppState>) -> Result<OcrAiSettingsDto, String> {
    let config = current_prefs(&state)?;
    Ok(ocr_ai_settings_dto(&config, &state.secrets))
}

#[tauri::command]
fn ocr_ai_save(
    enabled: bool,
    base_url: String,
    model: String,
    timeout_secs: u64,
    api_key: Option<String>,
    state: State<'_, AppState>,
) -> Result<OcrAiSettingsDto, String> {
    let trimmed_url = base_url.trim().trim_end_matches('/').to_string();
    let trimmed_model = model.trim().to_string();
    if enabled && (trimmed_url.is_empty() || trimmed_model.is_empty()) {
        return Err("Для включения AI укажите Base URL и модель".to_string());
    }
    if !trimmed_url.is_empty()
        && !(trimmed_url.starts_with("https://") || trimmed_url.starts_with("http://"))
    {
        return Err("Base URL должен начинаться с http:// или https://".to_string());
    }
    if !(5..=600).contains(&timeout_secs) {
        return Err("Таймаут должен быть от 5 до 600 секунд".to_string());
    }
    for (key, value) in [
        ("ocr.ai.enabled", enabled.to_string()),
        ("ocr.ai.base_url", trimmed_url),
        ("ocr.ai.model", trimmed_model),
        ("ocr.ai.timeout_secs", timeout_secs.to_string()),
    ] {
        finance_core::cli_logic::config_set(&state.data_dir, key, &value)
            .map_err(|e| e.to_string())?;
    }
    if let Some(key) = api_key {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            state
                .secrets
                .delete(ocr::AI_API_KEY_ID)
                .map_err(|e| e.to_string())?;
        } else {
            state
                .secrets
                .put(ocr::AI_API_KEY_ID, trimmed)
                .map_err(|e| e.to_string())?;
        }
    }
    let mut config = state.config.lock().map_err(|e| e.to_string())?;
    *config = Config::load(&state.data_dir).map_err(|e| e.to_string())?;
    config.apply_env();
    Ok(ocr_ai_settings_dto(&config, &state.secrets))
}

#[tauri::command]
fn ocr_ai_clear_key(state: State<'_, AppState>) -> Result<OcrAiSettingsDto, String> {
    state
        .secrets
        .delete(ocr::AI_API_KEY_ID)
        .map_err(|e| e.to_string())?;
    let config = current_prefs(&state)?;
    Ok(ocr_ai_settings_dto(&config, &state.secrets))
}

#[tauri::command]
async fn ocr_ai_test(state: State<'_, AppState>) -> Result<String, String> {
    if !finance_core::ocr::available() {
        return Err("OCR недоступен в этой сборке (Windows-сборка с Python)".to_string());
    }
    let prefs = current_prefs(&state)?;
    let config = ocr::OcrConfig::from_prefs(&prefs);
    if config.ai.is_none() {
        return Err("AI-распознавание выключено в настройках".to_string());
    }
    ocr::test_ai_async(config).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn ocr_run(limit: Option<usize>, state: State<'_, AppState>) -> Result<OcrRunDto, String> {
    if !finance_core::ocr::available() {
        return Err("OCR недоступен в этой сборке (Windows-сборка с Python)".to_string());
    }
    let prefs = current_prefs(&state)?;
    let report = receipts::process_pending(&state.pool, &prefs, limit.unwrap_or(100))
        .await
        .map_err(|e| e.to_string())?;
    let (outbox, outbox_error) = match cloud::optional_provider(&state.pool, &prefs).await {
        Some(provider) => match outbox::publish_all(&state.pool, provider.as_ref()).await {
            Ok(report) => (Some(report), None),
            Err(error) => (None, Some(error.to_string())),
        },
        None => (None, None),
    };
    Ok(OcrRunDto {
        report,
        outbox,
        outbox_error,
    })
}

#[tauri::command]
async fn receipt_reocr(id: String, state: State<'_, AppState>) -> Result<OcrRunDto, String> {
    if !finance_core::ocr::available() {
        return Err("OCR недоступен в этой сборке (Windows-сборка с Python)".to_string());
    }
    let prefs = current_prefs(&state)?;
    let report = receipts::reprocess(&state.pool, &prefs, &id)
        .await
        .map_err(|e| e.to_string())?;
    let (outbox, outbox_error) = match cloud::optional_provider(&state.pool, &prefs).await {
        Some(provider) => match outbox::publish_all(&state.pool, provider.as_ref()).await {
            Ok(report) => (Some(report), None),
            Err(error) => (None, Some(error.to_string())),
        },
        None => (None, None),
    };
    Ok(OcrRunDto {
        report,
        outbox,
        outbox_error,
    })
}

#[tauri::command]
async fn import_run(state: State<'_, AppState>) -> Result<ImportRunDto, String> {
    let prefs = current_prefs(&state)?;
    let Some(provider) = cloud::optional_provider(&state.pool, &prefs).await else {
        return Err("облако не настроено".to_string());
    };
    let report = import::run_once(
        &state.pool,
        provider.as_ref(),
        &state.data_dir,
        &prefs,
        &import::ImportOptions::default(),
    )
    .await
    .map_err(|e| e.to_string())?;
    // OCR — до матчинга: фото должны получить recognized/needs_review.
    // Ошибка OCR (например, нет Python) не должна срывать импорт.
    let (ocr, ocr_error) = if finance_core::ocr::available() {
        match receipts::process_pending(&state.pool, &prefs, 100).await {
            Ok(report) => (Some(report), None),
            Err(error) => (None, Some(error.to_string())),
        }
    } else {
        (None, None)
    };
    let matching = matching::run_pending(
        &state.pool,
        &prefs,
        &state.data_dir,
        Some(provider.as_ref()),
        100,
    )
    .await
    .map_err(|e| e.to_string())?;
    let (outbox, outbox_error) = match outbox::publish_all(&state.pool, provider.as_ref()).await {
        Ok(report) => (Some(report), None),
        Err(error) => (None, Some(error.to_string())),
    };
    Ok(ImportRunDto {
        report,
        ocr,
        ocr_error,
        matching,
        outbox,
        outbox_error,
    })
}

#[tauri::command]
async fn import_finalize(state: State<'_, AppState>) -> Result<Vec<import::BatchReport>, String> {
    let prefs = current_prefs(&state)?;
    let Some(provider) = cloud::optional_provider(&state.pool, &prefs).await else {
        return Err("облако не настроено".to_string());
    };
    let rows = import::list_batches(&state.pool)
        .await
        .map_err(|e| e.to_string())?;
    let mut reports = Vec::new();
    for row in rows {
        if row.status != import::STATUS_COMMITTED {
            continue;
        }
        if let Some(report) = import::finalize_committed(
            &state.pool,
            provider.as_ref(),
            &state.data_dir,
            &prefs,
            &row.batch_id,
        )
        .await
        .map_err(|e| e.to_string())?
        {
            reports.push(report);
        }
    }
    // Best-effort: публикация статусов не должна валить дочистку.
    let _ = outbox::publish_all(&state.pool, provider.as_ref()).await;
    Ok(reports)
}

#[tauri::command]
async fn outbox_publish(state: State<'_, AppState>) -> Result<outbox::OutboxReport, String> {
    let prefs = current_prefs(&state)?;
    let Some(provider) = cloud::optional_provider(&state.pool, &prefs).await else {
        return Err("облако не настроено".to_string());
    };
    outbox::publish_all(&state.pool, provider.as_ref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_check(
    from_file: Option<String>,
    state: State<'_, AppState>,
) -> Result<update::UpdateInfo, String> {
    let prefs = current_prefs(&state)?;
    let client = update::UpdateClient::new(&prefs.update).map_err(|e| e.to_string())?;
    let platform = update::platform();
    let from_file = from_file.filter(|path| !path.trim().is_empty());
    match from_file {
        Some(path) => client.check_file(Path::new(&path), platform).await,
        None => client.check(platform).await,
    }
    .map_err(|e| e.to_string())
}

/// Скачивает, проверяет sha256/подпись и запускает установщик (notify-only).
/// С `from_file` запускает установщик по указанному пути без сетевых запросов.
/// Прогресс скачивания обновления для UI (событие `update-progress`).
#[derive(Clone, Serialize)]
struct UpdateProgress {
    downloaded: u64,
    total: Option<u64>,
}

#[tauri::command]
async fn update_apply(
    app: tauri::AppHandle,
    from_file: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    if let Some(raw) = from_file.filter(|path| !path.trim().is_empty()) {
        let path = PathBuf::from(raw.trim());
        if !path.is_file() {
            return Err(format!("файл установщика не найден: {}", path.display()));
        }
        update::launch_installer(&path).map_err(|e| e.to_string())?;
        return Ok(path.display().to_string());
    }
    let prefs = current_prefs(&state)?;
    let client = update::UpdateClient::new(&prefs.update).map_err(|e| e.to_string())?;
    let platform = update::platform();
    let info = client.check(platform).await.map_err(|e| e.to_string())?;
    if !info.available {
        return Err(format!(
            "обновление не требуется: текущая версия {}, в манифесте {}",
            info.current_version, info.manifest.version
        ));
    }
    let mut progress = |downloaded: u64, total: Option<u64>| {
        // UI может быть уже закрыт — ошибку отправки игнорируем.
        let _ = tauri::Emitter::emit(
            &app,
            "update-progress",
            UpdateProgress { downloaded, total },
        );
    };
    let downloaded = client
        .download_with_progress(&info.manifest, platform, &mut progress)
        .await
        .map_err(|e| e.to_string())?;
    update::launch_installer(&downloaded.path).map_err(|e| e.to_string())?;
    Ok(downloaded.path.display().to_string())
}

/// Поднимает выбранный источник первым в `update.sources` и сохраняет конфиг.
#[tauri::command]
fn update_set_source(name: String, state: State<'_, AppState>) -> Result<(), String> {
    const ALLOWED: [&str; 3] = ["github", "vps", "s3"];
    if !ALLOWED.contains(&name.as_str()) {
        return Err(format!(
            "недопустимый источник обновлений: {name} (допустимо: github, vps, s3; manual — через --from-file)"
        ));
    }
    let mut sources: Vec<String> = {
        let config = state.config.lock().map_err(|e| e.to_string())?;
        config
            .update
            .sources
            .iter()
            .filter(|source| source.as_str() != name.as_str())
            .cloned()
            .collect()
    };
    sources.insert(0, name);
    finance_core::cli_logic::config_set(&state.data_dir, "update.sources", &sources.join(","))
        .map_err(|e| e.to_string())?;
    let mut config = state.config.lock().map_err(|e| e.to_string())?;
    *config = Config::load(&state.data_dir).map_err(|e| e.to_string())?;
    config.apply_env();
    Ok(())
}

// --- Спринт 8: обновления, диагностика, бэкапы ---

/// Текущая версия приложения (без сети) — для «Настройки → Обновления» и футера.
#[tauri::command]
fn app_version() -> String {
    update::current_version().to_string()
}

#[tauri::command]
async fn doctor_run(state: State<'_, AppState>) -> Result<doctor::DoctorReport, String> {
    let prefs = current_prefs(&state)?;
    Ok(doctor::run(&state.pool, &prefs, &state.data_dir).await)
}

#[tauri::command]
async fn backup_create(state: State<'_, AppState>) -> Result<String, String> {
    let path = backup::create(&state.pool, &state.data_dir)
        .await
        .map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

const RESTORE_PENDING_FILE: &str = "restore-pending.db";

/// Проверяет заголовок SQLite и кладёт бэкап в `<data_dir>/restore-pending.db`.
/// Восстановление применится в `run()` при следующем запуске (пул уже закрыт).
fn prepare_pending_restore(data_dir: &Path, source: &Path) -> Result<PathBuf, String> {
    if !source.is_file() {
        return Err(format!("файл бэкапа не найден: {}", source.display()));
    }
    let mut header = [0u8; 16];
    let mut file = std::fs::File::open(source).map_err(|e| e.to_string())?;
    file.read_exact(&mut header)
        .map_err(|e| format!("не удалось прочитать заголовок {}: {e}", source.display()))?;
    if &header != b"SQLite format 3\0" {
        return Err(format!(
            "файл не является базой SQLite: {}",
            source.display()
        ));
    }
    std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    let pending = data_dir.join(RESTORE_PENDING_FILE);
    if source == pending.as_path() {
        return Err(format!(
            "файл уже подготовлен к восстановлению: {}",
            pending.display()
        ));
    }
    std::fs::copy(source, &pending).map_err(|e| e.to_string())?;
    Ok(pending)
}

/// Нельзя восстанавливать при открытом пуле: только готовим файл и просим перезапуск.
#[tauri::command]
fn backup_restore(path: String, state: State<'_, AppState>) -> Result<String, String> {
    let pending = prepare_pending_restore(&state.data_dir, Path::new(&path))?;
    Ok(format!(
        "Бэкап подготовлен к восстановлению: {}. Восстановление применится при следующем запуске — перезапустите приложение.",
        pending.display()
    ))
}

/// Вызывается в setup() до `db::open`: применяет отложенное восстановление.
fn apply_pending_restore(data_dir: &Path) {
    let pending = data_dir.join(RESTORE_PENDING_FILE);
    if !pending.is_file() {
        return;
    }
    match backup::restore(data_dir, &pending) {
        Ok(outcome) => {
            eprintln!(
                "finance-gui: restored database from {} (safety backup: {})",
                outcome.restored_from,
                outcome.safety_backup.as_deref().unwrap_or("none")
            );
            if let Err(error) = std::fs::remove_file(&pending) {
                eprintln!(
                    "finance-gui: failed to remove pending restore {}: {error}",
                    pending.display()
                );
            }
        }
        Err(error) => eprintln!(
            "finance-gui: pending restore from {} failed: {error}",
            pending.display()
        ),
    }
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            finance_core::ocr::configure_bundled_runtime();
            let data_dir = config::resolve_data_dir(None);
            let mut config = Config::load(&data_dir).unwrap_or_default();
            config.apply_env();
            apply_pending_restore(&data_dir);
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
            cloud_pair,
            yandex_oauth_authorize_url,
            yandex_oauth_exchange,
            open_external_url,
            receipts_list,
            receipt_detail,
            receipt_commit,
            receipt_reject,
            receipt_link,
            receipt_image,
            rules_list,
            rule_add,
            rule_delete,
            budgets_list,
            budgets_overview,
            budget_add,
            budget_update,
            budget_delete,
            reports_summary,
            export_xlsx,
            matching_config,
            import_batches,
            import_run,
            import_finalize,
            ocr_available,
            ocr_ai_settings,
            ocr_ai_save,
            ocr_ai_clear_key,
            ocr_ai_test,
            ocr_run,
            receipt_reocr,
            outbox_publish,
            update_check,
            update_apply,
            update_set_source,
            app_version,
            doctor_run,
            backup_create,
            backup_restore
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
