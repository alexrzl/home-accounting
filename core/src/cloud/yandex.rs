//! Яндекс Диск по REST API с доступом только к папке приложения (`app:/`).
//!
//! WebDAV API не принимает OAuth-токены с правом `cloud_api:disk.app_folder`
//! (отвечает 401 даже на путь папки приложения), поэтому для минимальных прав
//! используется REST API Яндекс Диска (https://cloud-api.yandex.net/v1/disk):
//!   * список/метаданные — GET /resources?path=app:/...
//!   * загрузка — GET /resources/upload?path=... (href) → PUT файла на href
//!   * скачивание — GET /resources/download?path=... (href) → GET с OAuth-токеном
//!   * создание папки — PUT /resources?path=...
//!   * удаление — DELETE /resources?path=...&permanently=true
//!
//! Токен хранится как `oauth:<access_token>` (как у WebDAV), заголовок —
//! `Authorization: OAuth <access_token>`.

use super::{oauth, CloudError, CloudProvider, ListEntry};
use serde::Deserialize;
use std::time::Duration;

/// Базовый URL REST API Яндекс Диска.
pub const DEFAULT_URL: &str = "https://cloud-api.yandex.net";

/// Сколько раз повторяем сетевую ошибку/5xx/429 (сеть до Яндекса бывает нестабильной).
const HTTP_ATTEMPTS: u32 = 5;

/// Признак «папка уже существует» при создании папки (409).
const ERROR_DIR_EXISTS: &str = "DiskPathPointsToExistentDirectoryError";
/// Признак «родительского пути нет» (409) — для загрузки файла.
const ERROR_PARENT_MISSING: &str = "DiskPathDoesntExistsError";

#[derive(Deserialize)]
struct ResourcesPage {
    #[serde(rename = "_embedded", default)]
    embedded: Option<Embedded>,
}

#[derive(Deserialize)]
struct Embedded {
    #[serde(default)]
    items: Vec<ResourceItem>,
    #[serde(default)]
    total: Option<u64>,
}

#[derive(Deserialize)]
struct ResourceItem {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    size: Option<u64>,
}

#[derive(Deserialize)]
struct LinkResponse {
    href: String,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    templated: Option<bool>,
}

#[derive(Deserialize)]
struct ApiErrorBody {
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    message: Option<String>,
}

/// Провайдер Яндекс Диска для OAuth-токена с доступом к папке приложения.
pub struct YandexDiskProvider {
    client: reqwest::Client,
    base_url: String,
    root: String,
    token: String,
}

