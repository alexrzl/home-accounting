//! Облачный обмен (FR-CLD-01..05): CloudProvider trait, local/WebDAV/S3,
//! конфиги в cloud_config (токены — только в секретном хранилище), E2E-политика.

use crate::config::Config;
use serde::Serialize;
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub mod crypto;
pub mod local;
pub mod oauth;
pub mod pairing;
pub mod s3;
pub mod webdav;
pub mod yandex;

use crypto::FamilyKey;

pub const PROVIDERS: [&str; 4] = ["local", "webdav", "s3", "yandex"];
/// Префикс структуры облака (ТЗ 8.1): <root>/home-finance/inbox|outbox/...
pub const CLOUD_ROOT: &str = "home-finance";

#[derive(Debug, thiserror::Error)]
pub enum CloudError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Crypto(#[from] crypto::CryptoError),
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("s3 error: {0}")]
    S3(String),
    #[error("secret store error: {0}")]
    Secret(String),
    #[error("unknown provider: {0}")]
    InvalidProvider(String),
    #[error("unknown cloud config: {0}")]
    UnknownConfig(String),
    #[error("invalid path: {0}")]
    InvalidPath(String),
    #[error("remote error {status}: {message}")]
    Remote { status: u16, message: String },
    #[error("expected ciphertext (E2E enabled), got plaintext at {0}")]
    ExpectedCiphertext(String),
    #[error("encrypted container found but E2E disabled (cloud.encrypt=false): {0}")]
    PlaintextMode(String),
    #[error("invalid cloud url/root: {0}")]
    InvalidUrl(String),
    #[error("invalid token format: {0}")]
    InvalidToken(String),
    #[error("oauth error: {0}")]
    OAuth(String),
    #[error("unexpected response: {0}")]
    Unexpected(String),
    #[error("cloud config selection: {0}")]
    ConfigSelection(String),
    #[error("missing secret for config: {0}")]
    MissingSecret(String),
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ListEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: Option<u64>,
}

#[async_trait::async_trait]
pub trait CloudProvider: Send + Sync {
    fn kind(&self) -> &'static str;
    /// Проверка доступности (FR-CLD-02 `cloud test`).
    async fn test(&self) -> Result<(), CloudError>;
    async fn list(&self, path: &str) -> Result<Vec<ListEntry>, CloudError>;
    async fn put(&self, path: &str, data: &[u8]) -> Result<(), CloudError>;
    async fn get(&self, path: &str) -> Result<Vec<u8>, CloudError>;
    async fn delete(&self, path: &str) -> Result<(), CloudError>;
    /// Удаляет каталог, только если он пуст (идемпотентно).
    /// Возвращает `true`, если каталог был удалён; `false` — если он не пуст
    /// или уже отсутствует. Провайдеры без каталогов (S3) ничего не делают.
    async fn delete_empty_dir(&self, path: &str) -> Result<bool, CloudError> {
        let _ = path;
        Ok(false)
    }
    async fn mkdir_p(&self, path: &str) -> Result<(), CloudError>;
}

