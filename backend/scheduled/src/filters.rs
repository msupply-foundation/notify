//! Applies a report's filters to its parameter sets.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use repository::{
    EqualFilter, NotificationFilterRow, NotificationFilterRowRepository, NotificationQueryFilter,
    NotificationQueryRepository, SqlRecipientListFilter, SqlRecipientListRepository,
};
use serde_json::{json, Value};
use service::{
    notification_filter::{filters_used_by, resolve_filters, sql_list, FilterError, FilterOption},
    service_provider::ServiceContext,
};

use crate::parse::ScheduledNotificationPluginConfig;

/// Parameter holding the label of the value a set was split by, e.g. the store name
pub const TAB_LABEL_PARAM: &str = "_tab_label";

/// A report's filter values, ready to add to its parameter sets
#[derive(Debug, Default)]
pub struct ReportFilters {
    pub params: HashMap<String, Value>,
    /// Filter name and readable value, e.g. ("Store", "All (5)")
    pub summaries: Vec<(String, String)>,
    pub split: Option<SplitBy>,
    /// Each person sees only their own values of this filter
    pub per_recipient: Option<SplitBy>,
}

/// One parameter set per picked value of this filter
#[derive(Debug)]
pub struct SplitBy {
    pub filter_name: String,
    pub key: String,
    pub options: Vec<FilterOption>,
}

/// Filters used by the report's queries, plus the filters that narrow them
fn applicable_filters(
    config: &ScheduledNotificationPluginConfig,
    all: &[NotificationFilterRow],
    queries_sql: &[String],
) -> Vec<NotificationFilterRow> {
    let extra: Vec<String> = config
        .split_by_filter_id
        .iter()
        .chain(config.per_recipient_filter_id.iter())
        .cloned()
        .collect();
    filters_used_by(all, queries_sql, &extra)
}

/// Works out the report's filter values at send time
pub fn resolve_report_filters(
    ctx: &ServiceContext,
    config: &ScheduledNotificationPluginConfig,
    sql_recipient_list_ids: &[String],
    now: DateTime<Utc>,
) -> Result<ReportFilters, String> {
    let all = NotificationFilterRowRepository::new(&ctx.connection)
        .find_all()
        .map_err(|e| format!("Unable to load filters: {:?}", e))?;
    if all.is_empty() {
        return Ok(ReportFilters::default());
    }
    let mut queries_sql: Vec<String> = NotificationQueryRepository::new(&ctx.connection)
        .query_by_filter(NotificationQueryFilter::new().id(EqualFilter::equal_any(
            config.notification_query_ids.clone(),
        )))
        .map_err(|e| format!("Unable to get notification queries: {:?}", e))?
        .into_iter()
        .map(|q| q.query)
        .collect();
    // Recipient lists can use filters too, e.g. one contact per province
    if !sql_recipient_list_ids.is_empty() {
        let lists = SqlRecipientListRepository::new(&ctx.connection)
            .query_by_filter(
                SqlRecipientListFilter::new()
                    .id(EqualFilter::equal_any(sql_recipient_list_ids.to_vec())),
            )
            .map_err(|e| format!("Unable to get SQL recipient lists: {:?}", e))?;
        queries_sql.extend(lists.into_iter().map(|l| l.query));
    }

    let filters = applicable_filters(config, &all, &queries_sql);
    if filters.is_empty() {
        return Ok(ReportFilters::default());
    }

    let resolved =
        resolve_filters(ctx, &filters, &config.filter_selections, now).map_err(|e| match e {
            FilterError::OptionsQueryFailed { filter, error } => {
                format!("Filter \"{}\" failed: {}", filter, error)
            }
            FilterError::InvalidParent(s) | FilterError::InvalidLookback(s) => s,
        })?;

    let by = |id: &Option<String>| {
        let id = id.as_ref()?;
        let filter = filters.iter().find(|f| &f.id == id)?;
        Some(SplitBy {
            filter_name: filter.name.clone(),
            key: filter.key.clone(),
            options: resolved.selected.get(id).cloned().unwrap_or_default(),
        })
    };
    let per_recipient = by(&config.per_recipient_filter_id);
    // Per person replaces one run per value
    let split = match per_recipient {
        Some(_) => None,
        None => by(&config.split_by_filter_id),
    };

    Ok(ReportFilters {
        params: resolved.params,
        summaries: resolved.summaries,
        split,
        per_recipient,
    })
}

