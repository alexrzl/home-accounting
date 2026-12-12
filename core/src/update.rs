//! Обновления (FR-UPD-01..07, контракт §7.6): манифест с mirrors, подпись
//! Ed25519 независима от хоста, pubkey вшит. Провайдеры: GitHub Releases,
//! StaticHttp (VPS), S3/MinIO, локальный файл (manual).

use crate::config::UpdateConfig;
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Публичный ключ Ed25519 для проверки подписи артефактов (hex, 32 байта).
/// Приватный ключ хранится вне репозитория (`xtask keygen`).
pub const UPDATE_PUBKEY_HEX: &str =
    "59573ff4caf30c7af0fffc1ac933b34ffa03298cdd3c04684426b1fdf0e57e89";

pub const UPDATE_MANIFEST_FILE: &str = "manifest.json";
const MAX_ARTIFACT_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Тег GitHub Release для версии (политика проекта: `vX.Y.Z`).
pub fn github_tag(version: &str) -> String {
    format!("v{}", version.trim())
}

/// URL манифеста в последнем GitHub Release: `releases/latest/download/manifest.json`.
pub fn github_manifest_url(repo: &str) -> String {
    format!(
        "https://github.com/{}/releases/latest/download/{UPDATE_MANIFEST_FILE}",
        repo.trim().trim_matches('/')
    )
}

/// Базовый URL артефактов конкретного GitHub Release (пин на тег, не `latest`).
pub fn github_release_base_url(repo: &str, version: &str) -> String {
    format!(
        "https://github.com/{}/releases/download/{}",
        repo.trim().trim_matches('/'),
        github_tag(version)
    )
}

/// Контракт 7.6 ТЗ (update manifest).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlatformArtifact {
    pub url: String,
    pub signature: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateManifest {
    pub version: String,
    pub pub_date: String,
    pub notes: String,
    pub platforms: HashMap<String, PlatformArtifact>,
    #[serde(default)]
    pub mirrors: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("update provider not implemented: {0}")]
    NotImplemented(&'static str),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("manifest parse error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("network error: {0}")]
    Network(String),
    #[error("update config error: {0}")]
    Config(String),
    #[error("no update source succeeded: {0}")]
    NoSources(String),
    #[error("unsupported platform in manifest: {0}")]
    Platform(String),
    #[error("invalid version: {0}")]
    Version(String),
    #[error("artifact checksum mismatch")]
    Checksum,
    #[error("invalid artifact signature")]
    Signature,
    #[error("artifact is too large")]
    TooLarge,
    #[error("public key is invalid")]
    Pubkey,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub manifest: UpdateManifest,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadedUpdate {
    pub version: String,
    pub path: PathBuf,
    pub sha256: String,
}

pub fn platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows-x86_64"
    } else if cfg!(target_os = "linux") {
        "linux-x86_64"
    } else if cfg!(target_os = "android") {
        "android"
    } else {
        "unsupported"
    }
}

pub fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_else(|_| Version::new(0, 0, 0))
}

#[async_trait::async_trait]
pub trait UpdateProvider {
    fn name(&self) -> &'static str;
    async fn fetch_manifest(&self) -> Result<UpdateManifest, UpdateError>;
}

async fn fetch_json(client: &reqwest::Client, url: &str) -> Result<UpdateManifest, UpdateError> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| UpdateError::Network(format!("{url}: {error}")))?;
    if !response.status().is_success() {
        return Err(UpdateError::Network(format!(
            "{url}: HTTP {}",
            response.status()
        )));
    }
    response
        .json()
        .await
        .map_err(|error| UpdateError::Network(format!("{url}: {error}")))
}

pub struct GitHubReleases {
    pub repo: String,
    pub client: reqwest::Client,
}

#[async_trait::async_trait]
impl UpdateProvider for GitHubReleases {
    fn name(&self) -> &'static str {
        "github"
    }
    async fn fetch_manifest(&self) -> Result<UpdateManifest, UpdateError> {
        if self.repo.trim().is_empty() {
            return Err(UpdateError::Config(
                "update.github.repo is not configured".to_string(),
            ));
        }
        let url = github_manifest_url(&self.repo);
        fetch_json(&self.client, &url).await
    }
}

pub struct StaticHttp {
    pub base_url: String,
    pub client: reqwest::Client,
}

