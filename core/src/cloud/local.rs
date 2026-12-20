//! Local-folder провайдер (отладка без сети, ТЗ 8.3).

use super::{CloudError, CloudProvider, ListEntry};
use std::path::PathBuf;

pub struct LocalProvider {
    root: PathBuf,
}

impl LocalProvider {
    pub fn new(url: &str, subroot: &str) -> Self {
        let mut root = PathBuf::from(url);
        if !subroot.is_empty() && subroot != "/" && subroot != "\\" {
            root.push(subroot.trim_start_matches(['/', '\\']));
        }
        Self { root }
    }

    fn resolve(&self, path: &str) -> Result<PathBuf, CloudError> {
        // нормализация сегментов как в normalize_aad: ведущий '/', дубли и '.' игнорируются,
        // '..' и drive-буквы (Windows) отклоняются — путь всегда относителен root
        let mut out = self.root.clone();
        for segment in path.split('/') {
            match segment {
                "" | "." => continue,
                ".." => return Err(CloudError::InvalidPath(path.to_string())),
                s => {
                    if s.contains(':') || s.contains('\\') {
                        return Err(CloudError::InvalidPath(path.to_string()));
                    }
                    out.push(s);
                }
            }
        }
        Ok(out)
    }
}

#[async_trait::async_trait]
impl CloudProvider for LocalProvider {
    fn kind(&self) -> &'static str {
        "local"
    }

    async fn test(&self) -> Result<(), CloudError> {
        tokio::fs::create_dir_all(&self.root).await?;
        Ok(())
    }

    async fn list(&self, path: &str) -> Result<Vec<ListEntry>, CloudError> {
        let dir = self.resolve(path)?;
        let mut entries = Vec::new();
        let mut read = match tokio::fs::read_dir(&dir).await {
            Ok(read) => read,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(entries),
            Err(e) => return Err(e.into()),
        };
        while let Some(entry) = read.next_entry().await? {
            let file_type = entry.file_type().await?;
            let size = if file_type.is_file() {
                entry.metadata().await.ok().map(|m| m.len())
            } else {
                None
            };
            entries.push(ListEntry {
                name: entry.file_name().to_string_lossy().to_string(),
                is_dir: file_type.is_dir(),
                size,
            });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    async fn put(&self, path: &str, data: &[u8]) -> Result<(), CloudError> {
        let target = self.resolve(path)?;
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(&target, data).await?;
        Ok(())
    }

    async fn get(&self, path: &str) -> Result<Vec<u8>, CloudError> {
        let target = self.resolve(path)?;
        Ok(tokio::fs::read(&target).await?)
    }

    async fn delete(&self, path: &str) -> Result<(), CloudError> {
        let target = self.resolve(path)?;
        match tokio::fs::remove_file(&target).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    async fn delete_empty_dir(&self, path: &str) -> Result<bool, CloudError> {
        let dir = self.resolve(path)?;
        if dir == self.root {
            // Корень провайдера не удаляем даже пустым.
            return Ok(false);
        }
        match tokio::fs::remove_dir(&dir).await {
            Ok(()) => Ok(true),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(error.into()),
        }
    }

    async fn mkdir_p(&self, path: &str) -> Result<(), CloudError> {
        let dir = self.resolve(path)?;
        tokio::fs::create_dir_all(&dir).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn put_get_delete_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let provider = LocalProvider::new(dir.path().to_str().unwrap(), "home-finance");
        provider.test().await.unwrap();
        provider
            .put("inbox/dev1/b1/manifest.json", b"{}")
            .await
            .unwrap();
        assert_eq!(
            provider.get("inbox/dev1/b1/manifest.json").await.unwrap(),
            b"{}"
        );
        let entries = provider.list("inbox/dev1/b1").await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "manifest.json");
        assert!(!entries[0].is_dir);
        provider
            .delete("inbox/dev1/b1/manifest.json")
            .await
            .unwrap();
        assert!(provider.list("inbox/dev1/b1").await.unwrap().is_empty());
        // повторное удаление идемпотентно
        provider
            .delete("inbox/dev1/b1/manifest.json")
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn delete_empty_dir_only_when_empty_and_not_root() {
        let dir = tempfile::tempdir().unwrap();
        let provider = LocalProvider::new(dir.path().to_str().unwrap(), "home-finance");
        provider.test().await.unwrap();
        provider
            .put("inbox/dev/batch/file.txt", b"x")
            .await
            .unwrap();

        assert!(!provider.delete_empty_dir("inbox/dev/batch").await.unwrap());
        provider.delete("inbox/dev/batch/file.txt").await.unwrap();
        assert!(provider.delete_empty_dir("inbox/dev/batch").await.unwrap());
        assert!(provider.delete_empty_dir("inbox/dev").await.unwrap());
        assert!(provider.delete_empty_dir("inbox").await.unwrap());
        assert!(!provider.delete_empty_dir("inbox").await.unwrap());
        assert!(!provider.delete_empty_dir("").await.unwrap());
        assert!(dir.path().join("home-finance").is_dir());
    }

    #[tokio::test]
    async fn path_traversal_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let provider = LocalProvider::new(dir.path().to_str().unwrap(), "");
        assert!(matches!(
            provider.get("../../secret.txt").await,
            Err(CloudError::InvalidPath(_))
        ));
        assert!(matches!(
            provider.put("a/../../b", b"x").await,
            Err(CloudError::InvalidPath(_))
        ));
    }
}
