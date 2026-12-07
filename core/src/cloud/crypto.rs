//! E2E-контейнер (DECISIONS §10): "HFE1" + nonce(24B) + XChaCha20-Poly1305.
//! AAD = относительный путь файла внутри батча (защита от перестановки файлов).

use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::XChaCha20Poly1305;

pub const MAGIC: &[u8; 4] = b"HFE1";
pub const NONCE_LEN: usize = 24;
pub const KEY_LEN: usize = 32;

#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("invalid container: missing HFE1 magic or truncated")]
    BadContainer,
    #[error("decryption failed: wrong key, tampered data, or wrong path (AAD)")]
    Auth,
    #[error("invalid family key encoding: {0}")]
    KeyEncoding(String),
    #[error("random generator failure: {0}")]
    Random(String),
}

pub struct FamilyKey(pub [u8; KEY_LEN]);

impl FamilyKey {
    pub fn generate() -> Result<Self, CryptoError> {
        let mut key = [0u8; KEY_LEN];
        getrandom::fill(&mut key).map_err(|e| CryptoError::Random(e.to_string()))?;
        Ok(Self(key))
    }

    pub fn to_base64(&self) -> String {
        base64::engine::general_purpose::STANDARD.encode(self.0)
    }

    pub fn from_base64(s: &str) -> Result<Self, CryptoError> {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(s)
            .map_err(|e| CryptoError::KeyEncoding(e.to_string()))?;
        if bytes.len() != KEY_LEN {
            return Err(CryptoError::KeyEncoding(format!(
                "expected {KEY_LEN} bytes, got {}",
                bytes.len()
            )));
        }
        let mut key = [0u8; KEY_LEN];
        key.copy_from_slice(&bytes);
        Ok(Self(key))
    }
}

pub fn is_container(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}

pub fn encrypt(key: &FamilyKey, aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let cipher = XChaCha20Poly1305::new_from_slice(&key.0)
        .map_err(|e| CryptoError::KeyEncoding(e.to_string()))?;
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).map_err(|e| CryptoError::Random(e.to_string()))?;
    let ciphertext = cipher
        .encrypt(
            chacha20poly1305::XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Auth)?;
    let mut out = Vec::with_capacity(MAGIC.len() + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn decrypt(key: &FamilyKey, aad: &[u8], container: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if container.len() < MAGIC.len() + NONCE_LEN + 16 || !container.starts_with(MAGIC) {
        return Err(CryptoError::BadContainer);
    }
    let cipher = XChaCha20Poly1305::new_from_slice(&key.0)
        .map_err(|e| CryptoError::KeyEncoding(e.to_string()))?;
    let nonce = &container[MAGIC.len()..MAGIC.len() + NONCE_LEN];
    let ciphertext = &container[MAGIC.len() + NONCE_LEN..];
    cipher
        .decrypt(
            chacha20poly1305::XNonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Auth)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_aad() {
        let key = FamilyKey::generate().unwrap();
        let aad = b"device/batch/img_001.jpg";
        let container = encrypt(&key, aad, b"receipt bytes").unwrap();
        assert!(is_container(&container));
        assert_eq!(decrypt(&key, aad, &container).unwrap(), b"receipt bytes");
    }

    #[test]
    fn wrong_aad_fails() {
        let key = FamilyKey::generate().unwrap();
        let container = encrypt(&key, b"path/a.jpg", b"data").unwrap();
        assert!(matches!(
            decrypt(&key, b"path/b.jpg", &container),
            Err(CryptoError::Auth)
        ));
    }

    #[test]
    fn wrong_key_and_tamper_fail() {
        let key = FamilyKey::generate().unwrap();
        let other = FamilyKey::generate().unwrap();
        let mut container = encrypt(&key, b"aad", b"secret").unwrap();
        assert!(matches!(
            decrypt(&other, b"aad", &container),
            Err(CryptoError::Auth)
        ));
        let last = container.len() - 1;
        container[last] ^= 0xFF;
        assert!(matches!(
            decrypt(&key, b"aad", &container),
            Err(CryptoError::Auth)
        ));
    }

    #[test]
    fn plaintext_not_container_and_bad_container_rejected() {
        assert!(!is_container(b"{\"schema_version\":1}"));
        let key = FamilyKey::generate().unwrap();
        assert!(matches!(
            decrypt(&key, b"", b"HFE1short"),
            Err(CryptoError::BadContainer)
        ));
    }

    #[test]
    fn key_base64_roundtrip() {
        let key = FamilyKey::generate().unwrap();
        let restored = FamilyKey::from_base64(&key.to_base64()).unwrap();
        assert_eq!(restored.0, key.0);
        assert!(FamilyKey::from_base64("not-base64!").is_err());
    }

    /// Кросс-языковой вектор: должен совпадать с Android `Hfe1VectorTest`
    /// (BouncyCastle XChaCha20Poly1305; решение ревью Спринта 3).
    #[test]
    fn xchacha_vector_matches_android() {
        use chacha20poly1305::aead::{Aead, KeyInit, Payload};
        use chacha20poly1305::{XChaCha20Poly1305, XNonce};

        let key: Vec<u8> = (0u8..32).collect();
        let nonce: Vec<u8> = (0x40u8..0x58).collect();
        let aad = b"home-finance/inbox/dev/batch/receipt.jpg";
        let plaintext = b"finance-receipt-vector";
        let expected =
            "b2506b11be831c3bfd91e4dbc6ec11bfe4dfceb07c2b790294a93e661cf4a2af55f60aaa1d39";

        let cipher = XChaCha20Poly1305::new_from_slice(&key).unwrap();
        let ct = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .unwrap();

        let hex = ct.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex, expected);
    }
}