impl YandexDiskProvider {
    pub fn new(base_url: &str, root: &str, token: Option<&str>) -> Result<Self, CloudError> {
        let token = token.ok_or_else(|| {
            CloudError::InvalidToken("yandex token must be oauth:<access_token>".to_string())
        })?;
        // Для REST-провайдера принимаем только OAuth-формат: Basic-секрет
        // здесь бессмысленен и не должен никуда отправляться.
        let access = oauth::oauth_access_token(token).ok_or_else(|| {
            CloudError::InvalidToken("yandex token must be oauth:<access_token>".to_string())
        })?;
        oauth::validate_access_token(access)?;
        let root = root.trim_matches('/').to_string();
        super::validate_path(&root)?;
        let base_url = base_url.trim_end_matches('/').to_string();
        if base_url.is_empty() {
            return Err(CloudError::InvalidUrl(
                "yandex api url is empty".to_string(),
            ));
        }
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self {
            client,
            base_url,
            root,
            token: access.to_string(),
        })
    }

    /// Путь относительно папки приложения: `<root>/<path>` без ведущих/хвостовых `/`.
    fn app_rel(&self, path: &str) -> String {
        let mut parts: Vec<&str> = Vec::new();
        for part in self.root.split('/').chain(path.split('/')) {
            if !part.is_empty() {
                parts.push(part);
            }
        }
        parts.join("/")
    }

    /// URL API с query-параметром `path=app:/<rel>`.
    fn url_for_rel(&self, endpoint: &str, rel: &str) -> Result<reqwest::Url, CloudError> {
        let mut url = reqwest::Url::parse(&format!("{}/v1/disk{endpoint}", self.base_url))
            .map_err(|e| CloudError::InvalidUrl(e.to_string()))?;
        let api_path = if rel.is_empty() {
            "app:/".to_string()
        } else {
            format!("app:/{rel}")
        };
        url.query_pairs_mut().append_pair("path", &api_path);
        Ok(url)
    }

    fn url_with_path(&self, endpoint: &str, path: &str) -> Result<reqwest::Url, CloudError> {
        super::validate_path(path)?;
        self.url_for_rel(endpoint, &self.app_rel(path))
    }

    fn auth(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        request.header("Authorization", format!("OAuth {}", self.token))
    }

    fn retry_delay(attempt: u32) -> Duration {
        Duration::from_millis(500 * (1u64 << (attempt.saturating_sub(1))).min(8))
    }

    /// Запрос с повтором при транспортной ошибке и ответах 5xx/429.
    /// Повторы безопасны: GET идемпотентен, PUT перезаписывает файл (overwrite=true),
    /// DELETE идемпотентен, создание папки повторно получает 409 «уже существует».
    async fn send_with_retry(
        &self,
        method: reqwest::Method,
        url: reqwest::Url,
        body: Option<&[u8]>,
        auth: bool,
    ) -> Result<reqwest::Response, CloudError> {
        for attempt in 1..=HTTP_ATTEMPTS {
            let mut request = self.client.request(method.clone(), url.clone());
            if auth {
                request = self.auth(request);
            }
            if let Some(data) = body {
                request = request
                    .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
                    .body(data.to_vec());
            }
            match request.send().await {
                Ok(response)
                    if attempt < HTTP_ATTEMPTS
                        && (response.status().is_server_error()
                            || response.status().as_u16() == 429) =>
                {
                    tokio::time::sleep(Self::retry_delay(attempt)).await;
                }
                Ok(response) => return Ok(response),
                Err(_) if attempt < HTTP_ATTEMPTS => {
                    tokio::time::sleep(Self::retry_delay(attempt)).await;
                }
                Err(error) => return Err(error.into()),
            }
        }
        unreachable!("send_with_retry returns from the loop")
    }

    async fn upload_href(&self, path: &str) -> Result<String, CloudError> {
        let mut url = self.url_with_path("/resources/upload", path)?;
        url.query_pairs_mut().append_pair("overwrite", "true");
        let response = self
            .send_with_retry(reqwest::Method::GET, url, None, true)
            .await?;
        let status = response.status();
        if !status.is_success() {
            return Err(remote_error(response).await);
        }
        let body = response.text().await?;
        let link: LinkResponse = parse_json(status.as_u16(), &body)?;
        link_href(link, "PUT")
    }

    async fn download_href(&self, path: &str) -> Result<String, CloudError> {
        let url = self.url_with_path("/resources/download", path)?;
        let response = self
            .send_with_retry(reqwest::Method::GET, url, None, true)
            .await?;
        let status = response.status();
        if status.as_u16() == 404 {
            return Err(CloudError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                path.to_string(),
            )));
        }
        if !status.is_success() {
            return Err(remote_error(response).await);
        }
        let body = response.text().await?;
        let link: LinkResponse = parse_json(status.as_u16(), &body)?;
        link_href(link, "GET")
    }
}

