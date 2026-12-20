//! WebDAV-провайдер (FR-CLD-01): reqwest, Basic auth (token = "user:password")
//! или OAuth Яндекса (token = "oauth:<access_token>", заголовок `Authorization: OAuth`).

use super::{CloudError, CloudProvider, ListEntry};

pub struct WebDavProvider {
    client: reqwest::Client,
    base_url: String,
    root: String,
    user: Option<String>,
    password: Option<String>,
    oauth_token: Option<String>,
}

const PROPFIND_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:">
  <d:prop><d:resourcetype/><d:getcontentlength/></d:prop>
</d:propfind>"#;

impl WebDavProvider {
    pub fn new(url: &str, root: &str, token: Option<&str>) -> Result<Self, CloudError> {
        let (user, password, oauth_token) = match token {
            Some(value) if super::oauth::oauth_access_token(value).is_some() => {
                let access = super::oauth::oauth_access_token(value).unwrap_or("");
                super::oauth::validate_access_token(access)?;
                (None, None, Some(access.to_string()))
            }
            Some(value) if value.contains(':') => {
                let (user, password) = value.split_once(':').unwrap();
                (Some(user.to_string()), Some(password.to_string()), None)
            }
            Some(value) => (None, Some(value.to_string()), None),
            None => (None, None, None),
        };
        let root = root.trim_matches('/').to_string();
        super::validate_path(&root)?;
        Ok(Self {
            // отдельный клиент: connect-timeout 15 с, без total-timeout —
            // большие файлы не должны обрываться (major 4 ревью S2)
            client: reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(15))
                .build()
                .map_err(|e| CloudError::Secret(e.to_string()))?,
            base_url: url.trim_end_matches('/').to_string(),
            root,
            user,
            password,
            oauth_token,
        })
    }

    fn url(&self, path: &str) -> Result<String, CloudError> {
        super::validate_path(path)?;
        let mut segments: Vec<&str> = Vec::new();
        if !self.root.is_empty() {
            segments.push(self.root.trim_matches('/'));
        }
        let trimmed = path.trim_matches('/');
        if !trimmed.is_empty() {
            segments.push(trimmed);
        }
        if segments.is_empty() {
            Ok(format!("{}/", self.base_url))
        } else {
            let joined = format!("{}/{}", self.base_url, segments.join("/"));
            if path.trim_matches('/').is_empty() {
                Ok(format!("{joined}/"))
            } else {
                Ok(joined)
            }
        }
    }

    fn auth(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        // OAuth Яндекса: `Authorization: OAuth <access_token>` (WebDAV API,
        // https://www.yandex.ru/dev/yandex-360/disk/webdav/ru/concepts/quickstart).
        if let Some(token) = &self.oauth_token {
            return request.header("Authorization", format!("OAuth {token}"));
        }
        match (&self.user, &self.password) {
            (Some(user), Some(password)) => request.basic_auth(user, Some(password)),
            (None, Some(password)) => request.basic_auth("", Some(password)),
            _ => request,
        }
    }

    async fn mkdir_single(&self, path: &str) -> Result<(), CloudError> {
        let response = self
            .auth(self.client.request(
                reqwest::Method::from_bytes(b"MKCOL").unwrap(),
                self.url(path)?,
            ))
            .send()
            .await?;
        let status = response.status();
        // 405 Method Not Allowed — каталог уже существует
        if status.is_success() || status.as_u16() == 405 {
            Ok(())
        } else {
            Err(CloudError::Remote {
                status: status.as_u16(),
                message: response.text().await.unwrap_or_default(),
            })
        }
    }

    /// Тело ответа PROPFIND Depth: 1; `None` — каталог/ресурс отсутствует (404).
    async fn propfind_body(&self, request_url: &str) -> Result<Option<Vec<u8>>, CloudError> {
        let response = self
            .auth(self.client.request(
                reqwest::Method::from_bytes(b"PROPFIND").unwrap(),
                request_url.to_string(),
            ))
            .header("Depth", "1")
            .body(PROPFIND_BODY)
            .send()
            .await?;
        let status = response.status().as_u16();
        if status == 404 {
            return Ok(None);
        }
        if !(200..300).contains(&status) {
            return Err(CloudError::Remote {
                status,
                message: response.text().await.unwrap_or_default(),
            });
        }
        Ok(Some(response.bytes().await?.to_vec()))
    }
}

