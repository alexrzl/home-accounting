//! S3/MinIO-провайдер (FR-CLD-01) на crate rust-s3 (DECISIONS §10).
//! Конвенции: url = endpoint; root = "bucket/prefix"; token = "access_key:secret_key".

use super::{CloudError, CloudProvider, ListEntry};
use s3::bucket::Bucket;
use s3::creds::Credentials;
use s3::region::Region;

pub struct S3Provider {
    bucket: Box<Bucket>,
    prefix: String,
}

impl S3Provider {
    pub fn new(url: &str, root: &str, token: Option<&str>) -> Result<Self, CloudError> {
        let (bucket_name, prefix) = match root.split_once('/') {
            Some((bucket, prefix)) => (bucket.to_string(), prefix.trim_matches('/').to_string()),
            None => (root.trim_matches('/').to_string(), String::new()),
        };
        if bucket_name.is_empty() {
            return Err(CloudError::InvalidPath(
                "s3 root must contain bucket name".to_string(),
            ));
        }
        super::validate_path(&prefix)?;
        let (access, secret) = match token {
            Some(value) => value.split_once(':').unwrap_or((value, "")),
            None => ("", ""),
        };
        let credentials = Credentials::new(Some(access), Some(secret), None, None, None)
            .map_err(|e| CloudError::S3(e.to_string()))?;
        let region = Region::Custom {
            region: "us-east-1".to_owned(),
            endpoint: url.trim_end_matches('/').to_owned(),
        };
        // path-style обязателен для MinIO и совместим с AWS (blocker ревью S2)
        let bucket = Bucket::new(&bucket_name, region, credentials)
            .map_err(|e| CloudError::S3(e.to_string()))?
            .with_path_style();
        Ok(Self { bucket, prefix })
    }

    fn key(&self, path: &str) -> Result<String, CloudError> {
        super::validate_path(path)?;
        let trimmed = path.trim_matches('/');
        Ok(if self.prefix.is_empty() {
            trimmed.to_string()
        } else if trimmed.is_empty() {
            self.prefix.clone()
        } else {
            format!("{}/{}", self.prefix, trimmed)
        })
    }

    fn strip_prefix<'a>(&self, key: &'a str) -> &'a str {
        if self.prefix.is_empty() {
            key
        } else if key == self.prefix {
            ""
        } else {
            // граница сегмента: home-financeX не должен давать X
            key.strip_prefix(&self.prefix)
                .and_then(|rest| rest.strip_prefix('/'))
                .unwrap_or(key)
        }
    }
}