#[async_trait::async_trait]
impl CloudProvider for YandexDiskProvider {
    fn kind(&self) -> &'static str {
        "yandex"
    }

    async fn test(&self) -> Result<(), CloudError> {
        let url = self.url_with_path("/resources", "")?;
        let response = self
            .send_with_retry(reqwest::Method::GET, url, None, true)
            .await?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        if status.as_u16() == 404 {
            // Root-подпапки ещё нет — создаём её (папка приложения `app:/`
            // создаётся Яндексом автоматически при первом обращении с токеном).
            return self.mkdir_p("").await;
        }
        Err(remote_error(response).await)
    }

    async fn list(&self, path: &str) -> Result<Vec<ListEntry>, CloudError> {
        super::validate_path(path)?;
        let mut entries: Vec<ListEntry> = Vec::new();
        let mut offset: u64 = 0;
        loop {
            let mut url = self.url_with_path("/resources", path)?;
            {
                let mut pairs = url.query_pairs_mut();
                pairs.append_pair("limit", "1000");
                pairs.append_pair("offset", &offset.to_string());
                pairs.append_pair("sort", "name");
                pairs.append_pair(
                    "fields",
                    "_embedded.items.name,_embedded.items.type,_embedded.items.size,_embedded.total",
                );
            }
            let response = self
                .send_with_retry(reqwest::Method::GET, url, None, true)
                .await?;
            let status = response.status();
            if status.as_u16() == 404 {
                return Ok(Vec::new());
            }
            if !status.is_success() {
                return Err(remote_error(response).await);
            }
            let body = response.text().await?;
            let (items, total) = parse_list_page(status.as_u16(), &body)?;
            let count = items.len();
            if count == 0 {
                break;
            }
            entries.extend(items);
            offset += count as u64;
            match total {
                Some(total) if offset >= total => break,
                _ if count < 1000 => break,
                _ => {}
            }
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    async fn put(&self, path: &str, data: &[u8]) -> Result<(), CloudError> {
        super::validate_path(path)?;
        let href = match self.upload_href(path).await {
            Ok(href) => href,
            Err(CloudError::Remote { status, message })
                if status == 404 || (status == 409 && message.contains(ERROR_PARENT_MISSING)) =>
            {
                // Родительской папки может ещё не быть: создаём уровни и пробуем снова.
                let parent = path
                    .rsplit_once('/')
                    .map(|(parent, _)| parent)
                    .unwrap_or("");
                self.mkdir_p(parent).await?;
                self.upload_href(path).await?
            }
            Err(error) => return Err(error),
        };
        // На загрузочный href OAuth-токен не отправляется (документация Яндекса).
        let href_url = reqwest::Url::parse(&href)
            .map_err(|e| CloudError::Unexpected(format!("invalid upload href: {e}")))?;
        let response = self
            .send_with_retry(reqwest::Method::PUT, href_url, Some(data), false)
            .await?;
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(remote_error(response).await)
        }
    }

    async fn get(&self, path: &str) -> Result<Vec<u8>, CloudError> {
        let href = self.download_href(path).await?;
        // Ссылку на скачивание запрашиваем с тем же OAuth-токеном.
        let href_url = reqwest::Url::parse(&href)
            .map_err(|e| CloudError::Unexpected(format!("invalid download href: {e}")))?;
        let response = self
            .send_with_retry(reqwest::Method::GET, href_url, None, true)
            .await?;
        let status = response.status();
        if status.as_u16() == 404 {
            return Err(CloudError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                path.to_string(),
            )));
        }
        if !status.is_success() {
            return Err(remote_error(response).await);
        }
        Ok(response.bytes().await?.to_vec())
    }

    async fn delete(&self, path: &str) -> Result<(), CloudError> {
        super::validate_path(path)?;
        let mut url = self.url_with_path("/resources", path)?;
        url.query_pairs_mut().append_pair("permanently", "true");
        let response = self
            .send_with_retry(reqwest::Method::DELETE, url, None, true)
            .await?;
        let status = response.status().as_u16();
        if (200..=299).contains(&status) || status == 404 {
            Ok(())
        } else {
            Err(remote_error(response).await)
        }
    }

    async fn delete_empty_dir(&self, path: &str) -> Result<bool, CloudError> {
        super::validate_path(path)?;
        // Проверяем пустоту по сырому `_embedded.total` (list() отфильтровывает
        // недопустимые имена, поэтому по его длине нельзя безопасно судить о пустоте).
        let mut url = self.url_with_path("/resources", path)?;
        url.query_pairs_mut().append_pair("limit", "1");
        let response = self
            .send_with_retry(reqwest::Method::GET, url, None, true)
            .await?;
        let status = response.status();
        if status.as_u16() == 404 {
            return Ok(false);
        }
        if !status.is_success() {
            return Err(remote_error(response).await);
        }
        let body = response.text().await?;
        let page: ResourcesPage = parse_json(status.as_u16(), &body)?;
        let Some(embedded) = page.embedded else {
            return Ok(false);
        };
        let child_count = embedded.total.unwrap_or(embedded.items.len() as u64);
        if child_count > 0 {
            return Ok(false);
        }
        self.delete(path).await?;
        Ok(true)
    }

    async fn mkdir_p(&self, path: &str) -> Result<(), CloudError> {
        super::validate_path(path)?;
        let mut segments: Vec<&str> = Vec::new();
        for part in self.root.split('/').chain(path.split('/')) {
            if !part.is_empty() {
                segments.push(part);
            }
        }
        // `app:/` (пустой путь без root) существует всегда.
        if segments.is_empty() {
            return Ok(());
        }
        let mut cumulative = String::new();
        for segment in segments {
            if !cumulative.is_empty() {
                cumulative.push('/');
            }
            cumulative.push_str(segment);
            let url = self.url_for_rel("/resources", &cumulative)?;
            let response = self
                .send_with_retry(reqwest::Method::PUT, url, Some(&[]), true)
                .await?;
            let status = response.status();
            if status.is_success() {
                continue;
            }
            if status.as_u16() == 409 {
                let body = response.text().await.unwrap_or_default();
                if error_code(&body).as_deref() == Some(ERROR_DIR_EXISTS) {
                    continue;
                }
                return Err(remote_from_body(409, &body));
            }
            return Err(remote_error(response).await);
        }
        Ok(())
    }
}

