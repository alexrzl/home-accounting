//! Дедуп чеков (FR-MAT-01): QR-ключ `sha256(fn|i|fp)`, fallback
//! `sha256(merchant|date|total)` и dHash-расстояние Хэмминга для повтора фото.

use crate::config::Config;
use crate::import::sha256_hex;
use crate::ocr::receipts::ReceiptRow;
use crate::payees;
use crate::rates;
use sqlx::SqlitePool;

#[derive(Debug, Clone)]
pub struct DuplicateHit {
    pub canonical_id: String,
    pub reason: &'static str,
    pub phash_distance: Option<u32>,
    /// fallback-ключ без подтверждения фото — только `needs_review`, не duplicate.
    pub confirmed: bool,
}

#[derive(sqlx::FromRow)]
struct PhashCandidate {
    id: String,
    image_phash: String,
    total: Option<f64>,
    purchased_at: Option<String>,
    qr_fn: Option<String>,
    qr_i: Option<String>,
    qr_fp: Option<String>,
}

/// Ключ дедупа: QR приоритетнее fallback (FR-MAT-01).
pub fn dedup_key(row: &ReceiptRow) -> (Option<String>, &'static str) {
    if let Some(key) = qr_key(
        row.qr_fn.as_deref(),
        row.qr_i.as_deref(),
        row.qr_fp.as_deref(),
    ) {
        return (Some(key), "qr");
    }
    if let Some(key) = fallback_key(
        row.merchant.as_deref(),
        row.purchased_at.as_deref(),
        row.total,
    ) {
        return (Some(key), "fallback");
    }
    (None, "none")
}

pub fn qr_key(
    fn_number: Option<&str>,
    receipt_id: Option<&str>,
    fiscal_sign: Option<&str>,
) -> Option<String> {
    let (fn_number, receipt_id, fiscal_sign) = (fn_number?, receipt_id?, fiscal_sign?);
    if fn_number.trim().is_empty() || receipt_id.trim().is_empty() || fiscal_sign.trim().is_empty()
    {
        return None;
    }
    Some(sha256_hex(
        format!(
            "fns|{}|{}|{}",
            fn_number.trim(),
            receipt_id.trim(),
            fiscal_sign.trim()
        )
        .as_bytes(),
    ))
}

pub fn fallback_key(
    merchant: Option<&str>,
    purchased_at: Option<&str>,
    total: Option<f64>,
) -> Option<String> {
    let merchant = merchant?;
    let normalized = payees::normalize_name(merchant);
    if normalized.is_empty() {
        return None;
    }
    let date = rates::parse_date(purchased_at?.get(..10)?).ok()?;
    let total = total?;
    if !total.is_finite() {
        return None;
    }
    Some(sha256_hex(
        format!("fallback|{normalized}|{date}|{total:.2}").as_bytes(),
    ))
}

/// dHash из OCR-контракта — 16 hex-символов (64 бита).
pub fn hamming_hex(left: &str, right: &str) -> Option<u32> {
    let left = u64::from_str_radix(left.trim(), 16).ok()?;
    let right = u64::from_str_radix(right.trim(), 16).ok()?;
    if left == 0 && right == 0 {
        // Нулевой хэш Python отдаёт при вырожденном изображении: сравнивать нельзя.
        return None;
    }
    Some((left ^ right).count_ones())
}

/// Найти канонический чек: сначала ключ дедупа, затем повтор фото по dHash
/// (только при совпадении дня и суммы — защита от ложных срабатываний).
pub async fn find_duplicate(
    pool: &SqlitePool,
    row: &ReceiptRow,
    key: Option<&str>,
    key_source: &str,
    prefs: &Config,
) -> Result<Option<DuplicateHit>, sqlx::Error> {
    if let Some(key) = key {
        let canonical: Option<(String, Option<String>)> = sqlx::query_as(
            "SELECT id, image_phash FROM receipts WHERE dedup_key = ?1 AND id <> ?2 AND status NOT IN ('duplicate', 'rejected') ORDER BY created_at, id LIMIT 1",
        )
        .bind(key)
        .bind(&row.id)
        .fetch_optional(pool)
        .await?;
        if let Some((canonical_id, canonical_phash)) = canonical {
            // QR-ключ уникален для фискального чека. Fallback (продавец+день+
            // сумма) может совпасть у двух разных чеков без QR — подтверждаем
            // только повтором фото (dHash), иначе отдаём на ручную проверку.
            let distance = match (row.image_phash.as_deref(), canonical_phash.as_deref()) {
                (Some(left), Some(right)) => hamming_hex(left, right),
                _ => None,
            };
            let confirmed = key_source == "qr"
                || distance.is_some_and(|value| value <= prefs.matching.phash_distance);
            return Ok(Some(DuplicateHit {
                canonical_id,
                reason: if key_source == "qr" {
                    "duplicate_qr"
                } else if confirmed {
                    "duplicate_fallback"
                } else {
                    "possible_fallback_duplicate"
                },
                phash_distance: distance,
                confirmed,
            }));
        }
    }

    let Some(phash) = row.image_phash.as_deref() else {
        return Ok(None);
    };
    let Some(total) = row.total else {
        return Ok(None);
    };
    let Some(date) = row.purchased_at.as_deref().and_then(|raw| raw.get(..10)) else {
        return Ok(None);
    };
    let candidates: Vec<PhashCandidate> = sqlx::query_as(
        "SELECT id, image_phash, total, purchased_at, qr_fn, qr_i, qr_fp FROM receipts WHERE id <> ?1 AND image_phash IS NOT NULL AND status NOT IN ('duplicate', 'rejected', 'downloaded')",
    )
    .bind(&row.id)
    .fetch_all(pool)
    .await?;

    let own_qr = qr_key(
        row.qr_fn.as_deref(),
        row.qr_i.as_deref(),
        row.qr_fp.as_deref(),
    );
    let tolerance = prefs.matching.amount_tolerance.max(0.0) + 1e-9;
    let mut best: Option<DuplicateHit> = None;
    for candidate in candidates {
        // Два разных фискальных чека с разными QR — не дубликаты, даже если
        // dHash совпал (одинаковый магазин/сумма/день). phash ловит повтор
        // фото, когда QR хотя бы у одного чека отсутствует (FR-MAT-01).
        let other_qr = qr_key(
            candidate.qr_fn.as_deref(),
            candidate.qr_i.as_deref(),
            candidate.qr_fp.as_deref(),
        );
        if let (Some(own), Some(other)) = (&own_qr, &other_qr) {
            if own != other {
                continue;
            }
        }
        let Some(other_total) = candidate.total else {
            continue;
        };
        if (other_total - total).abs() > tolerance {
            continue;
        }
        if candidate
            .purchased_at
            .as_deref()
            .and_then(|raw| raw.get(..10))
            != Some(date)
        {
            continue;
        }
        let Some(distance) = hamming_hex(phash, &candidate.image_phash) else {
            continue;
        };
        if distance > prefs.matching.phash_distance {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|current| distance < current.phash_distance.unwrap_or(u32::MAX))
        {
            best = Some(DuplicateHit {
                canonical_id: candidate.id,
                reason: "duplicate_phash",
                phash_distance: Some(distance),
                confirmed: true,
            });
        }
    }
    Ok(best)
}