#[async_trait::async_trait]
impl CloudProvider for S3Provider {
    fn kind(&self) -> &'static str {
        "s3"
    }

    async fn test(&self) -> Result<(), CloudError> {
        self.bucket
            .list(self.key("")?, Some("/".to_string()))
            .await
            .map_err(|e| CloudError::S3(e.to_string()))?;
        Ok(())
    }

    async fn list(&self, path: &str) -> Result<Vec<ListEntry>, CloudError> {
        let trimmed = path.trim_matches('/');
        let delimiter_prefix = if trimmed.is_empty() {
            self.key("")?
        } else {
            format!("{}/", self.key(trimmed)?)
        };
        let results = self
            .bucket
            .list(delimiter_prefix, Some("/".to_string()))
            .await
            .map_err(|e| CloudError::S3(e.to_string()))?;
        let mut entries: Vec<ListEntry> = Vec::new();
        let relative_prefix = if trimmed.is_empty() {
            String::new()
        } else {
            format!("{}/", trimmed)
        };
        for result in results {
            for object in &result.contents {
                let relative = self.strip_prefix(&object.key);
                let name = relative.strip_prefix(&relative_prefix).unwrap_or(relative);
                if name.is_empty()
                    || name.contains('/')
                    || super::validate_entry_name(name).is_err()
                {
                    continue;
                }
                entries.push(ListEntry {
                    name: name.to_string(),
                    is_dir: false,
                    size: Some(object.size),
                });
            }
            for common in result.common_prefixes.iter().flatten() {
                let relative = self.strip_prefix(&common.prefix);
                let name = relative
                    .strip_prefix(&relative_prefix)
                    .unwrap_or(relative)
                    .trim_end_matches('/')
                    .to_string();
                if !name.is_empty() && super::validate_entry_name(&name).is_ok() {
                    entries.push(ListEntry {
                        name,
                        is_dir: true,
                        size: None,
                    });
                }
            }
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    async fn put(&self, path: &str, data: &[u8]) -> Result<(), CloudError> {
        let response = self
            .bucket
            .put_object(self.key(path)?, data)
            .await
            .map_err(|e| CloudError::S3(e.to_string()))?;
        let status = response.status_code();
        if (200..=299).contains(&status) {
            Ok(())
        } else {
            Err(response_error("s3 put failed", &response))
        }
    }

    async fn get(&self, path: &str) -> Result<Vec<u8>, CloudError> {
        let response = self
            .bucket
            .get_object(self.key(path)?)
            .await
            .map_err(|e| CloudError::S3(e.to_string()))?;
        match response.status_code() {
            200..=299 => Ok(response.to_vec()),
            404 => Err(CloudError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                path.to_string(),
            ))),
            _ => Err(response_error("s3 get failed", &response)),
        }
    }

    async fn delete(&self, path: &str) -> Result<(), CloudError> {
        let response = self
            .bucket
            .delete_object(self.key(path)?)
            .await
            .map_err(|e| CloudError::S3(e.to_string()))?;
        let status = response.status_code();
        if (200..=299).contains(&status) || status == 404 {
            Ok(())
        } else {
            Err(response_error("s3 delete failed", &response))
        }
    }

    /// S3 не имеет каталогов: префиксы возникают из ключей.
    async fn mkdir_p(&self, _path: &str) -> Result<(), CloudError> {
        Ok(())
    }
}

/// Диагностика ответа S3 (hardening §12): статус + тело (обрезанное), без секретов.
fn response_error(context: &str, response: &s3::request::ResponseData) -> CloudError {
    let body = String::from_utf8_lossy(response.as_slice());
    let snippet: String = body.trim().chars().take(200).collect();
    CloudError::Remote {
        status: response.status_code(),
        message: if snippet.is_empty() {
            context.to_string()
        } else {
            format!("{context}: {snippet}")
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_and_prefix_parsing() {
        let provider = S3Provider::new(
            "https://minio.local:9000/",
            "finance-bucket/home-finance",
            Some("ak:sk"),
        )
        .unwrap();
        assert_eq!(provider.bucket.name(), "finance-bucket");
        assert_eq!(provider.prefix, "home-finance");
        assert_eq!(
            provider.key("inbox/a.jpg").unwrap(),
            "home-finance/inbox/a.jpg"
        );
        assert_eq!(provider.key("").unwrap(), "home-finance");
        assert_eq!(provider.strip_prefix("home-finance/inbox"), "inbox");
        assert_eq!(provider.strip_prefix("home-finance"), "");
        assert_eq!(
            provider.strip_prefix("home-financeX/inbox"),
            "home-financeX/inbox"
        );
    }

    #[test]
    fn missing_bucket_rejected() {
        assert!(matches!(
            S3Provider::new("https://minio.local", "", Some("ak:sk")),
            Err(CloudError::InvalidPath(_))
        ));
    }

    #[test]
    fn traversal_rejected_in_prefix_and_keys() {
        assert!(matches!(
            S3Provider::new("https://minio.local", "bucket/../escape", Some("ak:sk")),
            Err(CloudError::InvalidPath(_))
        ));
        let provider =
            S3Provider::new("https://minio.local", "bucket/prefix", Some("ak:sk")).unwrap();
        for bad in ["../x", "a/../../x", "a\\b", "C:/x", "a/%2e%2e/x"] {
            assert!(
                matches!(provider.key(bad), Err(CloudError::InvalidPath(_))),
                "expected reject: {bad}"
            );
        }
    }
}