fn parse_json<T: serde::de::DeserializeOwned>(status: u16, body: &str) -> Result<T, CloudError> {
    serde_json::from_str(body)
        .map_err(|e| CloudError::Unexpected(format!("invalid json (HTTP {status}): {e}")))
}

/// Список и общее количество из ответа `GET /resources` (страница до 1000 элементов).
fn parse_list_page(status: u16, body: &str) -> Result<(Vec<ListEntry>, Option<u64>), CloudError> {
    let page: ResourcesPage = parse_json(status, body)?;
    let Some(embedded) = page.embedded else {
        return Ok((Vec::new(), None));
    };
    let total = embedded.total;
    let mut entries = Vec::new();
    for item in embedded.items {
        // Имена из облака проходят ту же проверку, что и в WebDAV-провайдере.
        if super::validate_entry_name(&item.name).is_err() {
            continue;
        }
        let is_dir = item.kind == "dir";
        entries.push(ListEntry {
            name: item.name,
            is_dir,
            size: if is_dir { None } else { item.size },
        });
    }
    Ok((entries, total))
}

/// Проверка ссылки upload/download и возврат href.
fn link_href(link: LinkResponse, expected_method: &str) -> Result<String, CloudError> {
    if link.templated == Some(true) {
        return Err(CloudError::Unexpected(
            "templated upload/download link is not supported".to_string(),
        ));
    }
    if let Some(method) = &link.method {
        if !method.eq_ignore_ascii_case(expected_method) {
            return Err(CloudError::Unexpected(format!(
                "unexpected link method: {method} (expected {expected_method})"
            )));
        }
    }
    Ok(link.href)
}

fn error_code(body: &str) -> Option<String> {
    serde_json::from_str::<ApiErrorBody>(body)
        .ok()
        .and_then(|parsed| parsed.error)
}

fn remote_from_body(status: u16, body: &str) -> CloudError {
    if let Ok(parsed) = serde_json::from_str::<ApiErrorBody>(body) {
        let code = parsed.error.unwrap_or_default();
        let description = parsed.description.or(parsed.message).unwrap_or_default();
        let message = match (code.is_empty(), description.is_empty()) {
            (false, false) => format!("{code}: {description}"),
            (false, true) => code,
            (true, false) => description,
            (true, true) => String::new(),
        };
        return CloudError::Remote { status, message };
    }
    CloudError::Remote {
        status,
        message: body.chars().take(300).collect(),
    }
}

