//! OAuth-подключение Яндекс Диска (WebDAV): поток «код подтверждения»
//! (https://yandex.ru/dev/id/doc/ru/codes/screen-code).
//!
//! Приложение открывает `https://oauth.yandex.ru/authorize` с `response_type=code`
//! и Redirect URI `https://oauth.yandex.ru/verification_code`; Яндекс показывает
//! код подтверждения (обычно 7 цифр; бывает буквенно-цифровым — вводится как есть,
//! живёт 10 минут), приложение меняет его на токен POST-запросом
//! на `https://oauth.yandex.ru/token`. Client secret и refresh-токен нигде не
//! сохраняются: в секретном хранилище лежит только access token в виде
//! `oauth:<access_token>` (префикс отличает OAuth от Basic `user:password`).

use super::CloudError;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Префикс токена OAuth в строке секрета WebDAV (`oauth:<access_token>`).
pub const OAUTH_TOKEN_PREFIX: &str = "oauth:";
pub const YANDEX_AUTHORIZE_URL: &str = "https://oauth.yandex.ru/authorize";
pub const YANDEX_TOKEN_URL: &str = "https://oauth.yandex.ru/token";
pub const YANDEX_REDIRECT_URI: &str = "https://oauth.yandex.ru/verification_code";

#[derive(Clone, Serialize, Deserialize)]
pub struct OAuthTokens {
    pub access_token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
}

/// Секреты не должны попадать в логи/Debug-вывод.
impl std::fmt::Debug for OAuthTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OAuthTokens")
            .field("access_token", &"[redacted]")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "[redacted]"),
            )
            .field("expires_in", &self.expires_in)
            .field("token_type", &self.token_type)
            .field("scope", &self.scope)
            .finish()
    }
}

#[derive(Deserialize)]
struct OAuthErrorBody {
    error: String,
    #[serde(default)]
    error_description: Option<String>,
}

/// Ссылка, которую нужно открыть в браузере для получения кода подтверждения.
pub fn yandex_authorize_url(client_id: &str) -> Result<String, CloudError> {
    let client_id = client_id.trim();
    validate_client_id(client_id)?;
    let mut url = reqwest::Url::parse(YANDEX_AUTHORIZE_URL)
        .map_err(|e| CloudError::OAuth(format!("invalid authorize url: {e}")))?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", YANDEX_REDIRECT_URI);
    Ok(url.to_string())
}

fn validate_client_id(client_id: &str) -> Result<(), CloudError> {
    if client_id.is_empty() {
        return Err(CloudError::OAuth(
            "client_id is required (ClientID приложения Яндекс OAuth)".to_string(),
        ));
    }
    if !client_id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(CloudError::OAuth(
            "client_id содержит недопустимые символы".to_string(),
        ));
    }
    Ok(())
}

/// Кодирование access token в строку секрета WebDAV.
pub fn encode_oauth_token(access_token: &str) -> String {
    format!("{OAUTH_TOKEN_PREFIX}{access_token}")
}

/// Access token из строки секрета `oauth:<access_token>` (иначе `None`).
pub fn oauth_access_token(token: &str) -> Option<&str> {
    token.strip_prefix(OAUTH_TOKEN_PREFIX)
}

/// Проверка access token перед отправкой в заголовке (без пробелов/переводов строк).
pub fn validate_access_token(access_token: &str) -> Result<(), CloudError> {
    if access_token.is_empty() {
        return Err(CloudError::InvalidToken(
            "webdav oauth token must be oauth:<access_token>".to_string(),
        ));
    }
    if access_token
        .chars()
        .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(CloudError::InvalidToken(
            "webdav oauth token must not contain whitespace".to_string(),
        ));
    }
    Ok(())
}

/// Обмен кода подтверждения на OAuth-токен Яндекса.
pub async fn exchange_yandex_code(
    client_id: &str,
    client_secret: &str,
    code: &str,
) -> Result<OAuthTokens, CloudError> {
    exchange_code_at(
        YANDEX_TOKEN_URL,
        client_id.trim(),
        client_secret.trim(),
        code.trim(),
    )
    .await
}

