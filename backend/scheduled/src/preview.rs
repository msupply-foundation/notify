//! Preview a scheduled notification, or send a test to one person, without
//! sending to its recipients or changing when it next runs.

use std::collections::HashMap;

use chrono::{NaiveDateTime, TimeZone, Utc};
use serde_json::Value;
use service::{
    notification::enqueue::{
        create_notification_events, NotificationContext, NotificationTarget, TemplateDefinition,
    },
    notification_config::{
        parameters::get_notification_parameters, query::NotificationConfig,
        recipients::get_notification_targets,
    },
    service_provider::ServiceContext,
};
use tera::{Context, Tera};

use crate::{
    excel::ReportTab,
    excel_report::{build_excel_report, send_excel_report, ExcelBuildResult},
    filters::{apply_to_parameter_sets, resolve_report_filters, ReportFilters},
    parse::{ReportOutput, ScheduledNotificationPluginConfig},
    query::{get_notification_query_results, NotificationQueryResult},
    NotificationError,
};

/// Prefix on test emails' subjects
pub const TEST_SUBJECT_PREFIX: &str = "[Test] ";

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewMessage {
    pub subject: String,
    pub body: String,
    pub recipients: Vec<NotificationTarget>,
}

#[derive(Debug, Default)]
pub struct Preview {
    /// One per email that would be sent (Excel reports: one, the same for everyone)
    pub messages: Vec<PreviewMessage>,
    /// The data, as tables (Excel: one per tab)
    pub tables: Vec<ReportTab>,
    /// Excel reports: file name and contents
    pub excel: Option<(String, Vec<u8>)>,
    /// Why it would not send, e.g. a query failed
    pub error: Option<String>,
}

/// Fills in a subject or body; `part` names it in errors
fn render(
    part: &str,
    template: &str,
    data: &Value,
    recipient: Option<&NotificationTarget>,
) -> Result<String, String> {
    // No recipients yet: a stand-in, so {{ recipient.name }} still previews
    let stand_in = NotificationTarget {
        name: "(recipient name)".to_string(),
        to_address: "(recipient address)".to_string(),
        notification_type: repository::NotificationType::Email,
    };
    let mut data = data.clone();
    if let Some(obj) = data.as_object_mut() {
        obj.insert(
            "recipient".to_string(),
            serde_json::to_value(recipient.unwrap_or(&stand_in)).unwrap_or_default(),
        );
    }
    let context = Context::from_value(data).map_err(|e| e.to_string())?;
    Tera::one_off(template, &context, false).map_err(|e| template_error(part, &e))
}

/// A template error people can act on, e.g. a misspelt or missing name
fn template_error(part: &str, error: &tera::Error) -> String {
    // The innermost cause says what's wrong; the outer ones only say rendering failed
    let mut cause: &dyn std::error::Error = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    let detail = cause.to_string();
    if let Some(name) = detail
        .strip_prefix("Variable `")
        .and_then(|rest| rest.split('`').next())
    {
        return format!(
            "The {} uses {{{{ {} }}}}, which this report doesn't have. Check the spelling, or pick the query it comes from on the Data tab.",
            part, name
        );
    }
    format!(
        "The {} can't be filled in: {}",
        part,
        detail
            .replace(" while rendering '__tera_one_off'", "")
            .replace("'__tera_one_off'", "the template")
    )
}

/// Parameter sets with the report's filters applied, as a real send would
fn parameter_sets(
    ctx: &ServiceContext,
    notification_config: &NotificationConfig,
    config: &ScheduledNotificationPluginConfig,
    now: NaiveDateTime,
) -> Result<(Vec<HashMap<String, Value>>, ReportFilters), String> {
    let mut sets = get_notification_parameters(ctx, notification_config)
        .map_err(|e| format!("Failed to fetch parameters: {:?}", e))?;
    if sets.is_empty() {
        sets.push(HashMap::new());
    }
    let filters = resolve_report_filters(
        ctx,
        config,
        &notification_config.sql_recipient_list_ids,
        Utc.from_utc_datetime(&now),
    )?;
    let sets = apply_to_parameter_sets(sets, &filters);
    Ok((sets, filters))
}