#[async_trait::async_trait]
impl UpdateProvider for StaticHttp {
    fn name(&self) -> &'static str {
        "vps"
    }
    async fn fetch_manifest(&self) -> Result<UpdateManifest, UpdateError> {
        if self.base_url.trim().is_empty() {
            return Err(UpdateError::Config(
                "update.vps.base_url is not configured".to_string(),
            ));
        }
        let url = format!(
            "{}/{UPDATE_MANIFEST_FILE}",
            self.base_url.trim().trim_end_matches('/')
        );
        fetch_json(&self.client, &url).await
    }
}

pub struct S3 {
    pub endpoint: String,
    pub bucket: String,
    pub client: reqwest::Client,
}

#[async_trait::async_trait]
impl UpdateProvider for S3 {
    fn name(&self) -> &'static str {
        "s3"
    }
    async fn fetch_manifest(&self) -> Result<UpdateManifest, UpdateError> {
        if self.endpoint.trim().is_empty() || self.bucket.trim().is_empty() {
            return Err(UpdateError::Config(
                "update.s3.endpoint/bucket are not configured".to_string(),
            ));
        }
        let url = format!(
            "{}/{}/{UPDATE_MANIFEST_FILE}",
            self.endpoint.trim().trim_end_matches('/'),
            self.bucket.trim().trim_matches('/')
        );
        fetch_json(&self.client, &url).await
    }
}

pub struct LocalFile {
    pub path: PathBuf,
}

#[async_trait::async_trait]
impl UpdateProvider for LocalFile {
    fn name(&self) -> &'static str {
        "manual"
    }
    async fn fetch_manifest(&self) -> Result<UpdateManifest, UpdateError> {
        let raw = tokio::fs::read_to_string(&self.path).await?;
        Ok(serde_json::from_str(&raw)?)
    }
}

pub struct UpdateClient {
    client: reqwest::Client,
    /// Отдельный клиент для артефактов: установщик ~390 MiB не влезает в общий
    /// 30-секундный таймаут на медленном канале.
    download_client: reqwest::Client,
    config: UpdateConfig,
}

impl UpdateClient {
    pub fn new(config: &UpdateConfig) -> Result<Self, UpdateError> {
        let build = |timeout_secs: u64| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(timeout_secs))
                .connect_timeout(Duration::from_secs(10))
                .build()
                .map_err(|error| UpdateError::Network(error.to_string()))
        };
        Ok(Self {
            client: build(30)?,
            download_client: build(30 * 60)?,
            config: config.clone(),
        })
    }

    async fn fetch_source(&self, source: &str) -> Result<UpdateManifest, UpdateError> {
        match source {
            "github" => {
                GitHubReleases {
                    repo: self.config.github.repo.clone(),
                    client: self.client.clone(),
                }
                .fetch_manifest()
                .await
            }
            "vps" => {
                StaticHttp {
                    base_url: self.config.vps.base_url.clone(),
                    client: self.client.clone(),
                }
                .fetch_manifest()
                .await
            }
            "s3" => {
                S3 {
                    endpoint: self.config.s3.endpoint.clone(),
                    bucket: self.config.s3.bucket.clone(),
                    client: self.client.clone(),
                }
                .fetch_manifest()
                .await
            }
            "manual" => Err(UpdateError::Config(
                "manual source requires `update check --from-file <manifest>`".to_string(),
            )),
            other => Err(UpdateError::Config(format!(
                "unknown update source: {other}"
            ))),
        }
    }

    /// Проверить обновления по источникам в порядке `update.sources`.
    pub async fn check(&self, platform: &str) -> Result<UpdateInfo, UpdateError> {
        self.check_with(platform, &self.config.sources).await
    }

    pub async fn check_with(
        &self,
        platform: &str,
        sources: &[String],
    ) -> Result<UpdateInfo, UpdateError> {
        let current = current_version();
        let mut errors = Vec::new();
        for source in sources {
            match self.fetch_source(source).await {
                Ok(manifest) => {
                    if !manifest.platforms.contains_key(platform) {
                        errors.push(format!("{source}: no artifact for {platform}"));
                        continue;
                    }
                    let latest = parse_version(&manifest.version)?;
                    return Ok(UpdateInfo {
                        available: latest > current,
                        current_version: current.to_string(),
                        manifest,
                        source: source.clone(),
                    });
                }
                Err(error) => errors.push(format!("{source}: {error}")),
            }
        }
        Err(UpdateError::NoSources(errors.join("; ")))
    }

    pub async fn check_file(&self, path: &Path, platform: &str) -> Result<UpdateInfo, UpdateError> {
        let provider = LocalFile {
            path: path.to_path_buf(),
        };
        let manifest = provider.fetch_manifest().await?;
        if !manifest.platforms.contains_key(platform) {
            return Err(UpdateError::Platform(platform.to_string()));
        }
        let current = current_version();
        Ok(UpdateInfo {
            available: parse_version(&manifest.version)? > current,
            current_version: current.to_string(),
            manifest,
            source: "manual".to_string(),
        })
    }

    /// Скачать артефакт, проверить sha256 и Ed25519-подпись.
    pub async fn download(
        &self,
        manifest: &UpdateManifest,
        platform: &str,
    ) -> Result<DownloadedUpdate, UpdateError> {
        let artifact = manifest
            .platforms
            .get(platform)
            .ok_or_else(|| UpdateError::Platform(platform.to_string()))?;
        let candidates = artifact_candidates(artifact, &manifest.mirrors);
        let mut errors = Vec::new();
        for url in candidates {
            let bytes = match self.download_bytes(&url).await {
                Ok(bytes) => bytes,
                Err(error) => {
                    errors.push(format!("{url}: {error}"));
                    continue;
                }
            };
            if !sha256_hex(&bytes).eq_ignore_ascii_case(&artifact.sha256) {
                errors.push(format!("{url}: checksum mismatch"));
                continue;
            }
            if let Err(error) = verify_artifact(&manifest.version, &bytes, &artifact.signature) {
                errors.push(format!("{url}: {error}"));
                continue;
            }
            let path = temp_artifact_path(&manifest.version, &artifact.url);
            if let Some(parent) = path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::write(&path, &bytes).await?;
            return Ok(DownloadedUpdate {
                version: manifest.version.clone(),
                path,
                sha256: artifact.sha256.clone(),
            });
        }
        Err(UpdateError::NoSources(errors.join("; ")))
    }

    async fn download_bytes(&self, url: &str) -> Result<Vec<u8>, UpdateError> {
        let mut response = self
            .download_client
            .get(url)
            .send()
            .await
            .map_err(|error| UpdateError::Network(format!("{url}: {error}")))?;
        if !response.status().is_success() {
            return Err(UpdateError::Network(format!(
                "{url}: HTTP {}",
                response.status()
            )));
        }
        if let Some(length) = response.content_length() {
            if length > MAX_ARTIFACT_BYTES {
                return Err(UpdateError::TooLarge);
            }
        }
        let mut out = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| UpdateError::Network(format!("{url}: {error}")))?
        {
            if out.len() as u64 + chunk.len() as u64 > MAX_ARTIFACT_BYTES {
                return Err(UpdateError::TooLarge);
            }
            out.extend_from_slice(&chunk);
        }
        if out.is_empty() {
            return Err(UpdateError::Network(format!("{url}: empty response")));
        }
        Ok(out)
    }
}

