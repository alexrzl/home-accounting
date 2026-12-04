//! Курсы валют (FR-CUR-01..04): ЦБ РФ XML primary (история), open.er-api.com fallback
//! (только сегодня), ручной ввод; кэш exchange_rates по датам.
//! Конвенция: rate = единиц base за 1 quote; amount_base = round(amount * rate).

use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use sqlx::SqlitePool;
use std::collections::HashMap;

#[derive(Debug, thiserror::Error)]
pub enum RatesError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("xml parse error: {0}")]
    Xml(#[from] quick_xml::DeError),
    #[error("json parse error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("date parse error: {0}")]
    Date(#[from] chrono::ParseError),
    #[error("number parse error: {0}")]
    Number(#[from] std::num::ParseFloatError),
    #[error("sqlx error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("rates unavailable for {date}: {reason}")]
    Unavailable { date: String, reason: String },
    #[error("unknown currency: {0}")]
    UnknownCurrency(String),
    #[error("rate must be finite and positive")]
    InvalidRate,
}

/// HTTP-клиент с timeout (NFR-01: офлайн не должен висеть до OS TCP-timeout).
pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .expect("reqwest client build")
}

#[derive(Debug, Clone, PartialEq)]
pub struct RateQuote {
    pub code: String,
    pub name: String,
    /// единиц RUB за 1 quote (после нормализации номинала)
    pub rate: f64,
}

#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct RateRow {
    pub date: String,
    pub base: String,
    pub quote: String,
    pub rate: f64,
    pub source: String,
}

#[derive(Deserialize)]
struct ValCurs {
    #[serde(rename = "Valute", default)]
    valutes: Vec<Valute>,
}

#[derive(Deserialize)]
struct Valute {
    #[serde(rename = "CharCode")]
    code: String,
    #[serde(rename = "Nominal")]
    nominal: String,
    #[serde(rename = "Value")]
    value: String,
    #[serde(rename = "Name")]
    name: String,
}

/// Парсинг XML ЦБ РФ: Value с запятой, Nominal (JPY — за 100).
pub fn parse_cbr(xml: &str) -> Result<Vec<RateQuote>, RatesError> {
    let curs: ValCurs = quick_xml::de::from_str(xml)?;
    let mut out = Vec::with_capacity(curs.valutes.len());
    for v in curs.valutes {
        let nominal: f64 = v.nominal.trim().replace(',', ".").parse()?;
        let value: f64 = v.value.trim().replace(',', ".").parse()?;
        if nominal <= 0.0 {
            return Err(RatesError::Unavailable {
                date: String::new(),
                reason: format!("non-positive nominal for {}", v.code),
            });
        }
        out.push(RateQuote {
            code: v.code,
            name: v.name,
            rate: value / nominal,
        });
    }
    Ok(out)
}

#[derive(Deserialize)]
struct ErApi {
    result: String,
    rates: HashMap<String, f64>,
}

/// open.er-api.com: rates[quote] = quote за 1 base → инверсия в base за quote.
pub fn parse_er_api(json: &str) -> Result<Vec<RateQuote>, RatesError> {
    let api: ErApi = serde_json::from_str(json)?;
    if api.result != "success" {
        return Err(RatesError::Unavailable {
            date: String::new(),
            reason: format!("er-api result={}", api.result),
        });
    }
    Ok(api
        .rates
        .into_iter()
        .filter(|(_, v)| *v > 0.0)
        .map(|(code, v)| RateQuote {
            code: code.clone(),
            name: code,
            rate: 1.0 / v,
        })
        .collect())
}

/// Cross-base через RUB: rate_B_per_Q = (RUB per Q) / (RUB per B).
pub fn cross_rate(rub_per_quote: f64, rub_per_base: f64) -> f64 {
    rub_per_quote / rub_per_base
}

#[async_trait::async_trait]
pub trait RateSource {
    fn name(&self) -> &'static str;
    async fn fetch(&self, date: NaiveDate) -> Result<Vec<RateQuote>, RatesError>;
}

pub struct CbrSource {
    pub client: reqwest::Client,
}

#[async_trait::async_trait]
impl RateSource for CbrSource {
    fn name(&self) -> &'static str {
        "cbr"
    }
    async fn fetch(&self, date: NaiveDate) -> Result<Vec<RateQuote>, RatesError> {
        let url = format!(
            "https://www.cbr.ru/scripts/XML_daily.asp?date_req={}",
            date.format("%d/%m/%Y")
        );
        let body = self.client.get(url).send().await?.text().await?;
        parse_cbr(&body)
    }
}

pub struct ErApiSource {
    pub client: reqwest::Client,
    pub base: String,
}

