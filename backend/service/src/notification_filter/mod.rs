//! Report filters: turns the values picked on a report into SQL parameters.
//!
//! A query uses a filter by its key:
//! - List: `WHERE store_id IN ({{ store_ids }})` gets `'a', 'b'` (quoted, escaped)
//! - Lookback: `WHERE date BETWEEN {{ period_from }} AND {{ period_to }}`
//! - Text: `WHERE code = {{ item_code }}` gets `'abc'`
//!
//! A list filter can have a parent: its options query can use the parent's key,
//! so picking a district narrows the stores. "All" is worked out at each send
//! from the options query, so values added later are included.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Months, Utc};
use repository::{
    FilterType, NotificationFilterRow, NotificationFilterRowRepository, RepositoryError,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::service_provider::ServiceContext;

/// What was picked for one filter on a report
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FilterSelection {
    /// Everything the options query returns at send time
    #[serde(default)]
    pub all: bool,
    /// Picked values (list), the lookback code (lookback) or the text (text)
    #[serde(default)]
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FilterOption {
    pub value: String,
    pub label: String,
}

/// The filters' values, ready for SQL and for showing on the report
#[derive(Debug, Default, PartialEq)]
pub struct ResolvedFilters {
    /// Tera parameters for the queries
    pub params: HashMap<String, Value>,
    /// Selected options per filter id (list filters)
    pub selected: HashMap<String, Vec<FilterOption>>,
    /// Filter name and a readable summary, in filter order, e.g. ("Store", "All (5)")
    pub summaries: Vec<(String, String)>,
}

#[derive(Debug, PartialEq)]
pub enum FilterError {
    /// A parent is missing, or filters narrow each other in a loop
    InvalidParent(String),
    OptionsQueryFailed {
        filter: String,
        error: String,
    },
    InvalidLookback(String),
}

/// Lookback choices, the same as the Grafana Email Scheduler
pub const LOOKBACK_OPTIONS: [(&str, &str); 9] = [
    ("1d", "1 day"),
    ("2d", "2 days"),
    ("3d", "3 days"),
    ("1w", "1 week"),
    ("2w", "2 weeks"),
    ("4w", "4 weeks"),
    ("3M", "3 months"),
    ("6M", "6 months"),
    ("1y", "1 year"),
];

/// Quotes a value for SQL, escaping single quotes
pub fn sql_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// Comma-separated quoted values; NULL when empty so `IN (NULL)` matches nothing
pub fn sql_list(values: &[String]) -> String {
    if values.is_empty() {
        return "NULL".to_string();
    }
    values
        .iter()
        .map(|v| sql_quote(v))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Start of the lookback period, counted back from `to`
pub fn lookback_start(code: &str, to: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let days = |n: i64| Some(to - chrono::Duration::days(n));
    match code {
        "1d" => days(1),
        "2d" => days(2),
        "3d" => days(3),
        "1w" => days(7),
        "2w" => days(14),
        "4w" => days(28),
        "3M" => to.checked_sub_months(Months::new(3)),
        "6M" => to.checked_sub_months(Months::new(6)),
        "1y" => to.checked_sub_months(Months::new(12)),
        _ => None,
    }
}

/// Puts filters in an order where each parent comes before its children
pub fn order_by_parent(
    filters: &[NotificationFilterRow],
) -> Result<Vec<&NotificationFilterRow>, FilterError> {
    let ids: HashSet<&str> = filters.iter().map(|f| f.id.as_str()).collect();
    let mut ordered: Vec<&NotificationFilterRow> = Vec::new();
    let mut placed: HashSet<&str> = HashSet::new();

    while ordered.len() < filters.len() {
        let before = ordered.len();
        for filter in filters {
            if placed.contains(filter.id.as_str()) {
                continue;
            }
            let ready = match &filter.parent_filter_id {
                None => true,
                Some(parent) if !ids.contains(parent.as_str()) => {
                    return Err(FilterError::InvalidParent(format!(
                        "Filter \"{}\" is narrowed by a filter that isn't included",
                        filter.name
                    )))
                }
                Some(parent) => placed.contains(parent.as_str()),
            };
            if ready {
                placed.insert(&filter.id);
                ordered.push(filter);
            }
        }
        if ordered.len() == before {
            return Err(FilterError::InvalidParent(
                "Filters narrow each other in a loop".to_string(),
            ));
        }
    }
    Ok(ordered)
}

/// Runs a list filter's options query, using already-resolved parent parameters
pub fn filter_options(
    ctx: &ServiceContext,
    filter: &NotificationFilterRow,
    params: &HashMap<String, Value>,
) -> Result<Vec<FilterOption>, FilterError> {
    let failed = |error: String| FilterError::OptionsQueryFailed {
        filter: filter.name.clone(),
        error,
    };
    let result = ctx
        .service_provider
        .datasource_service
        .run_sql_query_with_parameters(
            filter.options_query.clone(),
            serde_json::to_value(params).unwrap_or_default(),
        )
        .map_err(|e| failed(format!("{:?}", e)))?;
    if let Some(error) = result.query_error {
        return Err(failed(error));
    }
    let rows: Vec<Value> =
        serde_json::from_str(&result.results).map_err(|e| failed(e.to_string()))?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            // value and label columns, else first and second column (as Grafana does)
            let row = row.as_object()?;
            let mut columns = row.values();
            let first = columns.next();
            let second = columns.next();
            let value = value_to_string(row.get("value").or(first)?)?;
            let label = row
                .get("label")
                .or(if row.contains_key("value") {
                    None
                } else {
                    second
                })
                .and_then(value_to_string)
                .unwrap_or_else(|| value.clone());
            Some(FilterOption { value, label })
        })
        .collect())
}