/// AAD-нормализация (контракт для Android, S3/S5): схлопнуть дубли '/' и
/// убрать ведущий/ trailing '/', чтобы эквивалентные пути давали одинаковый AAD.
pub fn normalize_aad(path: &str) -> String {
    path.split('/')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// Санитизация относительного пути (hardening Спринта 4, DECISIONS §12):
/// запрещает `..`, `\`, drive-буквы/`:` и NUL, включая percent-encoded формы
/// (`%2e%2e`, `%2f`, `%5c`), чтобы провайдеры не вышли за пределы root.
pub fn validate_path(path: &str) -> Result<(), CloudError> {
    if path.contains('\0') {
        return Err(CloudError::InvalidPath(path.to_string()));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".."
            || segment.contains('\\')
            || segment.contains(':')
            || segment.chars().any(|c| c.is_control())
        {
            return Err(CloudError::InvalidPath(path.to_string()));
        }
        let decoded = percent_decode(segment);
        if decoded == ".."
            || decoded == "."
            || decoded.contains('/')
            || decoded.contains('\\')
            || decoded.contains(':')
        {
            return Err(CloudError::InvalidPath(path.to_string()));
        }
    }
    Ok(())
}

/// Имя записи каталога — ровно один безопасный сегмент пути.
pub fn validate_entry_name(name: &str) -> Result<(), CloudError> {
    if name.is_empty() || name.contains('/') || name == "." || name == ".." {
        return Err(CloudError::InvalidPath(name.to_string()));
    }
    // URL-reserved символы ломают WebDAV-путь (query/fragment/percent-escape):
    // имена генерирует Android (img_NNN.jpg / expenses.jsonl), им они не нужны.
    if name
        .chars()
        .any(|character| matches!(character, '?' | '#' | '%'))
    {
        return Err(CloudError::InvalidPath(name.to_string()));
    }
    validate_path(name)
}

fn percent_decode(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let (Some(high), Some(low)) =
                (hex_value(bytes[index + 1]), hex_value(bytes[index + 2]))
            {
                out.push(high * 16 + low);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Формат токенов по конвенции DECISIONS §10: WebDAV — `user:password`
/// (Basic) или `oauth:<access_token>` (OAuth Яндекса, заголовок `Authorization: OAuth`),
/// S3 — `access_key:secret_key` (hardening Спринта 4).
pub fn validate_token(provider: &str, token: Option<&str>) -> Result<(), CloudError> {
    if provider == "yandex" {
        // REST-провайдеру Яндекса нужен именно OAuth-токен из папки приложения.
        let value = token.filter(|value| !value.is_empty()).ok_or_else(|| {
            CloudError::InvalidToken("yandex token must be oauth:<access_token>".to_string())
        })?;
        let access = oauth::oauth_access_token(value).ok_or_else(|| {
            CloudError::InvalidToken("yandex token must be oauth:<access_token>".to_string())
        })?;
        oauth::validate_access_token(access)?;
        return Ok(());
    }
    let Some(value) = token.filter(|value| !value.is_empty()) else {
        return Ok(());
    };
    match provider {
        "webdav" => {
            if let Some(access) = oauth::oauth_access_token(value) {
                oauth::validate_access_token(access)?;
            } else if value.split_once(':').is_none() {
                return Err(CloudError::InvalidToken(
                    "webdav token must be user:password or oauth:<access_token>".to_string(),
                ));
            }
        }
        "s3" => {
            let (access, secret) = value.split_once(':').ok_or_else(|| {
                CloudError::InvalidToken("s3 token must be access_key:secret_key".to_string())
            })?;
            if access.is_empty() || secret.is_empty() {
                return Err(CloudError::InvalidToken(
                    "s3 token must be access_key:secret_key".to_string(),
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

/// Политика шифрования (решение 18.3): WebDAV/S3 всегда, local — по флагу.
pub fn encryption_enabled(provider: &str, prefs: &Config) -> bool {
    provider != "local" || prefs.cloud.encrypt
}

/// E2E-обёртка: WebDAV/S3 — всегда шифруют; local — по флагу cloud.encrypt (решение 18.3).
pub struct EncryptedProvider {
    inner: Box<dyn CloudProvider>,
    key: Option<FamilyKey>,
    enabled: bool,
}

impl EncryptedProvider {
    pub fn new(inner: Box<dyn CloudProvider>, key: Option<FamilyKey>, enabled: bool) -> Self {
        Self {
            inner,
            key,
            enabled,
        }
    }

    fn aad(path: &str) -> Vec<u8> {
        normalize_aad(path).into_bytes()
    }
}

#[async_trait::async_trait]
impl CloudProvider for EncryptedProvider {
    fn kind(&self) -> &'static str {
        self.inner.kind()
    }

    async fn test(&self) -> Result<(), CloudError> {
        self.inner.test().await
    }

    async fn list(&self, path: &str) -> Result<Vec<ListEntry>, CloudError> {
        self.inner.list(path).await
    }

    async fn put(&self, path: &str, data: &[u8]) -> Result<(), CloudError> {
        if self.enabled {
            let key = self
                .key
                .as_ref()
                .ok_or_else(|| CloudError::MissingSecret("family-key".to_string()))?;
            self.inner
                .put(path, &crypto::encrypt(key, &Self::aad(path), data)?)
                .await
        } else {
            self.inner.put(path, data).await
        }
    }

    async fn get(&self, path: &str) -> Result<Vec<u8>, CloudError> {
        let data = self.inner.get(path).await?;
        if crypto::is_container(&data) {
            let key = self
                .key
                .as_ref()
                .ok_or_else(|| CloudError::PlaintextMode(path.to_string()))?;
            Ok(crypto::decrypt(key, &Self::aad(path), &data)?)
        } else if self.enabled {
            // E2E включён: plaintext в облаке — нарушение политики или подлог
            Err(CloudError::ExpectedCiphertext(path.to_string()))
        } else {
            Ok(data)
        }
    }

    async fn delete(&self, path: &str) -> Result<(), CloudError> {
        self.inner.delete(path).await
    }

    async fn delete_empty_dir(&self, path: &str) -> Result<bool, CloudError> {
        self.inner.delete_empty_dir(path).await
    }

    async fn mkdir_p(&self, path: &str) -> Result<(), CloudError> {
        self.inner.mkdir_p(path).await
    }
}

// --- Хранилище секретов (токены провайдеров, семейный ключ) -----------------

pub trait SecretStore: Send + Sync {
    fn put(&self, key: &str, secret: &str) -> Result<(), CloudError>;
    fn get(&self, key: &str) -> Result<Option<String>, CloudError>;
    fn delete(&self, key: &str) -> Result<(), CloudError>;
}

pub const KEYRING_SERVICE: &str = "finance";
pub const FAMILY_KEY_ID: &str = "family-key";

pub struct KeyringStore;

impl SecretStore for KeyringStore {
    fn put(&self, key: &str, secret: &str) -> Result<(), CloudError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, key)
            .map_err(|e| CloudError::Secret(e.to_string()))?;
        entry
            .set_password(secret)
            .map_err(|e| CloudError::Secret(e.to_string()))
    }

    fn get(&self, key: &str) -> Result<Option<String>, CloudError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, key)
            .map_err(|e| CloudError::Secret(e.to_string()))?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(CloudError::Secret(e.to_string())),
        }
    }

    fn delete(&self, key: &str) -> Result<(), CloudError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, key)
            .map_err(|e| CloudError::Secret(e.to_string()))?;
        match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(CloudError::Secret(e.to_string())),
        }
    }
}