/// Adds the filter values to every parameter set, then splits by a filter if asked
pub fn apply_to_parameter_sets(
    sets: Vec<HashMap<String, Value>>,
    filters: &ReportFilters,
) -> Vec<HashMap<String, Value>> {
    if filters.params.is_empty() {
        return sets;
    }
    let summaries: Vec<Value> = filters
        .summaries
        .iter()
        .map(|(name, value)| json!({ "name": name, "value": value }))
        .collect();

    let mut out = Vec::new();
    for set in sets {
        let mut base = set.clone();
        base.extend(filters.params.clone());
        base.insert("filters".to_string(), Value::from(summaries.clone()));

        match &filters.split {
            Some(split) => {
                for option in &split.options {
                    let mut one = base.clone();
                    one.insert(
                        split.key.clone(),
                        Value::String(sql_list(&[option.value.clone()])),
                    );
                    one.insert(
                        format!("{}_labels", split.key),
                        Value::from(vec![option.label.clone()]),
                    );
                    one.insert(
                        TAB_LABEL_PARAM.to_string(),
                        Value::String(option.label.clone()),
                    );
                    out.push(one);
                }
            }
            None => out.push(base),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use repository::FilterType;
    use service::notification_filter::uses_key;

    #[test]
    fn test_uses_key() {
        assert!(uses_key("WHERE id IN ({{ store_ids }})", "store_ids"));
        assert!(uses_key("WHERE id IN ({{store_ids}})", "store_ids"));
        assert!(uses_key(
            "BETWEEN {{ period_from }} AND {{ period_to }}",
            "period"
        ));
        assert!(!uses_key("WHERE id IN ({{ store_ids_old }})", "store_ids"));
        assert!(!uses_key("WHERE id = 'store_ids'", "store_ids"));
    }

    /// A list filter whose options query uses the parent's key, if any
    fn filter(id: &str, key: &str, parent_key: Option<&str>) -> NotificationFilterRow {
        NotificationFilterRow {
            id: id.to_string(),
            name: id.to_string(),
            key: key.to_string(),
            filter_type: FilterType::List,
            options_query: match parent_key {
                Some(p) => format!("SELECT id FROM t WHERE parent IN ({{{{ {} }}}})", p),
                None => "SELECT id FROM t".to_string(),
            },
            ..Default::default()
        }
    }

    #[test]
    fn test_applicable_filters_include_parents() {
        let all = vec![
            filter("province", "province_ids", None),
            filter("district", "district_ids", Some("province_ids")),
            filter("store", "store_ids", Some("district_ids")),
            filter("item", "item_ids", None),
        ];
        let config = ScheduledNotificationPluginConfig::default();
        let used = applicable_filters(
            &config,
            &all,
            &["SELECT * FROM s WHERE id IN ({{ store_ids }})".to_string()],
        );
        let ids: Vec<&str> = used.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["province", "district", "store"]);
    }

    #[test]
    fn test_apply_and_split() {
        let filters = ReportFilters {
            params: HashMap::from([
                ("store_ids".to_string(), json!("'a', 'b'")),
                ("period_from".to_string(), json!("'2026-09-01 08:00:00'")),
            ]),
            summaries: vec![("Store".to_string(), "All (2)".to_string())],
            split: Some(SplitBy {
                filter_name: "Store".to_string(),
                key: "store_ids".to_string(),
                options: vec![
                    FilterOption {
                        value: "a".to_string(),
                        label: "Store A".to_string(),
                    },
                    FilterOption {
                        value: "b".to_string(),
                        label: "O'Brien".to_string(),
                    },
                ],
            }),
            per_recipient: None,
        };
        let sets = apply_to_parameter_sets(vec![HashMap::new()], &filters);
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0]["store_ids"], "'a'");
        assert_eq!(sets[1]["store_ids"], "'b'");
        assert_eq!(sets[1][TAB_LABEL_PARAM], "O'Brien");
        assert_eq!(sets[0]["period_from"], "'2026-09-01 08:00:00'");

        // No split: one set with every filter value, existing parameters kept
        let no_split = ReportFilters {
            split: None,
            ..filters
        };
        let sets = apply_to_parameter_sets(
            vec![HashMap::from([("region".to_string(), json!("north"))])],
            &no_split,
        );
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0]["store_ids"], "'a', 'b'");
        assert_eq!(sets[0]["region"], "north");
    }
}
