//! Each person sees only their own values of one filter, e.g. their programmes.
//! A SQL recipient list returns a column named after the filter's key; people
//! with the same values share one run of the report.

use std::collections::HashMap;

use serde_json::Value;
use service::{
    notification::enqueue::NotificationTarget,
    notification_config::{query::NotificationConfig, recipients::get_notification_targets},
    notification_filter::{sql_list, FilterOption},
    service_provider::ServiceContext,
    sql_recipient_list::query::get_sql_recipient_list,
};

use crate::filters::{ReportFilters, SplitBy, TAB_LABEL_PARAM};

/// One run of the report: the values it covers and who gets it
#[derive(Debug, PartialEq)]
pub struct RecipientGroup {
    pub options: Vec<FilterOption>,
    pub recipients: Vec<NotificationTarget>,
}

/// A recipient, with their values if their list gave any
#[derive(Debug)]
pub struct RecipientValues {
    pub target: NotificationTarget,
    /// None: the list doesn't give values, so they see everything picked
    pub values: Option<Vec<String>>,
}

/// Groups people by the values they see, limited to what the report picked
pub fn group_by_values(
    recipients: Vec<RecipientValues>,
    picked: &[FilterOption],
) -> (Vec<RecipientGroup>, Vec<NotificationTarget>) {
    // Each person once, with all their values
    let mut people: Vec<(NotificationTarget, Option<Vec<String>>)> = Vec::new();
    for r in recipients {
        let same = |t: &NotificationTarget| {
            t.to_address.eq_ignore_ascii_case(&r.target.to_address)
                && t.notification_type == r.target.notification_type
        };
        match people.iter_mut().find(|(t, _)| same(t)) {
            Some((_, values)) => match (values.as_mut(), r.values) {
                (Some(existing), Some(more)) => existing.extend(more),
                // Seeing everything wins
                (_, None) => *values = None,
                (None, Some(_)) => {}
            },
            None => people.push((r.target, r.values)),
        }
    }

    let mut groups: Vec<RecipientGroup> = Vec::new();
    let mut unmatched = Vec::new();
    for (target, values) in people {
        // In the report's order, only what's picked
        let options: Vec<FilterOption> = picked
            .iter()
            .filter(|o| values.as_ref().map_or(true, |v| v.contains(&o.value)))
            .cloned()
            .collect();
        if options.is_empty() {
            unmatched.push(target);
            continue;
        }
        match groups.iter_mut().find(|g| g.options == options) {
            Some(group) => group.recipients.push(target),
            None => groups.push(RecipientGroup {
                options,
                recipients: vec![target],
            }),
        }
    }
    (groups, unmatched)
}

fn value_text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(s) if s.trim().is_empty() => None,
        Value::String(s) => Some(s.trim().to_string()),
        other => Some(other.to_string()),
    }
}

/// Everyone who gets the report, with the values each SQL list gives them
pub fn recipients_with_values(
    ctx: &ServiceContext,
    notification_config: &NotificationConfig,
    params: &HashMap<String, Value>,
    key: &str,
) -> Result<Vec<RecipientValues>, String> {
    let sql_params = serde_json::to_value(params).map_err(|e| format!("{:?}", e))?;

    // People added by hand see everything picked
    let by_hand = NotificationConfig {
        sql_recipient_list_ids: vec![],
        ..notification_config.clone()
    };
    let mut out: Vec<RecipientValues> = get_notification_targets(ctx, &by_hand, sql_params.clone())
        .map_err(|e| format!("Failed to get recipients: {:?}", e))?
        .into_iter()
        .map(|target| RecipientValues {
            target,
            values: None,
        })
        .collect();

    for list_id in &notification_config.sql_recipient_list_ids {
        let list = get_sql_recipient_list(ctx, list_id.clone())
            .map_err(|e| format!("Recipient list {} not found: {:?}", list_id, e))?;
        let result = ctx
            .service_provider
            .datasource_service
            .run_sql_query_with_parameters(list.query.clone(), sql_params.clone())
            .map_err(|e| format!("Recipient list \"{}\" failed: {:?}", list.name, e))?;
        if let Some(error) = result.query_error {
            return Err(format!(
                "Recipient list \"{}\" failed: {}",
                list.name, error
            ));
        }
        let rows: Vec<serde_json::Map<String, Value>> =
            serde_json::from_str(&result.results).unwrap_or_default();
        for row in rows {
            let text = |col: &str| row.get(col).and_then(value_text).unwrap_or_default();
            let target = NotificationTarget {
                name: text("name"),
                to_address: text("to_address"),
                notification_type: text("notification_type").parse().unwrap_or_default(),
            };
            if target.to_address.is_empty() {
                continue;
            }
            let values = match row.get(key) {
                // The list doesn't give this person's values
                None => None,
                Some(value) => Some(value_text(value).into_iter().collect()),
            };
            out.push(RecipientValues { target, values });
        }
    }
    Ok(out)
}

