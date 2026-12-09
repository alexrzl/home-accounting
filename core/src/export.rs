//! Экспорт CSV (FR-EXP-01, DoD Спринта 1) и Excel (FR-EXP-01, Спринт 7).

use crate::money;
use crate::transactions::{self, TransactionsError, TxnFilter};
use rust_xlsxwriter::{Format, Workbook};
use sqlx::SqlitePool;

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error(transparent)]
    Transactions(#[from] TransactionsError),
    #[error("xlsx error: {0}")]
    Xlsx(#[from] rust_xlsxwriter::XlsxError),
}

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

/// Excel-экспорт (.xlsx): те же колонки, что CSV, с заголовком, шириной
/// колонок, денежным форматом и закреплённой шапкой. Строки пишутся как
/// строки (не формулы) — formula injection невозможен.
pub async fn transactions_xlsx(
    pool: &SqlitePool,
    base: &str,
    filter: &TxnFilter,
) -> Result<Vec<u8>, ExportError> {
    let mut all = filter.clone();
    all.limit = None;
    all.offset = None;
    let rows = transactions::list(pool, &all).await?;

    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    worksheet.set_name("Операции")?;
    let header = Format::new().set_bold();
    let money_format = Format::new().set_num_format("#,##0.00");
    let headers = [
        "date",
        "kind",
        "account",
        "category",
        "payee",
        "amount",
        "currency",
        "fx_rate",
        "amount_base",
        "comment",
        "tags",
    ];
    let widths = [
        12.0, 10.0, 20.0, 20.0, 24.0, 14.0, 10.0, 12.0, 15.0, 32.0, 20.0,
    ];
    for (column, title) in headers.iter().enumerate() {
        worksheet.write_string_with_format(0, column as u16, *title, &header)?;
        worksheet.set_column_width(column as u16, widths[column])?;
    }
    worksheet.set_freeze_panes(1, 0)?;
    worksheet.set_row_height(0, 18.0)?;

    for (index, row) in rows.iter().enumerate() {
        let excel_row = index as u32 + 1;
        let amount_base = money::round_amount(row.amount * row.fx_rate.unwrap_or(1.0), base);
        worksheet.write_string(excel_row, 0, &row.date)?;
        worksheet.write_string(excel_row, 1, &row.kind)?;
        worksheet.write_string(excel_row, 2, &row.account_name)?;
        worksheet.write_string(excel_row, 3, row.category_name.as_deref().unwrap_or(""))?;
        worksheet.write_string(excel_row, 4, row.payee_name.as_deref().unwrap_or(""))?;
        worksheet.write_number_with_format(excel_row, 5, row.amount, &money_format)?;
        worksheet.write_string(excel_row, 6, &row.currency)?;
        if let Some(rate) = row.fx_rate {
            worksheet.write_number(excel_row, 7, rate)?;
        }
        worksheet.write_number_with_format(excel_row, 8, amount_base, &money_format)?;
        worksheet.write_string(excel_row, 9, row.comment.as_deref().unwrap_or(""))?;
        worksheet.write_string(excel_row, 10, row.tags.join(";"))?;
    }
    worksheet.autofilter(0, 0, rows.len() as u32, 10)?;
    Ok(workbook.save_to_buffer()?)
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
    async fn xlsx_contains_zip_container_and_rows() {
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
        let bytes = transactions_xlsx(&pool, "RUB", &TxnFilter::default())
            .await
            .unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"), "xlsx must be a zip");
        assert!(bytes.len() > 1024);
        pool.close().await;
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