/// What the notification would send now, without sending it
pub fn preview_scheduled_notification(
    ctx: &ServiceContext,
    notification_config: &NotificationConfig,
    now: NaiveDateTime,
) -> Result<Preview, NotificationError> {
    let config =
        ScheduledNotificationPluginConfig::from_string(&notification_config.configuration_data)?;
    let mut preview = Preview::default();
    let (sets, report_filters) = match parameter_sets(ctx, notification_config, &config, now) {
        Ok(sets) => sets,
        Err(e) => {
            preview.error = Some(e);
            return Ok(preview);
        }
    };

    if config.output == ReportOutput::Excel {
        match build_excel_report(
            ctx,
            notification_config,
            &config,
            sets,
            &report_filters,
            None,
            now,
            false,
        )? {
            ExcelBuildResult::Built(build) => {
                let first = build.recipients.first();
                let subject = render(
                    "subject",
                    &config.subject_template,
                    &build.template_data,
                    first,
                );
                let body = render(
                    "email body",
                    &config.body_template,
                    &build.template_data,
                    first,
                );
                match (subject, body) {
                    (Ok(subject), Ok(body)) => preview.messages.push(PreviewMessage {
                        subject,
                        body,
                        recipients: build.recipients.clone(),
                    }),
                    (Err(e), _) | (_, Err(e)) => preview.error = Some(e),
                }
                preview.tables = build.tabs;
                preview.excel = Some((build.file_name, build.data));
            }
            ExcelBuildResult::Failed { reason, .. } | ExcelBuildResult::Skipped(reason) => {
                preview.error = Some(reason)
            }
        }
        return Ok(preview);
    }

    // Message only: one email per parameter set
    for (i, mut params) in sets.into_iter().enumerate() {
        let sql_params = serde_json::to_value(&params).unwrap_or_default();
        let recipients = get_notification_targets(ctx, notification_config, sql_params.clone())
            .map_err(|e| NotificationError::InternalError(format!("{:?}", e)))?;
        let results = match get_notification_query_results(
            ctx,
            sql_params,
            &config,
            config.required_query_ids.clone(),
        )? {
            NotificationQueryResult::Success(results) => results,
            // Would be skipped: show nothing for this set
            NotificationQueryResult::Skipped(_) => continue,
            NotificationQueryResult::Failed(reason) => {
                preview.error = Some(reason);
                return Ok(preview);
            }
        };
        for (reference, rows) in &results {
            preview.tables.push(ReportTab {
                name: if i == 0 {
                    reference.clone()
                } else {
                    format!("{} ({})", reference, i + 1)
                },
                title: reference.clone(),
                filters: vec![],
                rows: rows.as_array().cloned().unwrap_or_default(),
            });
        }
        params.extend(results);
        let data = serde_json::to_value(&params).unwrap_or_default();
        let first = recipients.first();
        match (
            render("subject", &config.subject_template, &data, first),
            render("email body", &config.body_template, &data, first),
        ) {
            (Ok(subject), Ok(body)) => preview.messages.push(PreviewMessage {
                subject,
                body,
                recipients,
            }),
            (Err(e), _) | (_, Err(e)) => {
                preview.error = Some(e);
                return Ok(preview);
            }
        }
    }
    Ok(preview)
}

