//! Builds the Excel workbook attached to a scheduled report.

use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, NaiveDateTime};
use rust_xlsxwriter::{Format, FormatBorder, Workbook, Worksheet, XlsxError};
use serde_json::Value;

/// Excel's limit on tab name length
const MAX_TAB_NAME_LEN: usize = 31;

// Fixed rows above the data on each tab
const TITLE_ROW: u32 = 0;
const GENERATED_ROW: u32 = 1;
const FILTERS_ROW: u32 = 2;
const HEADER_ROW: u32 = 4;

/// One tab in the workbook
#[derive(Debug, Clone, PartialEq)]
pub struct ReportTab {
    /// Wanted tab name; cleaned and made unique when written
    pub name: String,
    pub title: String,
    /// Filter values shown under the title, e.g. ("Store", "Central Medical Warehouse")
    pub filters: Vec<(String, String)>,
    /// Query rows (JSON objects); empty means "No data"
    pub rows: Vec<Value>,
}

/// A value as it will be written to a cell
#[derive(Debug, PartialEq)]
enum CellValue {
    Empty,
    Integer(f64),
    Decimal(f64),
    Boolean(bool),
    Date(NaiveDate),
    DateTime(NaiveDateTime),
    Text(String),
}

struct Formats {
    title: Format,
    muted: Format,
    header: Format,
    integer: Format,
    decimal: Format,
    date: Format,
    datetime: Format,
    no_data: Format,
}

impl Formats {
    fn new() -> Self {
        Formats {
            title: Format::new().set_bold().set_font_size(14),
            muted: Format::new().set_font_color("#595959"),
            header: Format::new()
                .set_bold()
                .set_font_color("#FFFFFF")
                .set_background_color("#1F4E79")
                .set_border_bottom(FormatBorder::Thin),
            integer: Format::new().set_num_format("#,##0"),
            decimal: Format::new().set_num_format("#,##0.00##"),
            date: Format::new().set_num_format("yyyy-mm-dd"),
            datetime: Format::new().set_num_format("yyyy-mm-dd hh:mm"),
            no_data: Format::new().set_italic().set_font_color("#595959"),
        }
    }
}

/// Builds the workbook and returns the .xlsx file bytes
pub fn build_workbook(tabs: &[ReportTab], generated_at: &str) -> Result<Vec<u8>, XlsxError> {
    let mut workbook = Workbook::new();
    let formats = Formats::new();
    let mut used_names = HashSet::new();

    for tab in tabs {
        let name = unique_tab_name(&tab.name, &mut used_names);
        let worksheet = workbook.add_worksheet();
        worksheet.set_name(&name)?;
        write_tab(worksheet, tab, generated_at, &formats)?;
    }

    // An empty workbook can't be opened by Excel
    if tabs.is_empty() {
        let worksheet = workbook.add_worksheet();
        worksheet.write_string_with_format(0, 0, "No data", &formats.no_data)?;
    }

    workbook.save_to_buffer()
}

fn write_tab(
    worksheet: &mut Worksheet,
    tab: &ReportTab,
    generated_at: &str,
    formats: &Formats,
) -> Result<(), XlsxError> {
    // Column order comes from the first row, which keeps the query's order
    let columns: Vec<String> = match tab.rows.first().and_then(|row| row.as_object()) {
        Some(first) => first.keys().cloned().collect(),
        None => {
            worksheet.write_string_with_format(
                HEADER_ROW,
                0,
                "No data for this report period.",
                &formats.no_data,
            )?;
            return write_title_rows(worksheet, tab, generated_at, formats);
        }
    };

    for (col, name) in columns.iter().enumerate() {
        worksheet.write_string_with_format(HEADER_ROW, col as u16, name, &formats.header)?;
    }

    for (i, row) in tab.rows.iter().enumerate() {
        let excel_row = HEADER_ROW + 1 + i as u32;
        for (col, name) in columns.iter().enumerate() {
            let value = row.get(name).unwrap_or(&Value::Null);
            write_cell(worksheet, excel_row, col as u16, value, formats)?;
        }
    }

    let last_row = HEADER_ROW + tab.rows.len() as u32;
    let last_col = (columns.len() - 1) as u16;
    worksheet.set_freeze_panes(HEADER_ROW + 1, 0)?;
    worksheet.autofilter(HEADER_ROW, 0, last_row, last_col)?;
    // Size columns from the data only, so long titles don't widen column A
    worksheet.autofit();
    write_title_rows(worksheet, tab, generated_at, formats)
}

