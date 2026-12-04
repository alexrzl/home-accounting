use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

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
    pub mirrors: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("update provider not implemented until sprint 8: {0}")]
    NotImplemented(&'static str),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("manifest parse error: {0}")]
    Json(#[from] serde_json::Error),
}

#[async_trait::async_trait]
pub trait UpdateProvider {
    fn name(&self) -> &'static str;
    async fn fetch_manifest(&self) -> Result<UpdateManifest, UpdateError>;
}

pub struct GitHubReleases {
    pub repo: String,
}

#[async_trait::async_trait]
impl UpdateProvider for GitHubReleases {
    fn name(&self) -> &'static str {
        "github"
    }
    async fn fetch_manifest(&self) -> Result<UpdateManifest, UpdateError> {
        Err(UpdateError::NotImplemented("github"))
    }
}

pub struct StaticHttp {
    pub base_url: String,
}

#[async_trait::async_trait]
impl UpdateProvider for StaticHttp {
    fn name(&self) -> &'static str {
        "vps"
    }
    async fn fetch_manifest(&self) -> Result<UpdateManifest, UpdateError> {
        Err(UpdateError::NotImplemented("vps"))
    }
}

pub struct S3 {
    pub endpoint: String,
    pub bucket: String,
}

#[async_trait::async_trait]
impl UpdateProvider for S3 {
    fn name(&self) -> &'static str {
        "s3"
    }
    async fn fetch_manifest(&self) -> Result<UpdateManifest, UpdateError> {
        Err(UpdateError::NotImplemented("s3"))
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
        assert_eq!(
            manifest.platforms["windows-x86_64"].sha256,
            "aa".to_string()
        );
    }

    #[tokio::test]
    async fn stubs_report_not_implemented() {
        let github = GitHubReleases {
            repo: "o/r".to_string(),
        };
        assert!(matches!(
            github.fetch_manifest().await,
            Err(UpdateError::NotImplemented("github"))
        ));
        let vps = StaticHttp {
            base_url: "https://vps.invalid/".to_string(),
        };
        assert!(matches!(
            vps.fetch_manifest().await,
            Err(UpdateError::NotImplemented("vps"))
        ));
        let s3 = S3 {
            endpoint: "https://s3.invalid".to_string(),
            bucket: "finance".to_string(),
        };
        assert!(matches!(
            s3.fetch_manifest().await,
            Err(UpdateError::NotImplemented("s3"))
        ));
    }
}