/// Turns the values picked on a report into SQL parameters, parents first
pub fn resolve_filters(
    ctx: &ServiceContext,
    filters: &[NotificationFilterRow],
    selections: &HashMap<String, FilterSelection>,
    now: DateTime<Utc>,
) -> Result<ResolvedFilters, FilterError> {
    let mut resolved = ResolvedFilters::default();

    for filter in order_by_parent(filters)? {
        let selection = selections
            .get(&filter.id)
            .cloned()
            .unwrap_or(FilterSelection {
                all: true,
                values: vec![],
            });

        match filter.filter_type {
            FilterType::List => {
                let options = filter_options(ctx, filter, &resolved.params)?;
                let picked: Vec<FilterOption> = if selection.all {
                    options.clone()
                } else {
                    // Only values that are still options: drops ones outside the parent
                    options
                        .iter()
                        .filter(|o| selection.values.contains(&o.value))
                        .cloned()
                        .collect()
                };
                let values: Vec<String> = picked.iter().map(|o| o.value.clone()).collect();
                resolved
                    .params
                    .insert(filter.key.clone(), Value::String(sql_list(&values)));
                resolved.params.insert(
                    format!("{}_labels", filter.key),
                    Value::from(picked.iter().map(|o| o.label.clone()).collect::<Vec<_>>()),
                );
                let summary = if selection.all {
                    format!("All ({})", picked.len())
                } else {
                    picked
                        .iter()
                        .map(|o| o.label.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                resolved.summaries.push((filter.name.clone(), summary));
                resolved.selected.insert(filter.id.clone(), picked);
            }
            FilterType::Lookback => {
                let code = selection.values.first().cloned().unwrap_or_default();
                let label = LOOKBACK_OPTIONS
                    .iter()
                    .find(|(c, _)| *c == code)
                    .map(|(_, l)| *l)
                    .ok_or_else(|| {
                        FilterError::InvalidLookback(format!(
                            "\"{}\" isn't a lookback period for {}",
                            code, filter.name
                        ))
                    })?;
                let from = lookback_start(&code, now)
                    .ok_or_else(|| FilterError::InvalidLookback(code.clone()))?;
                let format =
                    |d: DateTime<Utc>| sql_quote(&d.format("%Y-%m-%d %H:%M:%S").to_string());
                resolved
                    .params
                    .insert(format!("{}_from", filter.key), Value::String(format(from)));
                resolved
                    .params
                    .insert(format!("{}_to", filter.key), Value::String(format(now)));
                resolved.summaries.push((
                    filter.name.clone(),
                    format!(
                        "{} ({} – {})",
                        label,
                        from.format("%-d %b %Y"),
                        now.format("%-d %b %Y")
                    ),
                ));
            }
            FilterType::Text => {
                let text = selection.values.first().cloned().unwrap_or_default();
                resolved
                    .params
                    .insert(filter.key.clone(), Value::String(sql_quote(&text)));
                resolved.summaries.push((filter.name.clone(), text));
            }
        }
    }

    Ok(resolved)
}

/// A filter as entered on the Filters page
#[derive(Debug, Clone, PartialEq)]
pub struct UpsertFilter {
    pub id: String,
    pub name: String,
    pub key: String,
    pub filter_type: FilterType,
    pub options_query: String,
    pub multi_select: bool,
    pub parent_filter_id: Option<String>,
    pub include_all: bool,
}

#[derive(Debug, PartialEq)]
pub enum ModifyFilterError {
    BadUserInput(String),
    DatabaseError(RepositoryError),
}

impl From<RepositoryError> for ModifyFilterError {
    fn from(error: RepositoryError) -> Self {
        ModifyFilterError::DatabaseError(error)
    }
}

/// Keys are used as SQL template names, e.g. store_ids
fn is_valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Creates or updates a filter
pub fn upsert_filter(
    ctx: &ServiceContext,
    input: UpsertFilter,
) -> Result<NotificationFilterRow, ModifyFilterError> {
    let bad = |m: &str| Err(ModifyFilterError::BadUserInput(m.to_string()));
    let repo = NotificationFilterRowRepository::new(&ctx.connection);
    let existing = repo.find_all()?;

    if input.name.trim().is_empty() {
        return bad("Filter name is required");
    }
    if !is_valid_key(&input.key) {
        return bad("Key must use lower case letters, digits and _, e.g. store_ids");
    }
    if existing
        .iter()
        .any(|f| f.key == input.key && f.id != input.id)
    {
        return bad("Another filter already uses this key");
    }
    if input.filter_type == FilterType::List && input.options_query.trim().is_empty() {
        return bad("A list filter needs a query that returns its options");
    }
    if input.filter_type != FilterType::List && input.parent_filter_id.is_some() {
        return bad("Only list filters can be narrowed by another filter");
    }

    let now = Utc::now().naive_utc();
    let created_at = existing
        .iter()
        .find(|f| f.id == input.id)
        .map(|f| f.created_at)
        .unwrap_or(now);
    // Keep its place; new filters go last
    let sort_order = existing
        .iter()
        .find(|f| f.id == input.id)
        .map(|f| f.sort_order)
        .unwrap_or_else(|| existing.iter().map(|f| f.sort_order + 1).max().unwrap_or(0));
    let row = NotificationFilterRow {
        id: input.id,
        name: input.name.trim().to_string(),
        key: input.key,
        filter_type: input.filter_type,
        options_query: input.options_query,
        multi_select: input.multi_select,
        parent_filter_id: input.parent_filter_id,
        created_at,
        updated_at: now,
        include_all: input.include_all,
        sort_order,
    };

    // The parent must exist and be a list, and filters can't narrow each other in a loop
    if let Some(parent_id) = &row.parent_filter_id {
        match existing.iter().find(|f| &f.id == parent_id) {
            Some(parent) if parent.filter_type == FilterType::List => {}
            Some(_) => return bad("A filter can only be narrowed by a list filter"),
            None => return bad("The filter that narrows this one doesn't exist"),
        }
    }
    let mut all: Vec<NotificationFilterRow> = existing
        .iter()
        .filter(|f| f.id != row.id)
        .cloned()
        .collect();
    all.push(row.clone());
    if order_by_parent(&all).is_err() {
        return bad("Filters can't narrow each other in a loop");
    }

    if existing.iter().any(|f| f.id == row.id) {
        repo.update_one(&row)?;
    } else {
        repo.insert_one(&row)?;
    }
    Ok(row)
}

/// Deletes a filter, unless another filter is narrowed by it
/// Puts filters in the given order; ones not listed keep theirs, after these
pub fn reorder_filters(ctx: &ServiceContext, ids: &[String]) -> Result<(), ModifyFilterError> {
    let repo = NotificationFilterRowRepository::new(&ctx.connection);
    let all = repo.find_all()?;
    let listed = ids.iter().filter_map(|id| all.iter().find(|f| &f.id == id));
    let rest = all.iter().filter(|f| !ids.contains(&f.id));
    for (position, filter) in listed.chain(rest).enumerate() {
        if filter.sort_order != position as i32 {
            repo.update_one(&NotificationFilterRow {
                sort_order: position as i32,
                ..filter.clone()
            })?;
        }
    }
    Ok(())
}

pub fn delete_filter(ctx: &ServiceContext, id: &str) -> Result<(), ModifyFilterError> {
    let repo = NotificationFilterRowRepository::new(&ctx.connection);
    if let Some(child) = repo
        .find_all()?
        .into_iter()
        .find(|f| f.parent_filter_id.as_deref() == Some(id))
    {
        return Err(ModifyFilterError::BadUserInput(format!(
            "\"{}\" is narrowed by this filter; change it first",
            child.name
        )));
    }
    repo.delete(id)?;
    Ok(())
}

/// Options for one filter's dropdown, narrowed by the picks made for its parents
pub fn options_for_filter(
    ctx: &ServiceContext,
    filter_id: &str,
    selections: &HashMap<String, FilterSelection>,
    now: DateTime<Utc>,
) -> Result<Vec<FilterOption>, FilterError> {
    let all = NotificationFilterRowRepository::new(&ctx.connection)
        .find_all()
        .map_err(|e| FilterError::InvalidParent(format!("{:?}", e)))?;
    let filter = all
        .iter()
        .find(|f| f.id == filter_id)
        .ok_or_else(|| FilterError::InvalidParent(format!("No filter {}", filter_id)))?;
    options_with_parents(ctx, &all, filter, selections, now)
}

/// Options for a filter as it's being edited (not saved yet), parents on All
pub fn preview_filter_options(
    ctx: &ServiceContext,
    options_query: &str,
    parent_filter_id: Option<String>,
    now: DateTime<Utc>,
) -> Result<Vec<FilterOption>, FilterError> {
    let all = NotificationFilterRowRepository::new(&ctx.connection)
        .find_all()
        .map_err(|e| FilterError::InvalidParent(format!("{:?}", e)))?;
    let draft = NotificationFilterRow {
        name: "Preview".to_string(),
        filter_type: FilterType::List,
        options_query: options_query.to_string(),
        parent_filter_id,
        ..Default::default()
    };
    let all_picked: HashMap<String, FilterSelection> = all
        .iter()
        .map(|f| {
            (
                f.id.clone(),
                FilterSelection {
                    all: true,
                    values: vec![],
                },
            )
        })
        .collect();
    options_with_parents(ctx, &all, &draft, &all_picked, now)
}

fn options_with_parents(
    ctx: &ServiceContext,
    all: &[NotificationFilterRow],
    filter: &NotificationFilterRow,
    selections: &HashMap<String, FilterSelection>,
    now: DateTime<Utc>,
) -> Result<Vec<FilterOption>, FilterError> {
    if filter.filter_type != FilterType::List {
        return Ok(LOOKBACK_OPTIONS
            .iter()
            .filter(|_| filter.filter_type == FilterType::Lookback)
            .map(|(value, label)| FilterOption {
                value: value.to_string(),
                label: label.to_string(),
            })
            .collect());
    }

    // Resolve only this filter's parents, then run its options query with their values
    let mut ancestors = Vec::new();
    let mut parent = filter.parent_filter_id.clone();
    while let Some(id) = parent {
        let p = all
            .iter()
            .find(|f| f.id == id)
            .ok_or_else(|| FilterError::InvalidParent(format!("No filter {}", id)))?;
        if ancestors
            .iter()
            .any(|a: &NotificationFilterRow| a.id == p.id)
        {
            return Err(FilterError::InvalidParent(
                "Filters narrow each other in a loop".to_string(),
            ));
        }
        ancestors.push(p.clone());
        parent = p.parent_filter_id.clone();
    }
    let resolved = resolve_filters(ctx, &ancestors, selections, now)?;
    filter_options(ctx, filter, &resolved.params)
}

/// True if the SQL uses the key, e.g. {{ store_ids }} or {{ period_from }}
pub fn uses_key(sql: &str, key: &str) -> bool {
    let mut rest = sql;
    while let Some(start) = rest.find("{{") {
        let after = rest[start + 2..].trim_start();
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if name == key
            || name == format!("{}_from", key)
            || name == format!("{}_to", key)
            || name == format!("{}_labels", key)
        {
            return true;
        }
        rest = &rest[start + 2..];
    }
    false
}

/// Filters the SQL uses, plus `also` and the filters that narrow them
pub fn filters_used_by(
    all: &[NotificationFilterRow],
    sqls: &[String],
    also: &[String],
) -> Vec<NotificationFilterRow> {
    let mut wanted: HashSet<String> = all
        .iter()
        .filter(|f| sqls.iter().any(|sql| uses_key(sql, &f.key)))
        .map(|f| f.id.clone())
        .collect();
    wanted.extend(also.iter().cloned());
    // Add parents, and their parents
    loop {
        let parents: Vec<String> = all
            .iter()
            .filter(|f| wanted.contains(&f.id))
            .filter_map(|f| f.parent_filter_id.clone())
            .filter(|p| !wanted.contains(p))
            .collect();
        if parents.is_empty() {
            break;
        }
        wanted.extend(parents);
    }
    all.iter()
        .filter(|f| wanted.contains(&f.id))
        .cloned()
        .collect()
}

/// Values for testing a query or recipient list: the filters its SQL uses,
/// with the given picks, as a real send would get them
pub fn filter_values_for_sql(
    ctx: &ServiceContext,
    sql: &str,
    selections: &HashMap<String, FilterSelection>,
    now: DateTime<Utc>,
) -> Result<HashMap<String, Value>, FilterError> {
    let all = NotificationFilterRowRepository::new(&ctx.connection)
        .find_all()
        .map_err(|e| FilterError::InvalidParent(format!("{:?}", e)))?;
    let used = filters_used_by(&all, &[sql.to_string()], &[]);
    Ok(resolve_filters(ctx, &used, selections, now)?.params)
}

fn value_to_string(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::TimeZone;
    use repository::{mock::MockDataInserts, test_db::setup_all};

    use super::*;
    use crate::{service_provider::ServiceProvider, test_utils::get_test_settings};

    fn list(id: &str, key: &str, query: &str, parent: Option<&str>) -> NotificationFilterRow {
        NotificationFilterRow {
            id: id.to_string(),
            name: id.to_string(),
            key: key.to_string(),
            filter_type: FilterType::List,
            options_query: query.to_string(),
            multi_select: true,
            parent_filter_id: parent.map(|p| p.to_string()),
            ..Default::default()
        }
    }

    // Postgres only; no tables needed
    const DISTRICTS: &str =
        "SELECT * FROM (VALUES ('n', 'North'), ('s', 'South')) AS t(value, label)";
    const STORES: &str = "SELECT value, label FROM (VALUES ('a', 'Store A', 'n'), ('b', 'O''Brien Clinic', 'n'), ('c', 'Store C', 's')) AS t(value, label, district) WHERE district IN ({{ district_ids }})";

    fn select(all: bool, values: &[&str]) -> FilterSelection {
        FilterSelection {
            all,
            values: values.iter().map(|v| v.to_string()).collect(),
        }
    }

    #[test]
    fn test_sql_quoting() {
        assert_eq!(sql_quote("Store A"), "'Store A'");
        assert_eq!(sql_quote("O'Brien"), "'O''Brien'");
        assert_eq!(sql_quote("'); DROP TABLE x; --"), "'''); DROP TABLE x; --'");
        assert_eq!(
            sql_list(&["a".to_string(), "b'c".to_string()]),
            "'a', 'b''c'"
        );
        assert_eq!(sql_list(&[]), "NULL");
    }

    #[test]
    fn test_order_by_parent() {
        let store = list("store", "store_ids", "", Some("district"));
        let district = list("district", "district_ids", "", None);
        let both = [store.clone(), district.clone()];
        let ordered = order_by_parent(&both).unwrap();
        assert_eq!(ordered, vec![&district, &store]);

        assert!(order_by_parent(&[store.clone()]).is_err());

        let a = list("a", "a", "", Some("b"));
        let b = list("b", "b", "", Some("a"));
        assert!(order_by_parent(&[a, b]).is_err());
    }

    #[test]
    fn test_lookback_start() {
        let to = Utc.with_ymd_and_hms(2026, 12, 1, 8, 0, 0).unwrap();
        assert_eq!(
            lookback_start("1w", to),
            Some(Utc.with_ymd_and_hms(2026, 11, 24, 8, 0, 0).unwrap())
        );
        assert_eq!(
            lookback_start("3M", to),
            Some(Utc.with_ymd_and_hms(2026, 9, 1, 8, 0, 0).unwrap())
        );
        assert_eq!(lookback_start("5x", to), None);
    }

    #[actix_rt::test]
    async fn test_resolve_linked_filters() {
        let (_, _, connection_manager, _) =
            setup_all("test_resolve_linked_filters", MockDataInserts::none()).await;
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let ctx = ServiceContext::as_server_admin(service_provider).unwrap();
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 8, 0, 0).unwrap();

        let district = list("district", "district_ids", DISTRICTS, None);
        let store = list("store", "store_ids", STORES, Some("district"));
        let filters = vec![store.clone(), district.clone()];

        // North district, all stores in it (quotes escaped)
        let selections = HashMap::from([
            ("district".to_string(), select(false, &["n"])),
            ("store".to_string(), select(true, &[])),
        ]);
        let resolved = resolve_filters(&ctx, &filters, &selections, now).unwrap();
        assert_eq!(resolved.params["district_ids"], "'n'");
        assert_eq!(resolved.params["store_ids"], "'a', 'b'");
        assert_eq!(
            resolved.params["store_ids_labels"],
            serde_json::json!(["Store A", "O'Brien Clinic"])
        );
        assert_eq!(
            resolved.summaries,
            vec![
                ("district".to_string(), "North".to_string()),
                ("store".to_string(), "All (2)".to_string())
            ]
        );

        // A picked store outside the chosen district is dropped
        let selections = HashMap::from([
            ("district".to_string(), select(false, &["n"])),
            ("store".to_string(), select(false, &["a", "c"])),
        ]);
        let resolved = resolve_filters(&ctx, &filters, &selections, now).unwrap();
        assert_eq!(resolved.params["store_ids"], "'a'");

        // All districts: all stores
        let resolved = resolve_filters(&ctx, &filters, &HashMap::new(), now).unwrap();
        assert_eq!(resolved.params["store_ids"], "'a', 'b', 'c'");

        // Nothing picked matches nothing
        let selections = HashMap::from([("district".to_string(), select(false, &[]))]);
        let resolved = resolve_filters(&ctx, &filters, &selections, now).unwrap();
        assert_eq!(resolved.params["store_ids"], "NULL");
    }

    #[actix_rt::test]
    async fn test_resolve_lookback_and_text() {
        let (_, _, connection_manager, _) =
            setup_all("test_resolve_lookback_and_text", MockDataInserts::none()).await;
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let ctx = ServiceContext::as_server_admin(service_provider).unwrap();
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 8, 0, 0).unwrap();

        let period = NotificationFilterRow {
            id: "period".to_string(),
            name: "Lookback period".to_string(),
            key: "period".to_string(),
            filter_type: FilterType::Lookback,
            ..Default::default()
        };
        let code = NotificationFilterRow {
            id: "code".to_string(),
            name: "Item code".to_string(),
            key: "item_code".to_string(),
            filter_type: FilterType::Text,
            ..Default::default()
        };
        let filters = vec![period.clone(), code];
        let selections = HashMap::from([
            ("period".to_string(), select(false, &["3M"])),
            ("code".to_string(), select(false, &["AMX'500"])),
        ]);

        let resolved = resolve_filters(&ctx, &filters, &selections, now).unwrap();
        assert_eq!(resolved.params["period_from"], "'2026-09-01 08:00:00'");
        assert_eq!(resolved.params["period_to"], "'2026-12-01 08:00:00'");
        assert_eq!(resolved.params["item_code"], "'AMX''500'");
        assert_eq!(
            resolved.summaries[0],
            (
                "Lookback period".to_string(),
                "3 months (1 Sep 2026 – 1 Dec 2026)".to_string()
            )
        );

        // An unknown lookback is an error, not a silent default
        let selections = HashMap::from([("period".to_string(), select(false, &["5x"]))]);
        assert!(resolve_filters(&ctx, &[period], &selections, now).is_err());
    }

    fn upsert(id: &str, key: &str, parent: Option<&str>) -> UpsertFilter {
        UpsertFilter {
            id: id.to_string(),
            name: id.to_string(),
            key: key.to_string(),
            filter_type: FilterType::List,
            options_query: if parent.is_some() { STORES } else { DISTRICTS }.to_string(),
            multi_select: true,
            parent_filter_id: parent.map(|p| p.to_string()),
            include_all: true,
        }
    }

    #[actix_rt::test]
    async fn test_upsert_delete_and_options() {
        let (_, _, connection_manager, _) =
            setup_all("test_upsert_delete_and_options", MockDataInserts::none()).await;
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let ctx = ServiceContext::as_server_admin(service_provider).unwrap();
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 8, 0, 0).unwrap();

        upsert_filter(&ctx, upsert("district", "district_ids", None)).unwrap();
        upsert_filter(&ctx, upsert("store", "store_ids", Some("district"))).unwrap();

        // Validation
        let is_bad = |r: Result<NotificationFilterRow, ModifyFilterError>| {
            matches!(r, Err(ModifyFilterError::BadUserInput(_)))
        };
        assert!(is_bad(upsert_filter(&ctx, upsert("x", "Store Ids", None))));
        assert!(is_bad(upsert_filter(&ctx, upsert("x", "store_ids", None))));
        assert!(is_bad(upsert_filter(
            &ctx,
            upsert("x", "x_ids", Some("missing"))
        )));
        // district narrowed by store would be a loop
        assert!(is_bad(upsert_filter(
            &ctx,
            upsert("district", "district_ids", Some("store"))
        )));
        let mut no_query = upsert("x", "x_ids", None);
        no_query.options_query = "".to_string();
        assert!(is_bad(upsert_filter(&ctx, no_query)));

        // Options narrowed by the parent's picks
        let south = HashMap::from([("district".to_string(), select(false, &["s"]))]);
        let options = options_for_filter(&ctx, "store", &south, now).unwrap();
        assert_eq!(
            options,
            vec![FilterOption {
                value: "c".to_string(),
                label: "Store C".to_string()
            }]
        );
        assert_eq!(
            options_for_filter(&ctx, "store", &HashMap::new(), now)
                .unwrap()
                .len(),
            3
        );

        // No value/label columns: first column is the value, second the label
        let preview = |sql: &str| preview_filter_options(&ctx, sql, None, now).unwrap();
        assert_eq!(
            preview("SELECT 'Store A' AS name"),
            vec![FilterOption {
                value: "Store A".to_string(),
                label: "Store A".to_string()
            }]
        );
        assert_eq!(
            preview("SELECT 'a' AS id, 'Store A' AS name"),
            vec![FilterOption {
                value: "a".to_string(),
                label: "Store A".to_string()
            }]
        );
        // Unsaved query narrowed by a saved parent (on All)
        assert_eq!(
            preview_filter_options(&ctx, STORES, Some("district".to_string()), now)
                .unwrap()
                .len(),
            3
        );

        // New filters go last; reordering sticks, and updates keep the place
        let names = |ctx: &ServiceContext| -> Vec<String> {
            NotificationFilterRowRepository::new(&ctx.connection)
                .find_all()
                .unwrap()
                .into_iter()
                .map(|f| f.id)
                .collect()
        };
        assert_eq!(names(&ctx), vec!["district", "store"]);
        reorder_filters(&ctx, &["store".to_string(), "district".to_string()]).unwrap();
        upsert_filter(&ctx, upsert("district", "district_ids", None)).unwrap();
        assert_eq!(names(&ctx), vec!["store", "district"]);

        // Can't delete a filter another one is narrowed by
        assert!(delete_filter(&ctx, "district").is_err());
        delete_filter(&ctx, "store").unwrap();
        delete_filter(&ctx, "district").unwrap();
    }

    #[actix_rt::test]
    async fn test_filter_values_for_sql() {
        let (_, _, connection_manager, _) =
            setup_all("test_filter_values_for_sql", MockDataInserts::none()).await;
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let ctx = ServiceContext::as_server_admin(service_provider).unwrap();
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 8, 0, 0).unwrap();
        upsert_filter(&ctx, upsert("district", "district_ids", None)).unwrap();
        upsert_filter(&ctx, upsert("store", "store_ids", Some("district"))).unwrap();

        // Only uses stores: its parent district is resolved too
        let sql = "SELECT * FROM x WHERE store IN ({{ store_ids }})";
        let picks = HashMap::from([("district".to_string(), select(false, &["s"]))]);
        let values = filter_values_for_sql(&ctx, sql, &picks, now).unwrap();
        assert_eq!(values["store_ids"], "'c'");
        assert_eq!(values["district_ids"], "'s'");

        // SQL that uses no filters gets nothing
        assert!(filter_values_for_sql(&ctx, "SELECT 1", &picks, now)
            .unwrap()
            .is_empty());
    }
}