#[async_trait::async_trait]
impl CloudProvider for WebDavProvider {
    fn kind(&self) -> &'static str {
        "webdav"
    }

    async fn test(&self) -> Result<(), CloudError> {
        let response = self
            .auth(self.client.request(
                reqwest::Method::from_bytes(b"PROPFIND").unwrap(),
                self.url("")?,
            ))
            .header("Depth", "0")
            .body(PROPFIND_BODY)
            .send()
            .await?;
        let status = response.status().as_u16();
        match status {
            200..=299 => Ok(()),
            404 => self.mkdir_p("").await,
            _ => Err(CloudError::Remote {
                status,
                message: response.text().await.unwrap_or_default(),
            }),
        }
    }

    async fn list(&self, path: &str) -> Result<Vec<ListEntry>, CloudError> {
        let request_url = self.url(path)?;
        let Some(body) = self.propfind_body(&request_url).await? else {
            return Ok(Vec::new());
        };
        parse_multistatus(&body, &request_url)
    }

    async fn put(&self, path: &str, data: &[u8]) -> Result<(), CloudError> {
        // WebDAV PUT не создаёт родительские каталоги
        let parent = path
            .rsplit_once('/')
            .map(|(parent, _)| parent)
            .unwrap_or("");
        if !parent.is_empty() {
            self.mkdir_p(parent).await?;
        }
        let response = self
            .auth(self.client.put(self.url(path)?))
            .body(data.to_vec())
            .send()
            .await?;
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(CloudError::Remote {
                status: status.as_u16(),
                message: response.text().await.unwrap_or_default(),
            })
        }
    }

    async fn get(&self, path: &str) -> Result<Vec<u8>, CloudError> {
        let response = self.auth(self.client.get(self.url(path)?)).send().await?;
        let status = response.status();
        if status.is_success() {
            Ok(response.bytes().await?.to_vec())
        } else if status.as_u16() == 404 {
            Err(CloudError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                path.to_string(),
            )))
        } else {
            Err(CloudError::Remote {
                status: status.as_u16(),
                message: response.text().await.unwrap_or_default(),
            })
        }
    }

    async fn delete(&self, path: &str) -> Result<(), CloudError> {
        let response = self
            .auth(self.client.delete(self.url(path)?))
            .send()
            .await?;
        let status = response.status().as_u16();
        if (200..=299).contains(&status) || status == 404 {
            Ok(())
        } else {
            Err(CloudError::Remote {
                status,
                message: response.text().await.unwrap_or_default(),
            })
        }
    }

    async fn delete_empty_dir(&self, path: &str) -> Result<bool, CloudError> {
        let request_url = self.url(path)?;
        let Some(body) = self.propfind_body(&request_url).await? else {
            return Ok(false);
        };
        let (_, children) = parse_multistatus_with_count(&body, &request_url)?;
        if children > 0 {
            return Ok(false);
        }
        self.delete(path).await?;
        Ok(true)
    }

    async fn mkdir_p(&self, path: &str) -> Result<(), CloudError> {
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        if segments.is_empty() {
            // создание корневого каталога провайдера (фикс ложного успеха test при 404)
            return self.mkdir_single("").await;
        }
        let mut cumulative = String::new();
        for segment in segments {
            if cumulative.is_empty() {
                cumulative.push_str(segment);
            } else {
                cumulative.push('/');
                cumulative.push_str(segment);
            }
            self.mkdir_single(&cumulative).await?;
        }
        Ok(())
    }
}

