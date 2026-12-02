//! Runs a scheduled notification as an Excel report: every parameter set's
//! query results go into one workbook, and every recipient gets the same file.

use std::collections::HashMap;

use chrono::{NaiveDateTime, TimeZone, Utc};
use repository::{
    EqualFilter, NotificationAttachmentRow, NotificationAttachmentRowRepository,
    NotificationQueryFilter, NotificationQueryRepository,
};
use serde_json::{json, Value};
use service::{
    notification::enqueue::{
        create_failed_notification_events, create_notification_events, NotificationContext,
        NotificationTarget, TemplateDefinition,
    },
    notification_config::{query::NotificationConfig, recipients::get_notification_targets},
    service_provider::ServiceContext,
};
use util::uuid::uuid;

use crate::{
    excel::{build_workbook, ReportTab},
    filters::{ReportFilters, TAB_LABEL_PARAM},
    parse::ScheduledNotificationPluginConfig,
    query::{get_notification_query_results, NotificationQueryResult},
    NotificationError,
};

pub const XLSX_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

#[derive(Debug, PartialEq)]
pub enum ExcelRunResult {
    Sent,
    Skipped(String),
    Failed(String),
}

pub fn process_excel_report(
    ctx: &ServiceContext,
    notification_config: &NotificationConfig,
    config: &ScheduledNotificationPluginConfig,
    all_params: Vec<HashMap<String, Value>>,
    report_filters: &ReportFilters,
    // Given when each group of people gets its own file
    given_recipients: Option<Vec<NotificationTarget>>,
    now: NaiveDateTime,
) -> Result<ExcelRunResult, NotificationError> {
    let internal = |e: String| NotificationError::InternalError(e);

    // Tabs follow the order the queries were chosen in
    let found = NotificationQueryRepository::new(&ctx.connection)
        .query_by_filter(NotificationQueryFilter::new().id(EqualFilter::equal_any(
            config.notification_query_ids.clone(),
        )))
        .map_err(|e| internal(format!("Unable to get notification queries: {:?}", e)))?;
    let queries: Vec<_> = config
        .notification_query_ids
        .iter()
        .filter_map(|id| found.iter().find(|q| &q.id == id))
        .collect();

    // Everyone gets the same file, so gather recipients from every parameter set first
    let mut recipients: Vec<NotificationTarget> = Vec::new();
    let mut sql_param_sets = Vec::new();
    for params in &all_params {
        let sql_params = serde_json::to_value(params)
            .map_err(|e| internal(format!("Failed to parse sql params data: {:?}", e)))?;
        if given_recipients.is_none() {
            let targets = get_notification_targets(ctx, notification_config, sql_params.clone())
                .map_err(|e| internal(format!("Failed to get notification targets: {:?}", e)))?;
            recipients.extend(targets);
        }
        sql_param_sets.push(sql_params);
    }
    if let Some(given) = given_recipients {
        recipients = given;
    }
    if recipients.is_empty() {
        return Ok(ExcelRunResult::Skipped("No recipients".to_string()));
    }

    let fail = |reason: String| -> Result<ExcelRunResult, NotificationError> {
        log::error!("Not sending {}: {}", config.title, reason);
        create_failed_notification_events(
            ctx,
            Some(notification_config.id.clone()),
            &recipients,
            &config.title,
            &reason,
        )
        .map_err(|e| internal(format!("{:?}", e)))?;
        Ok(ExcelRunResult::Failed(reason))
    };

    let multiple_sets = all_params.len() > 1;
    let mut tabs = Vec::new();
    for (i, (params, sql_params)) in all_params.iter().zip(sql_param_sets).enumerate() {
        let results = match get_notification_query_results(
            ctx,
            sql_params,
            config,
            config.required_query_ids.clone(),
        )? {
            NotificationQueryResult::Success(results) => results,
            // A required query had no rows: its tabs show "No data"
            NotificationQueryResult::Skipped(reason) => {
                log::info!("{}: {}", config.title, reason);
                HashMap::new()
            }
            // Nobody gets a report built on missing data
            NotificationQueryResult::Failed(reason) => return fail(reason),
        };

        let label = tab_label(config, params, i, multiple_sets);
        let filters = tab_filters(params, report_filters);
        for query in &queries {
            let rows = results
                .get(&query.reference_name)
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let (name, title) = match &label {
                Some(label) if queries.len() > 1 => (
                    format!("{} · {}", label, query.name),
                    format!("{} — {}", query.name, label),
                ),
                Some(label) => (label.clone(), format!("{} — {}", query.name, label)),
                None => (query.name.clone(), query.name.clone()),
            };
            tabs.push(ReportTab {
                name,
                title,
                filters: filters.clone(),
                rows,
            });
        }
    }

    let now_utc = Utc.from_utc_datetime(&now);
    let generated_at = now_utc.format("%-d %b %Y %H:%M UTC").to_string();
    let file_name = config.excel_file_name(now_utc);
    let data = match build_workbook(&tabs, &generated_at) {
        Ok(data) => data,
        Err(e) => return fail(format!("Couldn't build the Excel file: {:?}", e)),
    };
    let attachment = NotificationAttachmentRow {
        id: uuid(),
        file_name: file_name.clone(),
        content_type: XLSX_CONTENT_TYPE.to_string(),
        data,
        created_at: Utc::now().naive_utc(),
    };
    NotificationAttachmentRowRepository::new(&ctx.connection)
        .insert_one(&attachment)
        .map_err(|e| internal(format!("Failed to save the Excel file: {:?}", e)))?;

    // Subject and message can use {{ report.* }}, and a single set's parameters
    let mut template_data = match all_params.as_slice() {
        [only] => serde_json::to_value(only).unwrap_or_else(|_| json!({})),
        _ => json!({}),
    };
    template_data["report"] = json!({
        "file_name": file_name,
        "date": now_utc.format("%-d %b %Y").to_string(),
        "generated_at": generated_at,
        "tab_count": tabs.len(),
    });

    create_notification_events(
        ctx,
        Some(notification_config.id.clone()),
        NotificationContext {
            title_template: Some(TemplateDefinition::Template(
                config.subject_template.clone(),
            )),
            body_template: TemplateDefinition::Template(config.body_template.clone()),
            recipients,
            template_data,
            attachment_id: Some(attachment.id),
        },
    )
    .map_err(|e| internal(format!("{:?}", e)))?;

    Ok(ExcelRunResult::Sent)
}

