//! Pairing (FR-CLD-03): payload QR = конфиг облака + семейный ключ E2E.
//! Payload секретный: показ только внутри приложений (DECISIONS §10).

use super::{get_config, CloudError, SecretStore};
use base64::Engine;
use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Clone, Serialize, PartialEq)]
pub struct PairingPayload {
    pub schema_version: u32,
    pub provider: String,
    pub url: String,
    pub root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    pub family_key_b64: String,
}

/// Секреты не должны попадать в логи/Debug-вывод (NFR, major 5 ревью S2).
impl std::fmt::Debug for PairingPayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PairingPayload")
            .field("schema_version", &self.schema_version)
            .field("provider", &self.provider)
            .field("url", &self.url)
            .field("root", &self.root)
            .field("token", &self.token.as_ref().map(|_| "[redacted]"))
            .field("family_key_b64", &"[redacted]")
            .finish()
    }
}

pub async fn build_payload(
    pool: &SqlitePool,
    secrets: &dyn SecretStore,
    config_id: &str,
) -> Result<PairingPayload, CloudError> {
    let config = get_config(pool, config_id).await?;
    let token = match &config.token_ref {
        Some(reference) => secrets.get(reference)?,
        None => None,
    };
    let family_key = super::ensure_family_key(secrets)?;
    Ok(PairingPayload {
        schema_version: 1,
        provider: config.provider,
        url: config.url,
        root: config.root,
        token,
        family_key_b64: family_key.to_base64(),
    })
}

pub fn payload_json(payload: &PairingPayload) -> Result<String, CloudError> {
    serde_json::to_string(payload).map_err(|e| CloudError::Secret(e.to_string()))
}

/// ASCII-QR для терминала (CLI `cloud pair --qr`).
pub fn render_ascii(payload: &PairingPayload) -> Result<String, CloudError> {
    let json = payload_json(payload)?;
    let code =
        qrcode::QrCode::new(json.as_bytes()).map_err(|e| CloudError::Secret(e.to_string()))?;
    Ok(code
        .render::<qrcode::render::unicode::Dense1x2>()
        .quiet_zone(true)
        .build())
}

/// SVG-QR (base64 data-URI для GUI: <img src="data:image/svg+xml;base64,...">).
pub fn render_svg_base64(payload: &PairingPayload) -> Result<String, CloudError> {
    let json = payload_json(payload)?;
    let code =
        qrcode::QrCode::new(json.as_bytes()).map_err(|e| CloudError::Secret(e.to_string()))?;
    let svg: String = code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(320, 320)
        .build();
    Ok(base64::engine::general_purpose::STANDARD.encode(svg.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::{add_config, MemoryStore};

    #[tokio::test]
    async fn payload_contains_config_token_and_family_key() {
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
        let payload = build_payload(&pool, &secrets, &row.id).await.unwrap();
        assert_eq!(payload.schema_version, 1);
        assert_eq!(payload.provider, "webdav");
        assert_eq!(payload.token.as_deref(), Some("user:pass"));
        assert_eq!(payload.family_key_b64.len(), 44); // 32B base64
        let json = payload_json(&payload).unwrap();
        assert!(json.contains("family_key_b64"));
        let debug = format!("{payload:?}");
        assert!(!debug.contains("user:pass"), "token leaked into Debug");
        assert!(
            !debug.contains(&payload.family_key_b64),
            "family key leaked into Debug"
        );
        let ascii = render_ascii(&payload).unwrap();
        assert!(!ascii.is_empty());
        let svg = render_svg_base64(&payload).unwrap();
        let decoded = String::from_utf8(
            base64::engine::general_purpose::STANDARD
                .decode(&svg)
                .unwrap(),
        )
        .unwrap();
        assert!(decoded.contains("<svg"));
        pool.close().await;
    }
}