async fn remote_error(response: reqwest::Response) -> CloudError {
    let status = response.status().as_u16();
    let body = response.text().await.unwrap_or_default();
    remote_from_body(status, &body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    fn provider() -> YandexDiskProvider {
        YandexDiskProvider::new(DEFAULT_URL, "", Some("oauth:AQAAA_token")).unwrap()
    }

    #[test]
    fn app_rel_joins_root_and_path() {
        let bare = provider();
        assert_eq!(bare.app_rel(""), "");
        assert_eq!(bare.app_rel("home-finance/inbox"), "home-finance/inbox");
        assert_eq!(bare.app_rel("/home-finance//inbox/"), "home-finance/inbox");

        let rooted =
            YandexDiskProvider::new(DEFAULT_URL, "/sub/dir/", Some("oauth:AQAAA_token")).unwrap();
        assert_eq!(rooted.app_rel("home-finance"), "sub/dir/home-finance");
        assert_eq!(rooted.app_rel(""), "sub/dir");
    }

    #[test]
    fn url_uses_app_folder_path() {
        let bare = provider();
        let url = bare
            .url_with_path("/resources", "home-finance/inbox")
            .unwrap();
        assert_eq!(
            url.as_str(),
            "https://cloud-api.yandex.net/v1/disk/resources?path=app%3A%2Fhome-finance%2Finbox"
        );
        let root_url = bare.url_with_path("/resources", "").unwrap();
        assert_eq!(
            root_url.as_str(),
            "https://cloud-api.yandex.net/v1/disk/resources?path=app%3A%2F"
        );
    }

    #[test]
    fn oauth_token_is_required_and_basic_is_rejected() {
        assert!(YandexDiskProvider::new(DEFAULT_URL, "", None).is_err());
        assert!(YandexDiskProvider::new(DEFAULT_URL, "", Some("user:pass")).is_err());
        assert!(YandexDiskProvider::new(DEFAULT_URL, "", Some("oauth:")).is_err());
        assert!(YandexDiskProvider::new(DEFAULT_URL, "", Some("oauth:bad token")).is_err());
    }

    #[test]
    fn list_page_parses_items_and_filters_unsafe_names() {
        let body = r#"{
          "_embedded": {
            "total": 3,
            "items": [
              {"name": "inbox", "type": "dir"},
              {"name": "manifest.json", "type": "file", "size": 512},
              {"name": "../escape", "type": "file", "size": 1}
            ]
          }
        }"#;
        let (entries, total) = parse_list_page(200, body).unwrap();
        assert_eq!(total, Some(3));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "inbox");
        assert!(entries[0].is_dir);
        assert_eq!(entries[0].size, None);
        assert_eq!(entries[1].name, "manifest.json");
        assert!(!entries[1].is_dir);
        assert_eq!(entries[1].size, Some(512));
    }

    #[test]
    fn list_page_handles_missing_embedded() {
        let (entries, total) = parse_list_page(200, "{}").unwrap();
        assert!(entries.is_empty());
        assert_eq!(total, None);
        assert!(matches!(
            parse_list_page(200, "not json"),
            Err(CloudError::Unexpected(_))
        ));
    }

    #[test]
    fn link_validation_rejects_templated_and_wrong_method() {
        let ok = LinkResponse {
            href: "https://upload.example/x".to_string(),
            method: Some("PUT".to_string()),
            templated: Some(false),
        };
        assert_eq!(link_href(ok, "PUT").unwrap(), "https://upload.example/x");
        let wrong = LinkResponse {
            href: "x".to_string(),
            method: Some("GET".to_string()),
            templated: None,
        };
        assert!(matches!(
            link_href(wrong, "PUT"),
            Err(CloudError::Unexpected(_))
        ));
        let templated = LinkResponse {
            href: "x".to_string(),
            method: None,
            templated: Some(true),
        };
        assert!(matches!(
            link_href(templated, "PUT"),
            Err(CloudError::Unexpected(_))
        ));
    }

    #[test]
    fn api_error_body_is_mapped() {
        let error = remote_from_body(
            409,
            r#"{"error":"DiskPathDoesntExistsError","description":"Parent not found"}"#,
        );
        let message = error.to_string();
        assert!(message.contains("409"), "{message}");
        assert!(message.contains("DiskPathDoesntExistsError"), "{message}");
        assert!(message.contains("Parent not found"), "{message}");
        assert_eq!(
            error_code(r#"{"error":"DiskPathPointsToExistentDirectoryError"}"#).as_deref(),
            Some(ERROR_DIR_EXISTS)
        );
        assert_eq!(error_code("plain text"), None);
    }

    /// Мини-сервер: первые `failures` ответов — 503, затем 200.
    struct FlakyApiServer {
        addr: std::net::SocketAddr,
        requests: Arc<AtomicUsize>,
        stop: Arc<AtomicBool>,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl FlakyApiServer {
        fn spawn(failures: usize) -> Self {
            Self::spawn_with_total(failures, 0)
        }

        fn spawn_with_total(failures: usize, total: u64) -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let requests = Arc::new(AtomicUsize::new(0));
            let stop = Arc::new(AtomicBool::new(false));
            let thread_requests = requests.clone();
            let thread_stop = stop.clone();
            let handle = std::thread::spawn(move || {
                use std::io::{Read, Write};
                while !thread_stop.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let count = thread_requests.fetch_add(1, Ordering::SeqCst) + 1;
                            stream.set_nonblocking(false).unwrap();
                            stream
                                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                                .unwrap();
                            let mut buffer = [0u8; 2048];
                            let _ = stream.read(&mut buffer);
                            let (status, body) = if count <= failures {
                                ("503 Service Unavailable".to_string(), String::new())
                            } else {
                                (
                                    "200 OK".to_string(),
                                    format!(r#"{{"_embedded":{{"total":{total},"items":[]}}}}"#),
                                )
                            };
                            let response = format!(
                                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                body.len()
                            );
                            let _ = stream.write_all(response.as_bytes());
                            let _ = stream.flush();
                            std::thread::sleep(std::time::Duration::from_millis(20));
                            let _ = stream.shutdown(std::net::Shutdown::Write);
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(std::time::Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                addr,
                requests,
                stop,
                handle: Some(handle),
            }
        }
    }

    impl Drop for FlakyApiServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    #[tokio::test]
    async fn retries_transient_5xx_until_success() {
        let server = FlakyApiServer::spawn(2);
        let provider = YandexDiskProvider::new(
            &format!("http://{}", server.addr),
            "",
            Some("oauth:test_token"),
        )
        .unwrap();
        provider.test().await.unwrap();
        assert_eq!(server.requests.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn delete_empty_dir_checks_children_before_delete() {
        let empty = FlakyApiServer::spawn_with_total(0, 0);
        let provider = YandexDiskProvider::new(
            &format!("http://{}", empty.addr),
            "",
            Some("oauth:test_token"),
        )
        .unwrap();
        assert!(provider
            .delete_empty_dir("home-finance/inbox/dev-1/batch-empty")
            .await
            .unwrap());
        assert_eq!(
            empty.requests.load(Ordering::SeqCst),
            2,
            "GET list + DELETE"
        );

        let non_empty = FlakyApiServer::spawn_with_total(0, 1);
        let provider = YandexDiskProvider::new(
            &format!("http://{}", non_empty.addr),
            "",
            Some("oauth:test_token"),
        )
        .unwrap();
        assert!(!provider
            .delete_empty_dir("home-finance/inbox/dev-1/batch-busy")
            .await
            .unwrap());
        assert_eq!(
            non_empty.requests.load(Ordering::SeqCst),
            1,
            "non-empty dir must not be deleted"
        );
    }
}