#[derive(Default)]
pub struct MemoryStore {
    entries: Mutex<std::collections::HashMap<String, String>>,
}

impl SecretStore for MemoryStore {
    fn put(&self, key: &str, secret: &str) -> Result<(), CloudError> {
        self.entries
            .lock()
            .map_err(|e| CloudError::Secret(e.to_string()))?
            .insert(key.to_string(), secret.to_string());
        Ok(())
    }

    fn get(&self, key: &str) -> Result<Option<String>, CloudError> {
        Ok(self
            .entries
            .lock()
            .map_err(|e| CloudError::Secret(e.to_string()))?
            .get(key)
            .cloned())
    }

    fn delete(&self, key: &str) -> Result<(), CloudError> {
        self.entries
            .lock()
            .map_err(|e| CloudError::Secret(e.to_string()))?
            .remove(key);
        Ok(())
    }
}

/// Семейный ключ E2E: хранится в секретном хранилище, создаётся один раз.
pub fn ensure_family_key(secrets: &dyn SecretStore) -> Result<FamilyKey, CloudError> {
    if let Some(encoded) = secrets.get(FAMILY_KEY_ID)? {
        return FamilyKey::from_base64(&encoded).map_err(CloudError::Crypto);
    }
    let key = FamilyKey::generate().map_err(CloudError::Crypto)?;
    secrets.put(FAMILY_KEY_ID, &key.to_base64())?;
    Ok(key)
}

// --- Конфиги провайдеров (cloud_config) -------------------------------------

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct CloudConfigRow {
    pub id: String,
    pub provider: String,
    pub url: String,
    pub root: String,
    pub token_ref: Option<String>,
}