/// Sends what the notification would send now to `to` only. Doesn't change the
/// next send and doesn't record failures; returns the number of emails queued.
pub fn send_test_scheduled_notification(
    ctx: &ServiceContext,
    notification_config: &NotificationConfig,
    to: NotificationTarget,
    now: NaiveDateTime,
) -> Result<usize, String> {
    let config =
        ScheduledNotificationPluginConfig::from_string(&notification_config.configuration_data)
            .map_err(|e| format!("{:?}", e))?;
    let (sets, report_filters) = parameter_sets(ctx, notification_config, &config, now)?;
    let subject = format!("{}{}", TEST_SUBJECT_PREFIX, config.subject_template);

    if config.output == ReportOutput::Excel {
        return match build_excel_report(
            ctx,
            notification_config,
            &config,
            sets,
            &report_filters,
            None,
            now,
            false,
        )
        .map_err(|e| format!("{:?}", e))?
        {
            ExcelBuildResult::Built(build) => {
                // Fail now rather than queue an email that can't be rendered
                render("subject", &subject, &build.template_data, Some(&to))?;
                render(
                    "email body",
                    &config.body_template,
                    &build.template_data,
                    Some(&to),
                )?;
                send_excel_report(
                    ctx,
                    &notification_config.id,
                    &config,
                    build,
                    vec![to],
                    subject,
                )
                .map_err(|e| format!("{:?}", e))?;
                Ok(1)
            }
            ExcelBuildResult::Failed { reason, .. } | ExcelBuildResult::Skipped(reason) => {
                Err(reason)
            }
        };
    }

    let mut sent = 0;
    for mut params in sets {
        let sql_params = serde_json::to_value(&params).unwrap_or_default();
        let results = match get_notification_query_results(
            ctx,
            sql_params,
            &config,
            config.required_query_ids.clone(),
        )
        .map_err(|e| format!("{:?}", e))?
        {
            NotificationQueryResult::Success(results) => results,
            NotificationQueryResult::Skipped(_) => continue,
            NotificationQueryResult::Failed(reason) => return Err(reason),
        };
        params.extend(results);
        let data = serde_json::to_value(&params).unwrap_or_default();
        render("subject", &subject, &data, Some(&to))?;
        render("email body", &config.body_template, &data, Some(&to))?;
        create_notification_events(
            ctx,
            Some(notification_config.id.clone()),
            NotificationContext {
                title_template: Some(TemplateDefinition::Template(subject.clone())),
                body_template: TemplateDefinition::Template(config.body_template.clone()),
                recipients: vec![to.clone()],
                template_data: serde_json::to_value(&params).unwrap_or_default(),
                attachment_id: None,
            },
        )
        .map_err(|e| format!("{:?}", e))?;
        sent += 1;
    }
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::{Days, Utc};
    use repository::{
        mock::{
            mock_notification_query_with_no_param_2_rows, mock_notification_query_with_params,
            mock_recipient_list_with_recipient_members_a_and_b, MockDataInserts,
        },
        test_db::setup_all,
        NotificationConfigKind, NotificationEventRowRepository, NotificationType,
    };
    use service::{service_provider::ServiceProvider, test_utils::get_test_settings};

    use super::*;

    fn notification(query_id: String, output: ReportOutput) -> NotificationConfig {
        let config = ScheduledNotificationPluginConfig {
            title: "Stock report".to_string(),
            subject_template: "Stock report".to_string(),
            body_template: match output {
                ReportOutput::Excel => "{{ report.tab_count }} tabs".to_string(),
                ReportOutput::Message => "{{ query2 | length }} rows".to_string(),
            },
            schedule_frequency: "daily".to_string(),
            schedule_start_time: Utc::now().checked_sub_days(Days::new(1)).unwrap(),
            notification_query_ids: vec![query_id],
            output,
            file_name_date_format: "".to_string(),
            ..Default::default()
        };
        NotificationConfig {
            id: "preview".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_list_ids: vec![mock_recipient_list_with_recipient_members_a_and_b().id],
            configuration_data: serde_json::to_string(&config).unwrap(),
            ..Default::default()
        }
    }

    async fn context(name: &str) -> ServiceContext {
        let (_, _, connection_manager, _) = setup_all(
            name,
            MockDataInserts::none()
                .recipients()
                .recipient_lists()
                .recipient_list_members()
                .notification_queries(),
        )
        .await;
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        ServiceContext::new(service_provider).unwrap()
    }

    fn tester() -> NotificationTarget {
        NotificationTarget {
            name: "Admin".to_string(),
            to_address: "admin@example.org".to_string(),
            notification_type: NotificationType::Email,
        }
    }

    #[tokio::test]
    async fn test_preview_sends_nothing() {
        let ctx = context("test_preview_sends_nothing").await;
        let now = Utc::now().naive_utc();
        let repo = NotificationEventRowRepository::new(&ctx.connection);

        // Message only
        let message = notification(
            mock_notification_query_with_no_param_2_rows().id,
            ReportOutput::Message,
        );
        let preview = preview_scheduled_notification(&ctx, &message, now).unwrap();
        assert_eq!(preview.error, None);
        assert_eq!(preview.messages.len(), 1);
        assert_eq!(preview.messages[0].body, "2 rows");
        assert_eq!(preview.messages[0].recipients.len(), 2);
        assert_eq!(preview.tables[0].rows.len(), 2);
        assert!(preview.excel.is_none());

        // Excel: the file is in the preview
        let excel = notification(
            mock_notification_query_with_no_param_2_rows().id,
            ReportOutput::Excel,
        );
        let preview = preview_scheduled_notification(&ctx, &excel, now).unwrap();
        let (file_name, data) = preview.excel.unwrap();
        assert_eq!(file_name, "Stock report.xlsx");
        assert_eq!(&data[0..2], b"PK");
        assert_eq!(preview.tables.len(), 1);

        // A failing query shows its error
        let failing = notification(
            mock_notification_query_with_params().id,
            ReportOutput::Excel,
        );
        let preview = preview_scheduled_notification(&ctx, &failing, now).unwrap();
        assert!(preview
            .error
            .unwrap()
            .contains(&mock_notification_query_with_params().name));

        // Nothing queued, nothing recorded
        assert_eq!(repo.un_sent().unwrap().len(), 0);
        assert_eq!(repo.errors().unwrap().len(), 0);
    }

    #[tokio::test]
    async fn test_send_test_goes_only_to_tester() {
        let ctx = context("test_send_test_goes_only_to_tester").await;
        let now = Utc::now().naive_utc();
        let repo = NotificationEventRowRepository::new(&ctx.connection);

        let excel = notification(
            mock_notification_query_with_no_param_2_rows().id,
            ReportOutput::Excel,
        );
        assert_eq!(
            send_test_scheduled_notification(&ctx, &excel, tester(), now),
            Ok(1)
        );
        let events = repo.un_sent().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].to_address, "admin@example.org");
        assert_eq!(events[0].title, Some("[Test] Stock report".to_string()));
        assert!(events[0].attachment_id.is_some());

        // A template that can't render: error back, nothing sent
        let mut bad = excel.clone();
        let mut config: ScheduledNotificationPluginConfig =
            serde_json::from_str(&bad.configuration_data).unwrap();
        config.body_template = "{{ query2 | length }} rows".to_string();
        bad.configuration_data = serde_json::to_string(&config).unwrap();
        assert!(send_test_scheduled_notification(&ctx, &bad, tester(), now)
            .unwrap_err()
            .contains("{{ query2 }}"));

        // A failing query: error back, nothing sent
        let failing = notification(
            mock_notification_query_with_params().id,
            ReportOutput::Message,
        );
        assert!(send_test_scheduled_notification(&ctx, &failing, tester(), now).is_err());
        assert_eq!(repo.un_sent().unwrap().len(), 1);
        assert_eq!(repo.errors().unwrap().len(), 0);
    }

    #[test]
    fn test_render_without_recipients_and_readable_errors() {
        let data = serde_json::json!({ "stock": [] });
        assert_eq!(
            render("email body", "Hi {{ recipient.name }}", &data, None).unwrap(),
            "Hi (recipient name)"
        );
        let missing = render("subject", "{{ stok | length }}", &data, None).unwrap_err();
        assert!(missing.starts_with("The subject uses {{ stok }}"));
        let broken = render("email body", "{{ stock ", &data, None).unwrap_err();
        assert!(broken.starts_with("The email body can't be filled in"));
        assert!(!broken.contains("__tera_one_off"));
    }
}