/// Парсер WebDAV multistatus: href / resourcetype collection / getcontentlength.
fn parse_multistatus(xml: &[u8], self_url: &str) -> Result<Vec<ListEntry>, CloudError> {
    parse_multistatus_with_count(xml, self_url).map(|(entries, _)| entries)
}

/// Возвращает безопасные для листинга записи и полное число дочерних ответов
/// (включая записи с недопустимыми именами — важно для проверки пустоты каталога).
fn parse_multistatus_with_count(
    xml: &[u8],
    self_url: &str,
) -> Result<(Vec<ListEntry>, usize), CloudError> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut entries: Vec<ListEntry> = Vec::new();
    let mut child_count: usize = 0;
    let mut in_response = false;
    let mut href = String::new();
    let mut in_href = false;
    let mut is_collection = false;
    let mut in_length = false;
    let mut length: Option<u64> = None;
    let mut in_resourcetype = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let local = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                match local.as_str() {
                    "response" => {
                        in_response = true;
                        href.clear();
                        is_collection = false;
                        length = None;
                    }
                    "href" if in_response => in_href = true,
                    "resourcetype" => in_resourcetype = true,
                    "collection" if in_resourcetype => is_collection = true,
                    "getcontentlength" if in_response => in_length = true,
                    _ => {}
                }
            }
            Ok(Event::End(ref e)) => {
                let local = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                match local.as_str() {
                    "response" => {
                        if in_response && !href.is_empty() {
                            let decoded = href_path(&href);
                            let self_path = reqwest::Url::parse(self_url)
                                .map(|u| u.path().to_string())
                                .unwrap_or_else(|_| self_url.to_string());
                            let normalized = decoded.trim_matches('/');
                            let self_normalized = self_path.trim_matches('/');
                            if !normalized.is_empty() && normalized != self_normalized {
                                child_count += 1;
                                let unsafe_path = normalized.split('/').any(|segment| {
                                    segment == ".."
                                        || segment.contains('\\')
                                        || segment.contains(':')
                                });
                                if !unsafe_path {
                                    let name =
                                        normalized.rsplit('/').next().unwrap_or("").to_string();
                                    if !name.is_empty() && super::validate_entry_name(&name).is_ok()
                                    {
                                        entries.push(ListEntry {
                                            name,
                                            is_dir: decoded.ends_with('/') || is_collection,
                                            size: if is_collection { None } else { length },
                                        });
                                    }
                                }
                            }
                        }
                        in_response = false;
                    }
                    "href" => in_href = false,
                    "resourcetype" => in_resourcetype = false,
                    "getcontentlength" => in_length = false,
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) => {
                let text = e.decode().unwrap_or_default().to_string();
                if in_href {
                    href.push_str(&text);
                } else if in_length {
                    length = text.trim().parse().ok();
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(CloudError::Secret(format!("xml parse: {e}"))),
            _ => {}
        }
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((entries, child_count))
}

/// Абсолютные `href` (некоторые WebDAV-серверы) → path; затем percent-decoding.
fn href_path(href: &str) -> String {
    let trimmed = href.trim();
    let path = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        reqwest::Url::parse(trimmed)
            .map(|url| url.path().to_string())
            .unwrap_or_else(|_| trimmed.to_string())
    } else {
        trimmed.to_string()
    };
    super::percent_decode(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_joining() {
        let provider =
            WebDavProvider::new("https://disk.example/webdav/", "/Finance/", Some("u:p")).unwrap();
        assert_eq!(
            provider.url("").unwrap(),
            "https://disk.example/webdav/Finance/"
        );
        assert_eq!(
            provider.url("home-finance/inbox").unwrap(),
            "https://disk.example/webdav/Finance/home-finance/inbox"
        );
        assert_eq!(provider.user.as_deref(), Some("u"));
        assert_eq!(provider.password.as_deref(), Some("p"));
    }

    #[test]
    fn oauth_token_sends_oauth_authorization_header() {
        let provider =
            WebDavProvider::new("https://webdav.yandex.ru", "", Some("oauth:AQAAA_token")).unwrap();
        assert_eq!(provider.oauth_token.as_deref(), Some("AQAAA_token"));
        assert!(provider.user.is_none());
        assert!(provider.password.is_none());
        let request = provider
            .auth(provider.client.get("https://webdav.yandex.ru/"))
            .build()
            .unwrap();
        assert_eq!(
            request.headers().get("Authorization").unwrap(),
            "OAuth AQAAA_token"
        );

        let basic =
            WebDavProvider::new("https://disk.example/webdav", "", Some("user:pass")).unwrap();
        assert!(basic.oauth_token.is_none());
        let request = basic
            .auth(basic.client.get("https://disk.example/webdav/"))
            .build()
            .unwrap();
        assert!(request
            .headers()
            .get("Authorization")
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("Basic "));

        assert!(matches!(
            WebDavProvider::new("https://webdav.yandex.ru", "", Some("oauth:")),
            Err(CloudError::InvalidToken(_))
        ));
        assert!(matches!(
            WebDavProvider::new("https://webdav.yandex.ru", "", Some("oauth:bad token")),
            Err(CloudError::InvalidToken(_))
        ));
    }

    #[test]
    fn traversal_rejected_in_urls_and_root() {
        let provider =
            WebDavProvider::new("https://disk.example/webdav", "/Finance/", Some("u:p")).unwrap();
        for bad in ["../x", "a/../../x", "a\\b", "C:/x", "a/%2e%2e/x"] {
            assert!(
                matches!(provider.url(bad), Err(CloudError::InvalidPath(_))),
                "expected reject: {bad}"
            );
        }
        assert!(matches!(
            WebDavProvider::new("https://disk.example/webdav", "../escape", None),
            Err(CloudError::InvalidPath(_))
        ));
    }

    #[test]
    fn multistatus_handles_absolute_and_percent_encoded_hrefs() {
        let xml = br#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:">
  <d:response>
    <d:href>https://disk.example/webdav/Finance/home-finance/inbox/</d:href>
    <d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat>
  </d:response>
  <d:response>
    <d:href>https://disk.example/webdav/Finance/home-finance/inbox/%D1%84%D0%BE%D1%82%D0%BE%201.jpg</d:href>
    <d:propstat><d:prop><d:resourcetype/><d:getcontentlength>7</d:getcontentlength></d:prop></d:propstat>
  </d:response>
  <d:response>
    <d:href>/webdav/Finance/home-finance/inbox/..%2Fescape.txt</d:href>
    <d:propstat><d:prop><d:resourcetype/><d:getcontentlength>1</d:getcontentlength></d:prop></d:propstat>
  </d:response>
</d:multistatus>"#;
        let (entries, children) = parse_multistatus_with_count(
            xml,
            "https://disk.example/webdav/Finance/home-finance/inbox",
        )
        .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(
            children, 2,
            "unsafe child names still make a directory non-empty"
        );
        assert_eq!(entries[0].name, "фото 1.jpg");
        assert_eq!(entries[0].size, Some(7));
    }

    #[test]
    fn multistatus_parsing() {
        let xml = br#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:">
  <d:response>
    <d:href>/webdav/Finance/home-finance/inbox/</d:href>
    <d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat>
  </d:response>
  <d:response>
    <d:href>/webdav/Finance/home-finance/inbox/manifest.json</d:href>
    <d:propstat><d:prop><d:resourcetype/><d:getcontentlength>512</d:getcontentlength></d:prop></d:propstat>
  </d:response>
</d:multistatus>"#;
        let entries = parse_multistatus(
            xml,
            "https://disk.example/webdav/Finance/home-finance/inbox",
        )
        .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "manifest.json");
        assert!(!entries[0].is_dir);
        assert_eq!(entries[0].size, Some(512));
    }
}