fn validate_provider(provider: &str) -> Result<(), CloudError> {
    if PROVIDERS.contains(&provider) {
        Ok(())
    } else {
        Err(CloudError::InvalidProvider(provider.to_string()))
    }
}

/// Валидация url/root по провайдерам (major 7 ревью S2):
/// remote — только http(s), http лишь для localhost (dev MinIO/WebDAV); s3 root содержит bucket.
fn validate_config(provider: &str, url: &str, root: &str) -> Result<(), CloudError> {
    if url.trim().is_empty() {
        return Err(CloudError::InvalidUrl("url is empty".to_string()));
    }
    match provider {
        "local" => Ok(()),
        "webdav" | "s3" | "yandex" => {
            let parsed =
                reqwest::Url::parse(url).map_err(|e| CloudError::InvalidUrl(e.to_string()))?;
            match parsed.scheme() {
                "https" => {}
                "http" => {
                    let host = parsed.host_str().unwrap_or("");
                    let is_local =
                        host == "localhost" || host.starts_with("127.") || host == "[::1]";
                    if !is_local {
                        return Err(CloudError::InvalidUrl(
                            "http allowed only for localhost; use https for remote".to_string(),
                        ));
                    }
                }
                other => {
                    return Err(CloudError::InvalidUrl(format!(
                        "unsupported url scheme: {other}"
                    )))
                }
            }
            if provider == "s3" && root.trim_matches('/').is_empty() {
                return Err(CloudError::InvalidUrl(
                    "s3 root must contain bucket name".to_string(),
                ));
            }
            if provider == "yandex"
                && (parsed.scheme() != "https" || parsed.host_str() != Some("cloud-api.yandex.net"))
            {
                return Err(CloudError::InvalidUrl(
                    "yandex url must be https://cloud-api.yandex.net".to_string(),
                ));
            }
            Ok(())
        }
        other => Err(CloudError::InvalidProvider(other.to_string())),
    }
}