/// Тот же обмен, но с настраиваемым URL — для тестов на локальном сервере.
async fn exchange_code_at(
    token_url: &str,
    client_id: &str,
    client_secret: &str,
    code: &str,
) -> Result<OAuthTokens, CloudError> {
    validate_client_id(client_id)?;
    if client_secret.is_empty() {
        return Err(CloudError::OAuth(
            "client_secret is required (Client secret приложения Яндекс OAuth)".to_string(),
        ));
    }
    if code.is_empty() {
        return Err(CloudError::OAuth(
            "code is required (код подтверждения из браузера)".to_string(),
        ));
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;
    let response = client
        .post(token_url)
        .header(reqwest::header::ACCEPT, "application/json")
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", client_id),
            ("client_secret", client_secret),
        ])
        .send()
        .await?;
    let status = response.status();
    let body = response.text().await?;
    if let Ok(tokens) = serde_json::from_str::<OAuthTokens>(&body) {
        if !tokens.access_token.is_empty() {
            return Ok(tokens);
        }
    }
    if let Ok(error) = serde_json::from_str::<OAuthErrorBody>(&body) {
        return Err(CloudError::OAuth(format_oauth_error(
            &error.error,
            error.error_description.as_deref(),
        )));
    }
    Err(CloudError::OAuth(format!(
        "invalid token response (HTTP {}): {}",
        status.as_u16(),
        body.chars().take(300).collect::<String>()
    )))
}

