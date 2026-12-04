//! Экспорт CSV (FR-EXP-01, DoD Спринта 1). Excel — Спринт 7 (решение 2026-12-04).

use crate::money;
use crate::transactions::{self, TransactionsError, TxnFilter};
use sqlx::SqlitePool;

fn escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Защита от CSV formula injection в текстовых полях (Excel/LibreOffice).
fn protect(field: &str) -> String {
    if field.starts_with(['=', '+', '@'])
        || (field.starts_with('-') && !field[1..].starts_with(|c: char| c.is_ascii_digit()))
    {
        format!("'{field}")
    } else {
        field.to_string()
    }
}

pub async fn transactions_csv(
    pool: &SqlitePool,
    base: &str,
    filter: &TxnFilter,
) -> Result<String, TransactionsError> {
    let mut all = filter.clone();
    all.limit = None;
    all.offset = None;
    let rows = transactions::list(pool, &all).await?;
    let mut out = String::from(
        "date,kind,account,category,payee,amount,currency,fx_rate,amount_base,comment,tags\n",
    );
    for row in rows {
        let amount_base = money::round_amount(row.amount * row.fx_rate.unwrap_or(1.0), base);
        let fields = [
            row.date,
            row.kind,
            protect(&row.account_name),
            protect(&row.category_name.unwrap_or_default()),
            protect(&row.payee_name.unwrap_or_default()),
            row.amount.to_string(),
            row.currency,
            row.fx_rate.map(|r| r.to_string()).unwrap_or_default(),
            amount_base.to_string(),
            protect(&row.comment.unwrap_or_default()),
            protect(&row.tags.join(";")),
        ];
        out.push_str(
            &fields
                .iter()
                .map(|f| escape(f))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_quotes_and_commas() {
        assert_eq!(escape("plain"), "plain");
        assert_eq!(escape("a,b"), "\"a,b\"");
        assert_eq!(escape("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(escape("line\nbreak"), "\"line\nbreak\"");
    }

    #[tokio::test]
    async fn csv_contains_rows_and_base_amount() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        crate::accounts::ensure_household(&pool, "RUB")
            .await
            .unwrap();
        let acc = crate::accounts::add(&pool, "Наличные", "cash", "RUB", 0.0)
            .await
            .unwrap();
        let input = transactions::NewTxn {
            account_id: acc.id,
            kind: "expense".to_string(),
            amount: 10.5,
            currency: "RUB".to_string(),
            date: "2026-12-01".to_string(),
            category_id: None,
            payee_id: None,
            comment: Some("кофе, булка".to_string()),
            tag_ids: vec![],
        };
        transactions::add(&pool, "RUB", &input).await.unwrap();
        let csv = transactions_csv(&pool, "RUB", &TxnFilter::default())
            .await
            .unwrap();
        assert!(csv.starts_with("date,kind,account,"));
        assert!(csv.contains("\"кофе, булка\""));
        assert!(csv.contains("10.5"));
        pool.close().await;
    }
}