pub async fn add_config(
    pool: &SqlitePool,
    secrets: &dyn SecretStore,
    provider: &str,
    url: &str,
    root: &str,
    token: Option<&str>,
) -> Result<CloudConfigRow, CloudError> {
    validate_provider(provider)?;
    validate_config(provider, url, root)?;
    validate_token(provider, token)?;
    let id = uuid::Uuid::new_v4().to_string();
    let token_ref = match token {
        Some(secret) if !secret.is_empty() => {
            let reference = format!("cloud-{id}");
            secrets.put(&reference, secret)?;
            Some(reference)
        }
        _ => None,
    };
    let insert = sqlx::query(
        "INSERT INTO cloud_config (id, provider, url, root, token_ref) VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&id)
    .bind(provider)
    .bind(url)
    .bind(root)
    .bind(&token_ref)
    .execute(pool)
    .await;
    if let Err(error) = insert {
        // не оставляем осиротевший секрет, если запись конфига не удалась
        if let Some(reference) = &token_ref {
            let _ = secrets.delete(reference);
        }
        return Err(error.into());
    }
    get_config(pool, &id).await
}

pub async fn get_config(pool: &SqlitePool, id: &str) -> Result<CloudConfigRow, CloudError> {
    sqlx::query_as::<_, CloudConfigRow>(
        "SELECT id, provider, url, root, token_ref FROM cloud_config WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| CloudError::UnknownConfig(id.to_string()))
}

pub async fn list_configs(pool: &SqlitePool) -> Result<Vec<CloudConfigRow>, CloudError> {
    Ok(sqlx::query_as::<_, CloudConfigRow>(
        "SELECT id, provider, url, root, token_ref FROM cloud_config ORDER BY provider, url",
    )
    .fetch_all(pool)
    .await?)
}

pub async fn remove_config(
    pool: &SqlitePool,
    secrets: &dyn SecretStore,
    id: &str,
) -> Result<(), CloudError> {
    let config = get_config(pool, id).await?;
    sqlx::query("DELETE FROM cloud_config WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    if let Some(reference) = &config.token_ref {
        secrets.delete(reference)?;
    }
    Ok(())
}

/// Фабрика провайдеров: policy шифрования по DECISIONS §10.
pub fn build_provider(
    config: &CloudConfigRow,
    secrets: &dyn SecretStore,
    prefs: &Config,
) -> Result<Box<dyn CloudProvider>, CloudError> {
    let token = match &config.token_ref {
        Some(reference) => Some(
            secrets
                .get(reference)?
                .ok_or_else(|| CloudError::MissingSecret(reference.clone()))?,
        ),
        None => None,
    };
    let inner: Box<dyn CloudProvider> = match config.provider.as_str() {
        "local" => Box::new(local::LocalProvider::new(&config.url, &config.root)),
        "webdav" => Box::new(webdav::WebDavProvider::new(
            &config.url,
            &config.root,
            token.as_deref(),
        )?),
        "yandex" => Box::new(yandex::YandexDiskProvider::new(
            &config.url,
            &config.root,
            token.as_deref(),
        )?),
        "s3" => Box::new(s3::S3Provider::new(
            &config.url,
            &config.root,
            token.as_deref(),
        )?),
        other => return Err(CloudError::InvalidProvider(other.to_string())),
    };
    let enabled = encryption_enabled(&config.provider, prefs);
    // ключ создаётся/читается только когда шифрование реально включено (major 3 ревью S2)
    let key = if enabled {
        Some(ensure_family_key(secrets)?)
    } else {
        None
    };
    Ok(Box::new(EncryptedProvider::new(inner, key, enabled)))
}

/// Выбор облака для импорта: явный флаг > config import.cloud_id > единственный конфиг.
pub async fn resolve_import_config(
    pool: &SqlitePool,
    explicit: Option<&str>,
    configured: Option<&str>,
) -> Result<CloudConfigRow, CloudError> {
    if let Some(id) = explicit.or(configured) {
        return get_config(pool, id).await;
    }
    let mut configs = list_configs(pool).await?;
    match configs.len() {
        0 => Err(CloudError::ConfigSelection(
            "no cloud config: run `finance cloud add` first".to_string(),
        )),
        1 => Ok(configs.remove(0)),
        _ => Err(CloudError::ConfigSelection(
            "multiple cloud configs: pass --cloud <id> or set import.cloud_id".to_string(),
        )),
    }
}

/// Best-effort провайдер для матчинга/GUI: `None`, если облако не настроено
/// или секрет недоступен (батч останется `committed` и дочистится импортом).
pub async fn optional_provider(
    pool: &SqlitePool,
    prefs: &Config,
) -> Option<Box<dyn CloudProvider>> {
    let resolved = resolve_import_config(pool, None, prefs.import.cloud_id.as_deref())
        .await
        .ok()?;
    build_provider(&resolved, &KeyringStore, prefs).ok()
}

pub async fn test_config(
    pool: &SqlitePool,
    secrets: &dyn SecretStore,
    prefs: &Config,
    id: &str,
) -> Result<(), CloudError> {
    let config = get_config(pool, id).await?;
    let provider = build_provider(&config, secrets, prefs)?;
    provider.test().await?;
    provider.mkdir_p(CLOUD_ROOT).await?;
    Ok(())
}

/// Локальный корень для отладочного провайдера (используется тестами/doctor).
pub fn local_root(path: &Path) -> PathBuf {
    path.join(CLOUD_ROOT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config_row(url: &str) -> CloudConfigRow {
        CloudConfigRow {
            id: "cfg-1".to_string(),
            provider: "local".to_string(),
            url: url.to_string(),
            root: String::new(),
            token_ref: None,
        }
    }

    #[tokio::test]
    async fn local_policy_plaintext_by_default_and_encrypted_by_flag() {
        let dir = tempfile::tempdir().unwrap();
        let row = test_config_row(dir.path().to_str().unwrap());
        let secrets = MemoryStore::default();
        let mut prefs = Config::default();

        // флаг выключен: plaintext на диске
        prefs.cloud.encrypt = false;
        let provider = build_provider(&row, &secrets, &prefs).unwrap();
        provider.test().await.unwrap();
        provider
            .put("home-finance/outbox/categories.json", b"{\"a\":1}")
            .await
            .unwrap();
        let raw = tokio::fs::read(dir.path().join("home-finance/outbox/categories.json"))
            .await
            .unwrap();
        assert_eq!(raw, b"{\"a\":1}");
        assert_eq!(
            provider
                .get("home-finance/outbox/categories.json")
                .await
                .unwrap(),
            b"{\"a\":1}"
        );

        // флаг включён: на диске только шифротекст (DoD Спринта 2)
        prefs.cloud.encrypt = true;
        let provider = build_provider(&row, &secrets, &prefs).unwrap();
        provider
            .put("home-finance/outbox/rules.json", b"{\"b\":2}")
            .await
            .unwrap();
        let raw = tokio::fs::read(dir.path().join("home-finance/outbox/rules.json"))
            .await
            .unwrap();
        assert!(crypto::is_container(&raw));
        assert_ne!(raw, b"{\"b\":2}");
        assert_eq!(
            provider
                .get("home-finance/outbox/rules.json")
                .await
                .unwrap(),
            b"{\"b\":2}"
        );

        // семейный ключ стабилен между сборками провайдеров
        let k1 = ensure_family_key(&secrets).unwrap();
        let k2 = ensure_family_key(&secrets).unwrap();
        assert_eq!(k1.0, k2.0);
    }

    #[test]
    fn encryption_policy_per_provider() {
        let prefs = Config::default(); // cloud.encrypt = false
        assert!(encryption_enabled("webdav", &prefs));
        assert!(encryption_enabled("s3", &prefs));
        assert!(encryption_enabled("yandex", &prefs));
        assert!(!encryption_enabled("local", &prefs));
        let mut with_flag = Config::default();
        with_flag.cloud.encrypt = true;
        assert!(encryption_enabled("local", &with_flag));
    }

    #[test]
    fn path_validation_blocks_traversal_and_windows_escapes() {
        for ok in [
            "",
            "home-finance/inbox/dev/batch/manifest.json",
            "a/b c.jpg",
        ] {
            assert!(validate_path(ok).is_ok(), "expected ok: {ok}");
        }
        for bad in [
            "../secret",
            "a/../../b",
            "a\\b",
            "C:/x",
            "a/%2e%2e/b",
            "a/%2F/b",
            "a/%5c/b",
            "a/\0/b",
        ] {
            assert!(
                matches!(validate_path(bad), Err(CloudError::InvalidPath(_))),
                "expected rejection: {bad}"
            );
        }
        assert!(validate_entry_name("manifest.json").is_ok());
        for bad in ["", ".", "..", "a/b", "../x", "a?b", "a#b", "a%b"] {
            assert!(validate_entry_name(bad).is_err(), "expected reject: {bad}");
        }
    }

    #[test]
    fn token_format_validation() {
        assert!(validate_token("webdav", Some("user:pass")).is_ok());
        assert!(validate_token("webdav", Some("oauth:AQAAA_token")).is_ok());
        assert!(validate_token("webdav", None).is_ok());
        assert!(validate_token("webdav", Some("")).is_ok());
        for bad in ["oauth:", "oauth:bad token"] {
            assert!(
                matches!(
                    validate_token("webdav", Some(bad)),
                    Err(CloudError::InvalidToken(_))
                ),
                "expected reject: {bad}"
            );
        }
        assert!(matches!(
            validate_token("webdav", Some("bare-token")),
            Err(CloudError::InvalidToken(_))
        ));
        assert!(validate_token("s3", Some("ak:sk")).is_ok());
        assert!(validate_token("yandex", Some("oauth:AQAAA_token")).is_ok());
        for bad in [
            None,
            Some(""),
            Some("user:pass"),
            Some("oauth:"),
            Some("oauth:bad token"),
        ] {
            assert!(
                matches!(
                    validate_token("yandex", bad),
                    Err(CloudError::InvalidToken(_))
                ),
                "expected reject: {bad:?}"
            );
        }
        for bad in ["ak", "ak:", ":sk"] {
            assert!(
                matches!(
                    validate_token("s3", Some(bad)),
                    Err(CloudError::InvalidToken(_))
                ),
                "expected reject: {bad}"
            );
        }
        // local-провайдер не использует токен — формат не проверяется
        assert!(validate_token("local", Some("anything")).is_ok());
    }

    #[test]
    fn aad_normalization_is_path_shape_agnostic() {
        assert_eq!(
            normalize_aad("/home-finance//inbox/b1/"),
            "home-finance/inbox/b1"
        );
        assert_eq!(normalize_aad("a/b.txt"), normalize_aad("/a//b.txt/"));
    }

    #[tokio::test]
    async fn encrypted_wrapper_writes_containers_and_blocks_plaintext_mode_reads() {
        let dir = tempfile::tempdir().unwrap();
        let key = crypto::FamilyKey::generate().unwrap();
        let inner = Box::new(local::LocalProvider::new(dir.path().to_str().unwrap(), ""));
        let enabled = EncryptedProvider::new(
            Box::new(local::LocalProvider::new(dir.path().to_str().unwrap(), "")),
            Some(crypto::FamilyKey(key.0)),
            true,
        );
        enabled.put("inbox/b1/f.bin", b"secret").await.unwrap();
        let raw = tokio::fs::read(dir.path().join("inbox/b1/f.bin"))
            .await
            .unwrap();
        assert!(crypto::is_container(&raw));
        assert_eq!(enabled.get("inbox/b1/f.bin").await.unwrap(), b"secret");
        // эквивалентная форма пути даёт тот же AAD
        assert_eq!(enabled.get("/inbox//b1/f.bin").await.unwrap(), b"secret");

        // disabled-обёртка без ключа: контейнер прочитать нельзя (PlaintextMode)
        let disabled = EncryptedProvider::new(inner, None, false);
        assert!(matches!(
            disabled.get("inbox/b1/f.bin").await,
            Err(CloudError::PlaintextMode(_))
        ));
        // disabled пишет plaintext
        disabled.put("plain.txt", b"open").await.unwrap();
        assert_eq!(
            tokio::fs::read(dir.path().join("plain.txt")).await.unwrap(),
            b"open"
        );
    }

    #[tokio::test]
    async fn config_validation_rejects_bad_urls() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        let secrets = MemoryStore::default();
        // http для не-local запрещён (TLS-политика)
        assert!(matches!(
            add_config(
                &pool,
                &secrets,
                "webdav",
                "http://disk.example/webdav",
                "",
                None
            )
            .await,
            Err(CloudError::InvalidUrl(_))
        ));
        // http для localhost разрешён (dev MinIO/WebDAV)
        assert!(add_config(
            &pool,
            &secrets,
            "s3",
            "http://127.0.0.1:9000",
            "bucket",
            Some("ak:sk")
        )
        .await
        .is_ok());
        // s3 без bucket в root
        assert!(matches!(
            add_config(&pool, &secrets, "s3", "https://minio.example", "", None).await,
            Err(CloudError::InvalidUrl(_))
        ));
        // пустой url
        assert!(matches!(
            add_config(&pool, &secrets, "webdav", "  ", "", None).await,
            Err(CloudError::InvalidUrl(_))
        ));
        pool.close().await;
    }

    #[tokio::test]
    async fn config_crud_with_secret_lifecycle() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        let secrets = MemoryStore::default();
        let row = add_config(
            &pool,
            &secrets,
            "webdav",
            "https://disk.example/webdav",
            "",
            Some("user:pass"),
        )
        .await
        .unwrap();
        assert!(row.token_ref.is_some());
        let reference = row.token_ref.clone().unwrap();
        assert_eq!(secrets.get(&reference).unwrap().unwrap(), "user:pass");
        assert_eq!(list_configs(&pool).await.unwrap().len(), 1);
        remove_config(&pool, &secrets, &row.id).await.unwrap();
        assert!(list_configs(&pool).await.unwrap().is_empty());
        assert!(secrets.get(&reference).unwrap().is_none());
        assert!(matches!(
            add_config(&pool, &secrets, "ftp", "x", "", None).await,
            Err(CloudError::InvalidProvider(_))
        ));
        pool.close().await;
    }
}