/// Однозначный кандидат-транзакция: единственный с fuzzy-совпадением продавца.
pub fn strong_candidate<'a>(
    candidates: &'a [crate::matching::TxnCandidate],
    prefs: &Config,
) -> Option<&'a crate::matching::TxnCandidate> {
    let strong: Vec<&crate::matching::TxnCandidate> = candidates
        .iter()
        .filter(|candidate| candidate.similarity >= prefs.matching.fuzzy_threshold)
        .collect();
    match strong.as_slice() {
        [only] => Some(*only),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matching::TxnCandidate;

    fn receipt() -> ReceiptRow {
        ReceiptRow {
            id: "r1".to_string(),
            image_sha256: None,
            image_phash: Some("ffffffffffffffff".to_string()),
            qr_fn: Some("9289000100123456".to_string()),
            qr_i: Some("12345".to_string()),
            qr_fp: Some("1234567890".to_string()),
            merchant: Some("ООО «Магнит»".to_string()),
            inn: None,
            purchased_at: Some("2026-12-08T20:30:00".to_string()),
            total: Some(250.0),
            currency: Some("RUB".to_string()),
            status: "recognized".to_string(),
            source_device: None,
            batch_id: None,
            confidence: Some(0.9),
            created_at: "2026-12-08T20:00:00Z".to_string(),
            image_path: None,
            payment_type: None,
            error: None,
            updated_at: None,
            attempts: 0,
            dedup_key: None,
            duplicate_of: None,
            transaction_id: None,
            match_json: None,
            matched_at: None,
        }
    }

    #[test]
    fn qr_key_requires_all_three_parts_and_is_deterministic() {
        let key = qr_key(Some("1"), Some("2"), Some("3")).unwrap();
        assert_eq!(key, qr_key(Some("1"), Some("2"), Some("3")).unwrap());
        assert_eq!(key.len(), 64);
        assert!(qr_key(Some("1"), Some(""), Some("3")).is_none());
        assert!(qr_key(None, Some("2"), Some("3")).is_none());
    }

    #[test]
    fn qr_key_wins_over_fallback() {
        let mut row = receipt();
        let (key, source) = dedup_key(&row);
        assert_eq!(source, "qr");
        assert!(key.is_some());
        row.qr_fn = None;
        row.qr_i = None;
        row.qr_fp = None;
        let (key, source) = dedup_key(&row);
        assert_eq!(source, "fallback");
        assert!(key.is_some());
    }

    #[test]
    fn fallback_normalizes_merchant_and_date_only() {
        let a = fallback_key(
            Some("ООО «Магнит»"),
            Some("2026-12-08T20:30:00"),
            Some(250.0),
        );
        let b = fallback_key(Some("магнит"), Some("2026-12-08"), Some(250.0));
        assert_eq!(a, b);
        assert_ne!(
            a,
            fallback_key(Some("магнит"), Some("2026-12-09"), Some(250.0))
        );
    }

    #[test]
    fn hamming_distance_counts_bits() {
        assert_eq!(hamming_hex("0000000000000000", "0000000000000000"), None);
        assert_eq!(hamming_hex("ffffffffffffffff", "fffffffffffffffe"), Some(1));
        assert_eq!(hamming_hex("zz", "00"), None);
    }

    #[test]
    fn strong_candidate_requires_single_fuzzy_hit() {
        let prefs = Config::default();
        let candidate = |id: &str, similarity: f64| TxnCandidate {
            id: id.to_string(),
            date: "2026-12-08".to_string(),
            amount: 250.0,
            currency: "RUB".to_string(),
            payee_name: Some("Магнит".to_string()),
            similarity,
        };
        assert!(strong_candidate(&[], &prefs).is_none());
        let one = vec![candidate("t1", 0.9)];
        assert_eq!(strong_candidate(&one, &prefs).unwrap().id, "t1");
        let ambiguous = vec![candidate("t1", 0.9), candidate("t2", 0.9)];
        assert!(strong_candidate(&ambiguous, &prefs).is_none());
        let weak = vec![candidate("t1", 0.4)];
        assert!(strong_candidate(&weak, &prefs).is_none());
    }
}