fn write_title_rows(
    worksheet: &mut Worksheet,
    tab: &ReportTab,
    generated_at: &str,
    formats: &Formats,
) -> Result<(), XlsxError> {
    worksheet.write_string_with_format(TITLE_ROW, 0, &tab.title, &formats.title)?;
    worksheet.write_string_with_format(
        GENERATED_ROW,
        0,
        &format!("Generated: {}", generated_at),
        &formats.muted,
    )?;
    if !tab.filters.is_empty() {
        let filters = tab
            .filters
            .iter()
            .map(|(name, value)| format!("{}: {}", name, value))
            .collect::<Vec<_>>()
            .join(" · ");
        worksheet.write_string_with_format(
            FILTERS_ROW,
            0,
            &format!("Filters: {}", filters),
            &formats.muted,
        )?;
    }

    Ok(())
}

fn write_cell(
    worksheet: &mut Worksheet,
    row: u32,
    col: u16,
    value: &Value,
    formats: &Formats,
) -> Result<(), XlsxError> {
    match classify(value) {
        CellValue::Empty => {}
        CellValue::Integer(n) => {
            worksheet.write_number_with_format(row, col, n, &formats.integer)?;
        }
        CellValue::Decimal(n) => {
            worksheet.write_number_with_format(row, col, n, &formats.decimal)?;
        }
        CellValue::Boolean(b) => {
            worksheet.write_boolean(row, col, b)?;
        }
        CellValue::Date(d) => {
            worksheet.write_date_with_format(row, col, &d, &formats.date)?;
        }
        CellValue::DateTime(dt) => {
            worksheet.write_datetime_with_format(row, col, &dt, &formats.datetime)?;
        }
        CellValue::Text(s) => {
            worksheet.write_string(row, col, &s)?;
        }
    }
    Ok(())
}

fn classify(value: &Value) -> CellValue {
    match value {
        Value::Null => CellValue::Empty,
        Value::Bool(b) => CellValue::Boolean(*b),
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or_default();
            if n.is_i64() || n.is_u64() || f.fract() == 0.0 {
                CellValue::Integer(f)
            } else {
                CellValue::Decimal(f)
            }
        }
        Value::String(s) => parse_date(s).unwrap_or_else(|| CellValue::Text(s.clone())),
        // Arrays and objects are shown as JSON text
        other => CellValue::Text(other.to_string()),
    }
}

/// Recognises the date formats Postgres JSON produces
fn parse_date(s: &str) -> Option<CellValue> {
    if s.len() == 10 {
        return NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .ok()
            .map(CellValue::Date);
    }
    if let Ok(dt) = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f") {
        return Some(CellValue::DateTime(dt));
    }
    // timestamptz, e.g. 2024-03-01T10:00:00+13:00; keep the local time shown
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| CellValue::DateTime(dt.naive_local()))
}

/// Makes a name Excel accepts: no []:*?/\, not blank, 31 chars max, unique
fn unique_tab_name(wanted: &str, used: &mut HashSet<String>) -> String {
    let cleaned: String = wanted
        .chars()
        .map(|c| match c {
            '[' | ']' | ':' | '*' | '?' | '/' | '\\' => '-',
            c => c,
        })
        .collect();
    // Excel also rejects names starting or ending with an apostrophe
    let cleaned = cleaned.trim().trim_matches('\'').trim();
    let base = if cleaned.is_empty() { "Sheet" } else { cleaned };

    let mut candidate = truncate(base, MAX_TAB_NAME_LEN);
    let mut n = 2;
    // Excel compares tab names case-insensitively
    while used.contains(&candidate.to_lowercase()) {
        let suffix = format!(" ({})", n);
        candidate = format!(
            "{}{}",
            truncate(base, MAX_TAB_NAME_LEN - suffix.chars().count()),
            suffix
        );
        n += 1;
    }
    used.insert(candidate.to_lowercase());
    candidate
}