#[async_trait::async_trait]
impl RateSource for ErApiSource {
    fn name(&self) -> &'static str {
        "er-api"
    }
    async fn fetch(&self, date: NaiveDate) -> Result<Vec<RateQuote>, RatesError> {
        if date != Utc::now().date_naive() {
            return Err(RatesError::Unavailable {
                date: date.to_string(),
                reason: "er-api supports only today".to_string(),
            });
        }
        let url = format!("https://open.er-api.com/v6/latest/{}", self.base);
        let body = self.client.get(url).send().await?.text().await?;
        parse_er_api(&body)
    }
}

pub fn today() -> NaiveDate {
    Utc::now().date_naive()
}

pub fn parse_date(s: &str) -> Result<NaiveDate, RatesError> {
    Ok(NaiveDate::parse_from_str(s, "%Y-%m-%d")?)
}

async fn cache_put(
    pool: &SqlitePool,
    date: NaiveDate,
    base: &str,
    quote: &str,
    rate: f64,
    source: &str,
) -> Result<(), RatesError> {
    sqlx::query(
        "INSERT OR REPLACE INTO exchange_rates (date, base, quote, rate, source) VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(date.to_string())
    .bind(base)
    .bind(quote)
    .bind(crate::money::round_rate(rate))
    .bind(source)
    .execute(pool)
    .await?;
    Ok(())
}

async fn cache_get(
    pool: &SqlitePool,
    date: NaiveDate,
    base: &str,
    quote: &str,
) -> Result<Option<f64>, RatesError> {
    let row: Option<(f64,)> = sqlx::query_as(
        "SELECT rate FROM exchange_rates WHERE date = ?1 AND base = ?2 AND quote = ?3",
    )
    .bind(date.to_string())
    .bind(base)
    .bind(quote)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| r.0))
}

/// Курс base за 1 quote НА ДАТУ (FR-CUR-03): кэш → ЦБ → er-api (сегодня) → ошибка.
pub async fn rate_on(
    pool: &SqlitePool,
    base: &str,
    quote: &str,
    date: NaiveDate,
) -> Result<f64, RatesError> {
    if base == quote {
        return Ok(1.0);
    }
    if let Some(rate) = cache_get(pool, date, base, quote).await? {
        return Ok(rate);
    }
    let client = http_client();
    let cbr = CbrSource {
        client: client.clone(),
    };
    match cbr.fetch(date).await {
        Ok(quotes) => {
            let mut rub_per: HashMap<String, f64> = HashMap::new();
            for q in quotes {
                cache_put(pool, date, "RUB", &q.code, q.rate, "cbr").await?;
                rub_per.insert(q.code, q.rate);
            }
            rub_per.insert("RUB".to_string(), 1.0);
            match (rub_per.get(quote).copied(), rub_per.get(base).copied()) {
                (Some(per_quote), Some(per_base)) => {
                    let rate = cross_rate(per_quote, per_base);
                    cache_put(pool, date, base, quote, rate, "cbr").await?;
                    Ok(rate)
                }
                // валюты нет в списке ЦБ — fallback открыт не только на сетевую ошибку
                _ => {
                    let er = ErApiSource {
                        client,
                        base: base.to_string(),
                    };
                    let quotes = er.fetch(date).await?;
                    let rate = quotes
                        .iter()
                        .find(|q| q.code == quote)
                        .map(|q| q.rate)
                        .ok_or_else(|| RatesError::UnknownCurrency(quote.to_string()))?;
                    cache_put(pool, date, base, quote, rate, "er-api").await?;
                    Ok(rate)
                }
            }
        }
        Err(cbr_err) => {
            let er = ErApiSource {
                client,
                base: base.to_string(),
            };
            match er.fetch(date).await {
                Ok(quotes) => {
                    let rate = quotes
                        .iter()
                        .find(|q| q.code == quote)
                        .map(|q| q.rate)
                        .ok_or_else(|| RatesError::UnknownCurrency(quote.to_string()))?;
                    cache_put(pool, date, base, quote, rate, "er-api").await?;
                    Ok(rate)
                }
                Err(er_err) => Err(RatesError::Unavailable {
                    date: date.to_string(),
                    reason: format!("cbr: {cbr_err}; er-api: {er_err}"),
                }),
            }
        }
    }
}

/// Ручной ввод курса (FR-CUR-02), перетирает кэш на дату.
pub async fn set_rate(
    pool: &SqlitePool,
    base: &str,
    quote: &str,
    date: NaiveDate,
    rate: f64,
) -> Result<(), RatesError> {
    if !rate.is_finite() || rate <= 0.0 {
        return Err(RatesError::InvalidRate);
    }
    cache_put(pool, date, base, quote, rate, "manual").await
}