/// Label for a parameter set's tabs, e.g. the store name
fn tab_label(
    config: &ScheduledNotificationPluginConfig,
    params: &HashMap<String, Value>,
    index: usize,
    multiple_sets: bool,
) -> Option<String> {
    // Split by a filter: the picked value's label, e.g. the store name
    if let Some(Value::String(label)) = params.get(TAB_LABEL_PARAM) {
        return Some(label.clone());
    }
    if let Some(value) = config
        .tab_name_parameter
        .as_ref()
        .and_then(|key| params.get(key))
    {
        return Some(value_to_string(value));
    }
    if multiple_sets {
        return Some(format!("Set {}", index + 1));
    }
    None
}

/// Filters shown under each tab's title: the report filters' readable values,
/// or the parameters when there are none
fn tab_filters(
    params: &HashMap<String, Value>,
    report_filters: &ReportFilters,
) -> Vec<(String, String)> {
    if !report_filters.summaries.is_empty() {
        let split = report_filters.split.as_ref();
        return report_filters
            .summaries
            .iter()
            .map(|(name, value)| match (split, params.get(TAB_LABEL_PARAM)) {
                // The tab's own value, not "All (5)"
                (Some(s), Some(Value::String(label))) if &s.filter_name == name => {
                    (name.clone(), label.clone())
                }
                _ => (name.clone(), value.clone()),
            })
            .collect();
    }
    let mut filters: Vec<(String, String)> = params
        .iter()
        .filter(|(k, _)| !k.starts_with('_') && k.as_str() != "filters")
        .map(|(k, v)| (k.clone(), value_to_string(v)))
        .collect();
    filters.sort();
    filters
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}