/// Имя файла из URL без query/fragment (подписанные ссылки S3 несут `?X-Amz-*`).
pub fn url_file_name(url: &str) -> Option<&str> {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    path.rsplit('/').next().filter(|name| !name.is_empty())
}

/// Кандидаты URL: основной artifact.url + файлы рядом с mirrors (`.../manifest.json`).
pub fn artifact_candidates(artifact: &PlatformArtifact, mirrors: &[String]) -> Vec<String> {
    let mut candidates = vec![artifact.url.clone()];
    let file_name = url_file_name(&artifact.url).unwrap_or("artifact.bin");
    for mirror in mirrors {
        if let Some(base) = mirror
            .trim_end_matches('/')
            .strip_suffix(UPDATE_MANIFEST_FILE)
        {
            let candidate = format!("{base}{file_name}");
            if !candidates.contains(&candidate) {
                candidates.push(candidate);
            }
        }
    }
    candidates
}

pub fn parse_version(raw: &str) -> Result<Version, UpdateError> {
    let trimmed = raw.trim();
    // Политика MVP: только стабильные x.y.z (Android-парсер такой же).
    if trimmed.contains('-') || trimmed.contains('+') {
        return Err(UpdateError::Version(raw.to_string()));
    }
    Version::parse(trimmed).map_err(|_| UpdateError::Version(raw.to_string()))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hex_decode(raw: &str) -> Option<Vec<u8>> {
    let raw = raw.trim();
    if !raw.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(raw.len() / 2);
    let bytes = raw.as_bytes();
    for pair in bytes.chunks(2) {
        let text = std::str::from_utf8(pair).ok()?;
        out.push(u8::from_str_radix(text, 16).ok()?);
    }
    Some(out)
}

pub fn verifying_key(pubkey_hex: &str) -> Result<VerifyingKey, UpdateError> {
    let bytes = hex_decode(pubkey_hex).ok_or(UpdateError::Pubkey)?;
    let array: [u8; 32] = bytes.try_into().map_err(|_| UpdateError::Pubkey)?;
    VerifyingKey::from_bytes(&array).map_err(|_| UpdateError::Pubkey)
}

pub fn verify_with_key(
    bytes: &[u8],
    signature_b64: &str,
    pubkey_hex: &str,
) -> Result<(), UpdateError> {
    let key = verifying_key(pubkey_hex)?;
    let signature_bytes = base64::engine::general_purpose::STANDARD
        .decode(signature_b64.trim())
        .map_err(|_| UpdateError::Signature)?;
    let signature_array: [u8; 64] = signature_bytes
        .try_into()
        .map_err(|_| UpdateError::Signature)?;
    let signature = Signature::from_bytes(&signature_array);
    key.verify_strict(bytes, &signature)
        .map_err(|_| UpdateError::Signature)
}

pub fn verify_signature(bytes: &[u8], signature_b64: &str) -> Result<(), UpdateError> {
    verify_with_key(bytes, signature_b64, UPDATE_PUBKEY_HEX)
}

/// Подпись привязана к версии: `Ed25519(version || '\n' || artifact_bytes)`.
/// Это не даёт подменить версию в манифесте на более новую для старого
/// подписанного установщика (rollback/version spoofing).
pub fn verify_artifact(
    version: &str,
    bytes: &[u8],
    signature_b64: &str,
) -> Result<(), UpdateError> {
    let mut payload = Vec::with_capacity(version.len() + 1 + bytes.len());
    payload.extend_from_slice(version.as_bytes());
    payload.push(b'\n');
    payload.extend_from_slice(bytes);
    verify_signature(&payload, signature_b64)
}

pub fn artifact_signing_payload(version: &str, bytes: &[u8]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(version.len() + 1 + bytes.len());
    payload.extend_from_slice(version.as_bytes());
    payload.push(b'\n');
    payload.extend_from_slice(bytes);
    payload
}

fn safe_artifact_name(url: &str) -> String {
    let raw = url_file_name(url).unwrap_or_default();
    let cleaned: String = raw
        .chars()
        .filter(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
        .collect();
    let cleaned = cleaned.trim_matches('.').to_string();
    if cleaned.is_empty() || cleaned == ".." {
        "artifact.bin".to_string()
    } else {
        cleaned
    }
}

fn temp_artifact_path(version: &str, url: &str) -> PathBuf {
    let file_name = safe_artifact_name(url);
    std::env::temp_dir()
        .join(format!("finance-update-{version}-{}", uuid::Uuid::new_v4()))
        .join(file_name)
}

/// Запуск скачанного установщика (notify-only: пользователь сам подтверждает).
pub fn launch_installer(path: &Path) -> Result<(), UpdateError> {
    #[cfg(windows)]
    {
        std::process::Command::new(path).spawn()?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if path.extension().is_some_and(|ext| ext == "AppImage") {
            let mut permissions = std::fs::metadata(path)?.permissions();
            permissions.set_mode(0o755);
            std::fs::set_permissions(path, permissions)?;
        }
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "version": "1.2.0",
      "pub_date": "2026-12-04T00:00:00Z",
      "notes": "test",
      "platforms": {
        "windows-x86_64": {"url": "https://example.invalid/f.exe", "signature": "sig", "sha256": "aa"},
        "android": {"url": "https://example.invalid/f.apk", "signature": "sig", "sha256": "bb"}
      },
      "mirrors": ["https://github.com/o/r/releases/download/v1.2.0/manifest.json", "https://vps.invalid/finance/manifest.json"]
    }"#;

    #[tokio::test]
    async fn local_file_parses_contract_7_6() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("manifest.json");
        tokio::fs::write(&path, SAMPLE).await.unwrap();
        let provider = LocalFile { path };
        let manifest = provider.fetch_manifest().await.unwrap();
        assert_eq!(manifest.version, "1.2.0");
        assert_eq!(manifest.platforms.len(), 2);
        assert_eq!(manifest.mirrors.len(), 2);
        assert_eq!(manifest.platforms["windows-x86_64"].sha256, "aa");
    }

    #[test]
    fn artifact_candidates_include_mirror_siblings() {
        let artifact = PlatformArtifact {
            url: "https://github.com/o/r/releases/download/v1.2.0/finance.exe".to_string(),
            signature: "sig".to_string(),
            sha256: "aa".to_string(),
        };
        let candidates = artifact_candidates(&artifact, &sample_mirrors());
        assert_eq!(candidates[0], artifact.url);
        assert!(candidates.contains(&"https://vps.invalid/finance/finance.exe".to_string()));
        assert!(candidates
            .contains(&"https://github.com/o/r/releases/download/v1.2.0/finance.exe".to_string()));
    }

    fn sample_mirrors() -> Vec<String> {
        serde_json::from_str::<UpdateManifest>(SAMPLE)
            .unwrap()
            .mirrors
    }

    #[test]
    fn artifact_candidates_strip_query_and_fragment() {
        let artifact = PlatformArtifact {
            url: "https://s3.example/f.exe?X-Amz-Signature=abc#frag".to_string(),
            signature: "sig".to_string(),
            sha256: "aa".to_string(),
        };
        let candidates = artifact_candidates(&artifact, &sample_mirrors());
        assert_eq!(candidates[0], artifact.url);
        assert!(candidates.contains(&"https://vps.invalid/finance/f.exe".to_string()));
        assert!(candidates
            .contains(&"https://github.com/o/r/releases/download/v1.2.0/f.exe".to_string()));
        assert_eq!(safe_artifact_name(&artifact.url), "f.exe");
        assert!(safe_artifact_name("https://host/path/?token=x").eq("artifact.bin"));
    }

    #[test]
    fn manifest_without_mirrors_is_accepted() {
        let raw = r#"{
          "version": "0.8.4",
          "pub_date": "2026-12-12T00:00:00Z",
          "notes": "",
          "platforms": {
            "windows-x86_64": {"url": "https://example.invalid/f.exe", "signature": "s", "sha256": "aa"}
          }
        }"#;
        let manifest: UpdateManifest = serde_json::from_str(raw).unwrap();
        assert!(manifest.mirrors.is_empty());
        let artifact = manifest.platforms["windows-x86_64"].clone();
        assert_eq!(artifact_candidates(&artifact, &manifest.mirrors).len(), 1);
    }

    #[test]
    fn signature_verification_rejects_tampering() {
        use base64::Engine;
        use ed25519_dalek::{Signer, SigningKey};
        let seed = [7u8; 32];
        let signing = SigningKey::from_bytes(&seed);
        let pubkey = hex_encode(signing.verifying_key().as_bytes());
        let data = b"finance-artifact";
        let signature =
            base64::engine::general_purpose::STANDARD.encode(signing.sign(data).to_bytes());
        assert!(verify_with_key(data, &signature, &pubkey).is_ok());
        assert!(verify_with_key(b"tampered", &signature, &pubkey).is_err());

        let versioned = base64::engine::general_purpose::STANDARD.encode(
            signing
                .sign(&artifact_signing_payload("1.2.0", data))
                .to_bytes(),
        );
        assert!(verify_with_key(
            &artifact_signing_payload("1.2.0", data),
            &versioned,
            &pubkey
        )
        .is_ok());
        assert!(
            verify_with_key(
                &artifact_signing_payload("1.2.1", data),
                &versioned,
                &pubkey
            )
            .is_err(),
            "version must be bound to the artifact signature"
        );
    }

    #[test]
    fn github_urls_pin_tag_and_latest() {
        assert_eq!(github_tag("0.8.4"), "v0.8.4");
        assert_eq!(
            github_manifest_url("alexrzl/home-accounting"),
            "https://github.com/alexrzl/home-accounting/releases/latest/download/manifest.json"
        );
        assert_eq!(
            github_release_base_url("alexrzl/home-accounting/", "0.8.4"),
            "https://github.com/alexrzl/home-accounting/releases/download/v0.8.4"
        );
        // Манифест из последнего релиза + пин-URL артефакта дают рабочие кандидаты.
        let artifact = PlatformArtifact {
            url: format!(
                "{}/Finance_0.8.4_x64-setup.exe",
                github_release_base_url("alexrzl/home-accounting", "0.8.4")
            ),
            signature: "sig".to_string(),
            sha256: "aa".to_string(),
        };
        let candidates =
            artifact_candidates(&artifact, &[github_manifest_url("alexrzl/home-accounting")]);
        assert_eq!(candidates.len(), 2);
        assert_eq!(
            candidates[1],
            candidate_for_latest("Finance_0.8.4_x64-setup.exe")
        );
    }

    fn candidate_for_latest(file: &str) -> String {
        format!("https://github.com/alexrzl/home-accounting/releases/latest/download/{file}")
    }

    #[test]
    fn version_comparison_and_platform() {
        assert!(parse_version("0.8.0").unwrap() > parse_version("0.7.0").unwrap());
        assert!(!platform().is_empty());
    }

    fn hex_encode(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn checksum_is_hex_64() {
        let hash = sha256_hex(b"x");
        assert_eq!(hash.len(), 64);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