pub async fn list_rates(
    pool: &SqlitePool,
    base: &str,
    date: Option<NaiveDate>,
) -> Result<Vec<RateRow>, RatesError> {
    let rows = match date {
        Some(d) => {
            sqlx::query_as::<_, RateRow>(
                "SELECT date, base, quote, rate, source FROM exchange_rates WHERE base = ?1 AND date = ?2 ORDER BY quote",
            )
            .bind(base)
            .bind(d.to_string())
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query_as::<_, RateRow>(
                "SELECT date, base, quote, rate, source FROM exchange_rates WHERE base = ?1 ORDER BY date DESC, quote",
            )
            .bind(base)
            .fetch_all(pool)
            .await?
        }
    };
    Ok(rows)
}

/// Принудительное обновление кэша на дату (CLI rates fetch / GUI).
pub async fn fetch_rates(
    pool: &SqlitePool,
    base: &str,
    date: NaiveDate,
) -> Result<Vec<RateRow>, RatesError> {
    let client = http_client();
    let cbr = CbrSource {
        client: client.clone(),
    };
    let (quotes, source) = match cbr.fetch(date).await {
        Ok(q) => (q, "cbr"),
        Err(_) => {
            let er = ErApiSource {
                client,
                base: base.to_string(),
            };
            (er.fetch(date).await?, "er-api")
        }
    };
    for q in &quotes {
        let rate = if source == "cbr" {
            if base == "RUB" {
                q.rate
            } else {
                let per_base = quotes
                    .iter()
                    .find(|b| b.code == base)
                    .map(|b| b.rate)
                    .ok_or_else(|| RatesError::UnknownCurrency(base.to_string()))?;
                cross_rate(q.rate, per_base)
            }
        } else {
            q.rate
        };
        cache_put(pool, date, base, &q.code, rate, source).await?;
    }
    list_rates(pool, base, Some(date)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    const CBR_FIXTURE: &str = r#"<?xml version="1.0" encoding="windows-1251"?>
<ValCurs Date="04.12.2026" name="Foreign Currency Market">
    <Valute ID="R01235"><NumCode>840</NumCode><CharCode>USD</CharCode><Nominal>1</Nominal><Name>Доллар США</Name><Value>92,3456</Value></Valute>
    <Valute ID="R01239"><NumCode>392</NumCode><CharCode>JPY</CharCode><Nominal>100</Nominal><Name>Японская иена</Name><Value>61,2300</Value></Valute>
</ValCurs>"#;

    const ER_FIXTURE: &str =
        r#"{"result":"success","base_code":"RUB","rates":{"USD":0.01083,"EUR":0.0100}}"#;

    #[test]
    fn cbr_nominal_and_comma_normalized() {
        let quotes = parse_cbr(CBR_FIXTURE).unwrap();
        let usd = quotes.iter().find(|q| q.code == "USD").unwrap();
        let jpy = quotes.iter().find(|q| q.code == "JPY").unwrap();
        assert!((usd.rate - 92.3456).abs() < 1e-9);
        assert!((jpy.rate - 0.6123).abs() < 1e-9);
    }

    #[test]
    fn er_api_inverted_to_base_per_quote() {
        let quotes = parse_er_api(ER_FIXTURE).unwrap();
        let usd = quotes.iter().find(|q| q.code == "USD").unwrap();
        assert!((usd.rate - 1.0 / 0.01083).abs() < 1e-6);
    }

    #[test]
    fn cross_rate_via_rub() {
        let rub_per_usd = 92.0;
        let rub_per_eur = 100.0;
        assert!((cross_rate(rub_per_usd, rub_per_eur) - 0.92).abs() < 1e-9);
    }

    struct FakeSource {
        calls: Arc<AtomicUsize>,
    }

    #[async_trait::async_trait]
    impl RateSource for FakeSource {
        fn name(&self) -> &'static str {
            "fake"
        }
        async fn fetch(&self, _date: NaiveDate) -> Result<Vec<RateQuote>, RatesError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(vec![RateQuote {
                code: "USD".to_string(),
                name: "US Dollar".to_string(),
                rate: 92.0,
            }])
        }
    }

    #[tokio::test]
    async fn manual_rate_roundtrip_and_cache_precedence() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        let date = parse_date("2026-12-01").unwrap();
        set_rate(&pool, "RUB", "USD", date, 90.0).await.unwrap();
        assert_eq!(rate_on(&pool, "RUB", "USD", date).await.unwrap(), 90.0);
        let rows = list_rates(&pool, "RUB", Some(date)).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].source, "manual");
        pool.close().await;
    }

    #[tokio::test]
    async fn same_currency_rate_is_one_without_cache() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        let date = parse_date("2026-12-01").unwrap();
        assert_eq!(rate_on(&pool, "RUB", "RUB", date).await.unwrap(), 1.0);
        pool.close().await;
    }

    #[tokio::test]
    async fn fake_source_counts_calls() {
        let calls = Arc::new(AtomicUsize::new(0));
        let src = FakeSource {
            calls: calls.clone(),
        };
        let date = parse_date("2026-12-01").unwrap();
        src.fetch(date).await.unwrap();
        src.fetch(date).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }
}