fn format_oauth_error(error: &str, description: Option<&str>) -> String {
    let hint = match error {
        "invalid_grant" => "код подтверждения неверный или истёк (код живёт 10 минут)",
        "invalid_client" => "неверный ClientID или Client secret",
        "bad_verification_code" => "Яндекс не принял код подтверждения (неверный код или формат)",
        "invalid_request" => "неверный формат запроса",
        "unauthorized_client" => "приложение заблокировано или ещё не прошло модерацию",
        "invalid_scope" => "права приложения изменились после выдачи кода",
        _ => "",
    };
    match (hint.is_empty(), description) {
        (false, Some(description)) if !description.is_empty() => {
            format!("{hint} ({error}: {description})")
        }
        (false, _) => format!("{hint} ({error})"),
        (true, Some(description)) if !description.is_empty() => {
            format!("{error}: {description}")
        }
        (true, _) => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn authorize_url_has_required_parameters() {
        let url = yandex_authorize_url("  client-123_abc  ").unwrap();
        let parsed = reqwest::Url::parse(&url).unwrap();
        assert_eq!(parsed.scheme(), "https");
        assert_eq!(parsed.host_str(), Some("oauth.yandex.ru"));
        assert_eq!(parsed.path(), "/authorize");
        let params: std::collections::HashMap<String, String> = parsed
            .query_pairs()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        assert_eq!(
            params.get("response_type").map(String::as_str),
            Some("code")
        );
        assert_eq!(
            params.get("client_id").map(String::as_str),
            Some("client-123_abc")
        );
        assert_eq!(
            params.get("redirect_uri").map(String::as_str),
            Some(YANDEX_REDIRECT_URI)
        );
    }

    #[test]
    fn authorize_url_rejects_empty_or_bad_client_id() {
        assert!(yandex_authorize_url("  ").is_err());
        assert!(yandex_authorize_url("bad id").is_err());
        assert!(yandex_authorize_url("bad\"id").is_err());
    }

    #[test]
    fn oauth_token_prefix_roundtrip() {
        let encoded = encode_oauth_token("AQAAAACy1C6Z");
        assert_eq!(encoded, "oauth:AQAAAACy1C6Z");
        assert_eq!(oauth_access_token(&encoded), Some("AQAAAACy1C6Z"));
        assert_eq!(oauth_access_token("user:pass"), None);
        assert!(validate_access_token("AQAAAACy1C6Z").is_ok());
        assert!(validate_access_token("").is_err());
        assert!(validate_access_token("bad token").is_err());
        assert!(validate_access_token("bad\ntoken").is_err());
    }

    /// Мини-сервер: один POST, запоминает тело и отвечает заданным JSON.
    struct TokenServer {
        addr: std::net::SocketAddr,
        request_body: Arc<std::sync::Mutex<String>>,
        requests: Arc<AtomicUsize>,
        stop: Arc<AtomicBool>,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl TokenServer {
        fn spawn(status: &str, response_body: &str) -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let request_body = Arc::new(std::sync::Mutex::new(String::new()));
            let requests = Arc::new(AtomicUsize::new(0));
            let stop = Arc::new(AtomicBool::new(false));
            let thread_body = request_body.clone();
            let thread_requests = requests.clone();
            let thread_stop = stop.clone();
            let status = status.to_string();
            let response_body = response_body.to_string();
            let handle = std::thread::spawn(move || {
                while !thread_stop.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            thread_requests.fetch_add(1, Ordering::SeqCst);
                            // Accepted socket on some platforms inherits non-blocking
                            // mode from the listener: body may arrive in a separate
                            // packet, and WouldBlock must not truncate the request.
                            stream.set_nonblocking(false).unwrap();
                            stream
                                .set_read_timeout(Some(Duration::from_secs(2)))
                                .unwrap();
                            use std::io::{Read, Write};
                            let mut received = Vec::new();
                            let mut buffer = [0u8; 4096];
                            loop {
                                match stream.read(&mut buffer) {
                                    Ok(0) | Err(_) => break,
                                    Ok(read) => {
                                        received.extend_from_slice(&buffer[..read]);
                                        let text = String::from_utf8_lossy(&received);
                                        if let Some(index) = text.find("\r\n\r\n") {
                                            let headers = &text[..index];
                                            let length = headers
                                                .lines()
                                                .find_map(|line| {
                                                    line.to_ascii_lowercase()
                                                        .strip_prefix("content-length:")
                                                        .and_then(|v| {
                                                            v.trim().parse::<usize>().ok()
                                                        })
                                                })
                                                .unwrap_or(0);
                                            if received.len() >= index + 4 + length {
                                                let body = &received[index + 4..index + 4 + length];
                                                *thread_body.lock().unwrap() =
                                                    String::from_utf8_lossy(body).to_string();
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                            let response = format!(
                                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
                                response_body.len()
                            );
                            let _ = stream.write_all(response.as_bytes());
                            let _ = stream.flush();
                            std::thread::sleep(Duration::from_millis(20));
                            let _ = stream.shutdown(std::net::Shutdown::Write);
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                addr,
                request_body,
                requests,
                stop,
                handle: Some(handle),
            }
        }

        fn url(&self) -> String {
            format!("http://{}/token", self.addr)
        }
    }

    impl Drop for TokenServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    #[tokio::test]
    async fn exchange_code_sends_form_and_parses_tokens() {
        let server = TokenServer::spawn(
            "200 OK",
            r#"{"token_type":"bearer","access_token":"AQAAA_test_token","expires_in":3600,"refresh_token":"1:refresh"}"#,
        );
        let tokens = exchange_code_at(&server.url(), "client-1", "secret-1", "AbC12345")
            .await
            .unwrap();
        assert_eq!(tokens.access_token, "AQAAA_test_token");
        assert_eq!(tokens.refresh_token.as_deref(), Some("1:refresh"));
        assert_eq!(tokens.expires_in, Some(3600));
        let body = server.request_body.lock().unwrap().clone();
        assert!(body.contains("grant_type=authorization_code"), "{body}");
        assert!(body.contains("code=AbC12345"), "{body}");
        assert!(body.contains("client_id=client-1"), "{body}");
        assert!(body.contains("client_secret=secret-1"), "{body}");
        assert_eq!(server.requests.load(Ordering::SeqCst), 1);

        let debug = format!("{tokens:?}");
        assert!(
            !debug.contains("AQAAA_test_token"),
            "token leaked into Debug"
        );
        assert!(!debug.contains("1:refresh"), "refresh leaked into Debug");
    }

    #[tokio::test]
    async fn exchange_code_maps_yandex_error() {
        let server = TokenServer::spawn(
            "400 Bad Request",
            r#"{"error":"invalid_grant","error_description":"Code has expired"}"#,
        );
        let error = exchange_code_at(&server.url(), "client-1", "secret-1", "1111111")
            .await
            .unwrap_err();
        let message = error.to_string();
        assert!(matches!(error, CloudError::OAuth(_)), "{error}");
        assert!(message.contains("invalid_grant"), "{message}");
        assert!(message.contains("Code has expired"), "{message}");
    }

    #[tokio::test]
    async fn exchange_code_validates_arguments() {
        let error = exchange_code_at("http://127.0.0.1:1/token", "client-1", "", "1234567")
            .await
            .unwrap_err();
        assert!(matches!(error, CloudError::OAuth(_)), "{error}");
        let error = exchange_code_at("http://127.0.0.1:1/token", "client-1", "secret", "")
            .await
            .unwrap_err();
        assert!(matches!(error, CloudError::OAuth(_)), "{error}");
    }
}