/// A group's parameter set: the filter narrowed to the group's values
pub fn group_params(
    base: &HashMap<String, Value>,
    key: &str,
    group: &RecipientGroup,
    picked_count: usize,
) -> HashMap<String, Value> {
    let values: Vec<String> = group.options.iter().map(|o| o.value.clone()).collect();
    let labels: Vec<String> = group.options.iter().map(|o| o.label.clone()).collect();
    let mut params = base.clone();
    params.insert(key.to_string(), Value::String(sql_list(&values)));
    params.insert(format!("{}_labels", key), Value::from(labels.clone()));
    if group.options.len() < picked_count {
        params.insert(
            TAB_LABEL_PARAM.to_string(),
            Value::String(labels.join(", ")),
        );
    }
    params
}

/// The report's filter summary with this group's values
pub fn group_filters(
    report_filters: &ReportFilters,
    by: &SplitBy,
    group: &RecipientGroup,
) -> ReportFilters {
    let labels: Vec<String> = group.options.iter().map(|o| o.label.clone()).collect();
    let all = group.options.len() == by.options.len();
    ReportFilters {
        params: report_filters.params.clone(),
        summaries: report_filters
            .summaries
            .iter()
            .map(|(name, value)| {
                if name == &by.filter_name && !all {
                    (name.clone(), labels.join(", "))
                } else {
                    (name.clone(), value.clone())
                }
            })
            .collect(),
        split: None,
        per_recipient: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use repository::NotificationType;

    fn person(email: &str, values: Option<&[&str]>) -> RecipientValues {
        RecipientValues {
            target: NotificationTarget {
                name: email.to_string(),
                to_address: email.to_string(),
                notification_type: NotificationType::Email,
            },
            values: values.map(|v| v.iter().map(|s| s.to_string()).collect()),
        }
    }

    fn option(v: &str) -> FilterOption {
        FilterOption {
            value: v.to_string(),
            label: v.to_uppercase(),
        }
    }

    fn emails(group: &RecipientGroup) -> Vec<&str> {
        group
            .recipients
            .iter()
            .map(|r| r.to_address.as_str())
            .collect()
    }

    #[test]
    fn test_group_by_values() {
        let picked = vec![option("malaria"), option("hiv"), option("tb")];
        let (groups, unmatched) = group_by_values(
            vec![
                person("tb1@x", Some(&["tb"])),
                person("tb2@x", Some(&["tb"])),
                // Two rows, one per programme: one email with both
                person("both@x", Some(&["tb"])),
                person("both@x", Some(&["malaria"])),
                // Manager: added by hand, sees everything
                person("manager@x", None),
                // Tag with no matching list
                person("typo@x", Some(&["hvi"])),
                // No tag at all (LEFT JOIN gives null)
                person("none@x", Some(&[])),
            ],
            &picked,
        );
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].options, vec![option("tb")]);
        assert_eq!(emails(&groups[0]), vec!["tb1@x", "tb2@x"]);
        // Report order, not row order
        assert_eq!(groups[1].options, vec![option("malaria"), option("tb")]);
        assert_eq!(emails(&groups[1]), vec!["both@x"]);
        assert_eq!(groups[2].options, picked);
        assert_eq!(emails(&groups[2]), vec!["manager@x"]);
        let missed: Vec<&str> = unmatched.iter().map(|t| t.to_address.as_str()).collect();
        assert_eq!(missed, vec!["typo@x", "none@x"]);
    }

    #[test]
    fn test_only_picked_values() {
        // The report picked TB only: a TB + Malaria person gets TB only
        let (groups, unmatched) = group_by_values(
            vec![
                person("both@x", Some(&["tb", "malaria"])),
                person("malaria@x", Some(&["malaria"])),
            ],
            &[option("tb")],
        );
        assert_eq!(groups.len(), 1);
        assert_eq!(emails(&groups[0]), vec!["both@x"]);
        assert_eq!(unmatched[0].to_address, "malaria@x");
    }

    #[test]
    fn test_group_params() {
        let group = RecipientGroup {
            options: vec![option("malaria"), option("tb")],
            recipients: vec![],
        };
        let base = HashMap::from([("master_list_ids".to_string(), Value::from("'a', 'b', 'c'"))]);
        let params = group_params(&base, "master_list_ids", &group, 3);
        assert_eq!(params["master_list_ids"], "'malaria', 'tb'");
        assert_eq!(params[TAB_LABEL_PARAM], "MALARIA, TB");
        // Everything picked: no label
        let params = group_params(&base, "master_list_ids", &group, 2);
        assert!(params.get(TAB_LABEL_PARAM).is_none());
    }
}