fn truncate(s: &str, max_chars: usize) -> String {
    s.chars()
        .take(max_chars)
        .collect::<String>()
        .trim_end()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_classify_values() {
        assert_eq!(classify(&json!(null)), CellValue::Empty);
        assert_eq!(classify(&json!(12480)), CellValue::Integer(12480.0));
        assert_eq!(classify(&json!(5.0)), CellValue::Integer(5.0));
        assert_eq!(classify(&json!(3.25)), CellValue::Decimal(3.25));
        assert_eq!(classify(&json!(true)), CellValue::Boolean(true));
        assert_eq!(
            classify(&json!("2026-03-01")),
            CellValue::Date(NaiveDate::from_ymd_opt(2026, 3, 1).unwrap())
        );
        assert_eq!(
            classify(&json!("2026-03-01T10:30:00")),
            CellValue::DateTime(
                NaiveDate::from_ymd_opt(2026, 3, 1)
                    .unwrap()
                    .and_hms_opt(10, 30, 0)
                    .unwrap()
            )
        );
        assert_eq!(
            classify(&json!("2026-03-01T10:30:00.123456+13:00")),
            CellValue::DateTime(
                NaiveDate::from_ymd_opt(2026, 3, 1)
                    .unwrap()
                    .and_hms_micro_opt(10, 30, 0, 123456)
                    .unwrap()
            )
        );
        // Codes that only look numeric stay as text
        assert_eq!(
            classify(&json!("00123")),
            CellValue::Text("00123".to_string())
        );
        assert_eq!(
            classify(&json!("Amoxicillin")),
            CellValue::Text("Amoxicillin".to_string())
        );
    }

    #[test]
    fn test_unique_tab_name() {
        let mut used = HashSet::new();
        assert_eq!(unique_tab_name("Stock on hand", &mut used), "Stock on hand");
        // Duplicate, case-insensitive
        assert_eq!(
            unique_tab_name("stock on hand", &mut used),
            "stock on hand (2)"
        );
        // Invalid characters replaced
        assert_eq!(unique_tab_name("A/B: [x]?", &mut used), "A-B- -x--");
        // Blank
        assert_eq!(unique_tab_name("  ", &mut used), "Sheet");
        // Too long, then a duplicate of the shortened name
        let long = "Central Medical Warehouse · Average monthly consumption";
        let first = unique_tab_name(long, &mut used);
        assert_eq!(first.chars().count(), 31);
        let second = unique_tab_name(long, &mut used);
        assert!(second.chars().count() <= 31);
        assert!(second.ends_with(" (2)"));
        assert_ne!(first, second);
    }

    #[test]
    fn test_build_workbook() {
        let tabs = vec![
            ReportTab {
                name: "Central Medical Warehouse".to_string(),
                title: "Stock on hand — Central Medical Warehouse".to_string(),
                filters: vec![("Store".to_string(), "Central Medical Warehouse".to_string())],
                rows: vec![
                    json!({"item_code": "AMX500", "item_name": "Amoxicillin", "soh": 12480, "mos": 3.2, "expiry": "2027-01-31"}),
                    json!({"item_code": "PCM500", "item_name": "Paracetamol", "soh": 8250, "mos": 1.4, "expiry": null}),
                ],
            },
            ReportTab {
                name: "Island Dispensary".to_string(),
                title: "Stock on hand — Island Dispensary".to_string(),
                filters: vec![],
                rows: vec![],
            },
        ];

        let bytes = build_workbook(&tabs, "1 Dec 2026 08:00 (UTC+13:00)").unwrap();
        // An xlsx file is a zip archive
        assert_eq!(&bytes[0..2], b"PK");

        let empty = build_workbook(&[], "now").unwrap();
        assert_eq!(&empty[0..2], b"PK");
    }
}
