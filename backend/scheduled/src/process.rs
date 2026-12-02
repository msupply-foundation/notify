use std::collections::HashMap;

use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use repository::{NotificationConfigKind, NotificationConfigRowRepository};
use service::{
    notification::enqueue::{
        create_failed_notification_events, create_notification_events, notification_link,
        queue_admin_alert, NotificationContext, NotificationTarget, TemplateDefinition,
    },
    notification_config::{
        parameters::get_notification_parameters, query::NotificationConfig,
        recipients::get_notification_targets,
    },
    service_provider::ServiceContext,
};

use crate::{
    excel_report::{process_excel_report, ExcelRunResult},
    filters::{apply_to_parameter_sets, resolve_report_filters, ReportFilters},
    parse::{ReportOutput, ScheduledNotificationPluginConfig},
    per_recipient::{group_by_values, group_filters, group_params, recipients_with_values},
    query::get_notification_query_results,
    NotificationError,
};

/// A run this many hours after it was due counts as late
const LATE_RUN_HOURS: i64 = 1;

pub fn process_scheduled_notifications(
    ctx: &ServiceContext,
    current_time: NaiveDateTime,
) -> Result<usize, NotificationError> {
    log::info!("Processing scheduled notifications due at {}", current_time);

    // Check if any scheduled notifications are due according to the database
    let scheduled_notifications = ctx
        .service_provider
        .notification_config_service
        .find_all_due_by_kind(ctx, NotificationConfigKind::Scheduled, current_time)
        .map_err(|e| NotificationError::InternalError(format!("{:?}", e)))?;
    let notifications_processed = scheduled_notifications.len();
    let mut successful_notification_configs = 0;
    let mut created_notifications = 0;
    let mut errored_notifications = 0;
    let mut skipped_notifications = 0;
    for scheduled_notification in scheduled_notifications {
        let start_time = Utc::now();
        let notification_name = scheduled_notification.title.clone();
        log::info!(
            "Processing scheduled notification: {} - {}",
            scheduled_notification.title,
            scheduled_notification.id,
        );

        match try_process_scheduled_notifications(ctx, scheduled_notification, current_time) {
            Err(e) => {
                log::error!("{:?}", e);
                errored_notifications += 1;
            }
            Ok(processing_result) => {
                log::info!(
                    "Processing result: skipped {}, notifications created {}, failed {}",
                    processing_result.skipped_count,
                    processing_result.notifications_created,
                    processing_result.failed_count
                );
                successful_notification_configs += 1;
                created_notifications += processing_result.notifications_created;
                skipped_notifications += processing_result.skipped_count;
            }
        }
        let end_time = Utc::now();
        log::info!(
            "Processed {} Notification Config in {}s",
            notification_name,
            (end_time - start_time).num_seconds()
        );
    }
    // Return the number of notifications processed
    log::info!(
        "Processed {} out of {} scheduled configs, notifications created {}, skipped {} and errored {}",
        successful_notification_configs,
        notifications_processed,
        created_notifications,
        skipped_notifications,
        errored_notifications
    );
    Ok(notifications_processed)
}

/// One group of people's run, when each person sees only their own values
struct PersonalRun {
    params: HashMap<String, serde_json::Value>,
    filters: ReportFilters,
    recipients: Vec<NotificationTarget>,
}

#[derive(Debug, PartialEq)]
struct ProcessingResult {
    skipped_count: usize,
    notifications_created: usize,
    failed_count: usize,
}

fn try_process_scheduled_notifications(
    ctx: &ServiceContext,
    scheduled_notification: NotificationConfig,
    now: NaiveDateTime,
) -> Result<ProcessingResult, NotificationError> {
    let mut notification_result = ProcessingResult {
        skipped_count: 0,
        notifications_created: 0,
        failed_count: 0,
    };

    // Load the notification config
    let config =
        ScheduledNotificationPluginConfig::from_string(&scheduled_notification.configuration_data)?;

    let previous_due_datetime = scheduled_notification.next_due_datetime;

    // Get next notification due date
    let next_due_datetime = config.next_due_date(DateTime::from_utc(now, Utc))?;

    // Update the last_checked time and next_check time
    // We do this before checking if the notification is due so that if the notification is skipped, we still set a good next check time
    NotificationConfigRowRepository::new(&ctx.connection)
        .set_last_run_by_id(
            &scheduled_notification.id,
            now,
            Some(next_due_datetime.naive_utc()),
        )
        .map_err(|e| NotificationError::InternalError(format!("{:?}", e)))?;

    // Should notification run ?
    let previous_due_datetime = match previous_due_datetime {
        Some(dt) => dt,
        None => {
            log::info!(
                "No previous due time for scheduled notification {}, setting to {}",
                scheduled_notification.id,
                next_due_datetime
            );

            notification_result.skipped_count += 1;

            return Ok(notification_result);
        }
    };

    if previous_due_datetime > now {
        log::info!(
            "Scheduled notification {} is not due yet (previous due: {}, now: {}), skipping",
            scheduled_notification.id,
            previous_due_datetime,
            now
        );

        notification_result.skipped_count += 1;

        return Ok(notification_result);
    }

    // Much later than due (e.g. Notify was stopped): tell the admin, then send now
    let late_by = now - previous_due_datetime;
    if late_by > chrono::Duration::hours(LATE_RUN_HOURS) {
        let config_id = Some(scheduled_notification.id.clone());
        let body = format!(
            "The scheduled report **{title}** was due at {due} UTC but ran at {now} UTC, \
about {hours} hours late. Notify may have been stopped or unable to run.\n\n\
It has been sent now. Any sends that were due in between were skipped.\n\n{link}",
            title = config.title,
            due = previous_due_datetime.format("%-d %b %Y %H:%M"),
            now = now.format("%-d %b %Y %H:%M"),
            hours = late_by.num_hours(),
            link = notification_link(ctx, &config_id),
        );
        if let Err(e) = queue_admin_alert(
            ctx,
            &config_id,
            format!("Report ran late: {}", config.title),
            body,
        ) {
            log::error!("Couldn't queue late-run alert: {:?}", e);
        }
    }

    // From here the report is running: a failure is recorded and alerted
    match run_due_notification(
        ctx,
        &scheduled_notification,
        &config,
        &mut notification_result,
        now,
    ) {
        Ok(()) => {}
        Err(e) => {
            let reason = match e {
                NotificationError::InternalError(s) => s,
                other => format!("{:?}", other),
            };
            log::error!("{} couldn't run: {}", config.title, reason);
            create_failed_notification_events(
                ctx,
                Some(scheduled_notification.id.clone()),
                &[],
                &config.title,
                &format!("The report couldn't run: {}", reason),
            )
            .map_err(|e| NotificationError::InternalError(format!("{:?}", e)))?;
            notification_result.failed_count += 1;
        }
    }

    Ok(notification_result)
}

/// Runs a due notification's parameter sets; any error is a failed run
fn run_due_notification(
    ctx: &ServiceContext,
    scheduled_notification: &NotificationConfig,
    config: &ScheduledNotificationPluginConfig,
    notification_result: &mut ProcessingResult,
    now: NaiveDateTime,
) -> Result<(), NotificationError> {
    let param_results = get_notification_parameters(ctx, scheduled_notification);
    let mut all_params = match param_results {
        Ok(val) => val,
        Err(e) => {
            return Err(NotificationError::InternalError(format!(
                "Failed to fetch parameters: {:?}",
                e
            )))
        }
    };

    if all_params.len() == 0 {
        // If no parameters are provided, create a single empty parameter set
        all_params = vec![HashMap::new()];
    }

    // Report filters: worked out at send time, so "All" includes new values
    let report_filters = match resolve_report_filters(
        ctx,
        config,
        &scheduled_notification.sql_recipient_list_ids,
        Utc.from_utc_datetime(&now),
    ) {
        Ok(filters) => filters,
        Err(reason) => {
            log::error!("Not sending {}: {}", config.title, reason);
            let mut recipients = Vec::new();
            for params in &all_params {
                let sql_params = serde_json::to_value(params).unwrap_or_default();
                if let Ok(targets) =
                    get_notification_targets(ctx, scheduled_notification, sql_params)
                {
                    recipients.extend(targets);
                }
            }
            create_failed_notification_events(
                ctx,
                Some(scheduled_notification.id.clone()),
                &recipients,
                &config.title,
                &reason,
            )
            .map_err(|e| NotificationError::InternalError(format!("{:?}", e)))?;
            notification_result.failed_count += 1;
            return Ok(());
        }
    };
    let all_params = apply_to_parameter_sets(all_params, &report_filters);

    // Each person sees only their own values: one run per group of people
    let groups = match &report_filters.per_recipient {
        None => None,
        Some(by) => {
            let mut runs = Vec::new();
            for base in &all_params {
                let people =
                    match recipients_with_values(ctx, scheduled_notification, base, &by.key) {
                        Ok(people) => people,
                        Err(reason) => {
                            log::error!("Not sending {}: {}", config.title, reason);
                            notification_result.failed_count += 1;
                            continue;
                        }
                    };
                let (groups, unmatched) = group_by_values(people, &by.options);
                for target in unmatched {
                    log::warn!(
                        "{}: {} has no {} picked for this report, so gets nothing",
                        config.title,
                        target.to_address,
                        by.filter_name
                    );
                }
                for group in groups {
                    runs.push(PersonalRun {
                        params: group_params(base, &by.key, &group, by.options.len()),
                        filters: group_filters(&report_filters, by, &group),
                        recipients: group.recipients,
                    });
                }
            }
            Some(runs)
        }
    };

    if config.output == ReportOutput::Excel {
        let results = match groups {
            None => vec![process_excel_report(
                ctx,
                scheduled_notification,
                config,
                all_params,
                &report_filters,
                None,
                now,
            )?],
            Some(runs) => {
                let mut results = Vec::new();
                for run in runs {
                    results.push(process_excel_report(
                        ctx,
                        scheduled_notification,
                        config,
                        vec![run.params],
                        &run.filters,
                        Some(run.recipients),
                        now,
                    )?);
                }
                results
            }
        };
        for result in results {
            match result {
                ExcelRunResult::Sent => notification_result.notifications_created += 1,
                ExcelRunResult::Skipped(reason) => {
                    log::info!("Skipping notification: {}", reason);
                    notification_result.skipped_count += 1;
                }
                ExcelRunResult::Failed(_) => notification_result.failed_count += 1,
            }
        }
        return Ok(());
    }

    let runs: Vec<(
        HashMap<String, serde_json::Value>,
        Option<Vec<NotificationTarget>>,
    )> = match groups {
        None => all_params.into_iter().map(|p| (p, None)).collect(),
        Some(runs) => runs
            .into_iter()
            .map(|r| (r.params, Some(r.recipients)))
            .collect(),
    };

    for (mut template_params, given_recipients) in runs {
        // Put sql queries and appropriate data into Json Value for template
        let sql_params = serde_json::to_value(&template_params).map_err(|e| {
            NotificationError::InternalError(format!("Failed to parse sql params data: {:?}", e))
        })?;

        log::info!("Processing parameter set: {}", sql_params);

        // Get the recipients
        let notification_targets = match given_recipients {
            Some(given) => given,
            None => get_notification_targets(ctx, scheduled_notification, sql_params.clone())
                .map_err(|e| {
                    NotificationError::InternalError(format!(
                        "Failed to get notification targets: {:?}",
                        e
                    ))
                })?,
        };

        // If there are no recipients, skip this parameter set
        if notification_targets.is_empty() {
            log::info!("No notification targets, skipping");
            notification_result.skipped_count += 1;
            continue;
        }

        let sql_query_parameters = get_notification_query_results(
            ctx,
            sql_params,
            config,
            config.required_query_ids.clone(),
        )?;

        // If any required queries were skipped, skip this notification
        let sql_query_parameters = match sql_query_parameters {
            crate::query::NotificationQueryResult::Success(results) => results,
            crate::query::NotificationQueryResult::Skipped(reason) => {
                log::info!("Skipping notification: {}", reason);
                notification_result.skipped_count += 1;
                continue;
            }
            crate::query::NotificationQueryResult::Failed(reason) => {
                log::error!("Not sending {}: {}", config.title, reason);
                create_failed_notification_events(
                    ctx,
                    Some(scheduled_notification.id.clone()),
                    &notification_targets,
                    &config.title,
                    &reason,
                )
                .map_err(|e| NotificationError::InternalError(format!("{:?}", e)))?;
                notification_result.failed_count += 1;
                continue;
            }
        };

        // Template data should include the notification config parameters, plus the results of any queries
        template_params.extend(sql_query_parameters);

        let template_data = serde_json::to_value(template_params).map_err(|e| {
            NotificationError::InternalError(format!("Failed to parse template data: {:?}", e))
        })?;

        // Send the notification
        let notification = NotificationContext {
            title_template: Some(TemplateDefinition::Template(
                config.subject_template.clone(),
            )),
            body_template: TemplateDefinition::Template(config.body_template.clone()),
            template_data: template_data,
            recipients: notification_targets,
            attachment_id: None,
        };

        create_notification_events(ctx, Some(scheduled_notification.id.clone()), notification)
            .map_err(|e| NotificationError::InternalError(format!("{:?}", e)))?;
        notification_result.notifications_created += 1;
    }

    Ok(())
}

#[cfg(test)]
mod test {

    use std::sync::Arc;

    use chrono::Days;
    use repository::mock::{
        mock_notification_query_with_params, mock_recipient_a,
        mock_recipient_list_with_recipient_members_a_and_b, mock_sql_recipient_list_with_no_param,
        mock_sql_recipient_list_with_param,
    };
    use repository::NotificationEventRowRepository;
    use repository::{mock::MockDataInserts, test_db::setup_all};
    use service::test_utils::email_test::send_test_emails;
    use service::test_utils::get_test_settings;

    use service::service_provider::ServiceProvider;
    use service::test_utils::telegram_test::send_test_notifications;

    use super::*;

    #[tokio::test]
    async fn test_process_scheduled_notifications() {
        let (_, _, connection_manager, _) =
            setup_all("process_scheduled_notifications", MockDataInserts::none()).await;

        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));

        // Check it runs with no scheduled notifications
        let result = process_scheduled_notifications(
            &ServiceContext::new(service_provider).unwrap(),
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();

        assert_eq!(result, 0);

        // TODO: More tests!

        // Test that it runs with a scheduled notification with no due date
        // Test that it skips a scheduled notification with a due date in the future
        // Test that it runs a scheduled notification with a due date in the past
    }

    // Test that we get a notification when we have a recipient list configured
    #[tokio::test]
    async fn test_try_process_scheduled_notifications_with_recipient_list() {
        let (_, _, connection_manager, _) = setup_all(
            "test_try_process_scheduled_notifications_with_recipient_list",
            MockDataInserts::none()
                .recipients()
                .recipient_lists()
                .recipient_list_members(),
        )
        .await;

        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));

        let service_context = ServiceContext::new(service_provider).unwrap();

        // Daily Scheduled Notification that started this time yesterday
        let sch_config = ScheduledNotificationPluginConfig {
            body_template: "TestTemplate - Markdown \n- item 1\n- item 2".to_string(),
            subject_template: "TestSubject - Recipient List - Markdown".to_string(),
            schedule_frequency: "daily".to_string(),
            schedule_start_time: Utc::now().checked_sub_days(Days::new(1)).unwrap(),
            ..Default::default()
        };

        // Create a notification config with a recipient list
        let notification_config = NotificationConfig {
            id: "notification_config_1".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_ids: vec![],
            recipient_list_ids: vec![mock_recipient_list_with_recipient_members_a_and_b().id],
            sql_recipient_list_ids: vec![],
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };

        // Try to process the notification (Should be due now)
        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config,
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();

        assert_eq!(
            result,
            ProcessingResult {
                skipped_count: 0,
                notifications_created: 1,
                failed_count: 0
            }
        );

        // Query the database to check that we have a notification events for each recipient
        let repo = NotificationEventRowRepository::new(&service_context.connection);
        let notification_events = repo.un_sent().unwrap();

        assert_eq!(notification_events.len(), 2);

        send_test_notifications(&service_context).await;
    }

    // Test that we get a notification when we have a recipient configured
    #[tokio::test]
    async fn test_try_process_scheduled_notifications_with_recipient() {
        let (_, _, connection_manager, _) = setup_all(
            "test_try_process_scheduled_notifications_with_recipient",
            MockDataInserts::none().recipients(),
        )
        .await;

        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));

        let service_context = ServiceContext::new(service_provider).unwrap();

        // Daily Scheduled Notification that started this time yesterday
        let sch_config = ScheduledNotificationPluginConfig {
            body_template: "TestTemplate".to_string(),
            subject_template: "TestSubject".to_string(),
            schedule_frequency: "daily".to_string(),
            schedule_start_time: Utc::now().checked_sub_days(Days::new(1)).unwrap(),
            ..Default::default()
        };

        // Create a notification config with a recipient list
        let notification_config = NotificationConfig {
            id: "notification_config_1".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_ids: vec![mock_recipient_a().id],
            recipient_list_ids: vec![],
            sql_recipient_list_ids: vec![],
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };

        // Try to process the notification (Should be due now)
        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config,
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();

        assert_eq!(
            result,
            ProcessingResult {
                skipped_count: 0,
                notifications_created: 1,
                failed_count: 0
            }
        );

        // Query the database to check that we have a notification events for the 1 configured recipient
        let repo = NotificationEventRowRepository::new(&service_context.connection);
        let notification_events = repo.un_sent().unwrap();

        assert_eq!(notification_events.len(), 1);
    }

    // Test that we get a notification when we have a sql recipient list configured
    #[tokio::test]
    async fn test_try_process_scheduled_notifications_with_sql_recipients() {
        let (_, _, connection_manager, _) = setup_all(
            "test_try_process_scheduled_notifications_with_sql_recipients",
            MockDataInserts::none().sql_recipient_lists(),
        )
        .await;

        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));

        let service_context = ServiceContext::new(service_provider).unwrap();

        // Daily Scheduled Notification that started this time yesterday
        let sch_config = ScheduledNotificationPluginConfig {
            body_template: "TestTemplate".to_string(),
            subject_template: "TestSubject".to_string(),
            schedule_frequency: "daily".to_string(),
            schedule_start_time: Utc::now().checked_sub_days(Days::new(1)).unwrap(),
            ..Default::default()
        };

        // Create a notification config with 2 sql recipient lists
        let notification_config = NotificationConfig {
            id: "notification_config_1".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_ids: vec![],
            recipient_list_ids: vec![],
            sql_recipient_list_ids: vec![
                mock_sql_recipient_list_with_no_param().id,
                mock_sql_recipient_list_with_param().id,
            ],
            parameters: "[{\"email_address\":\"test-user@example.com\"}]".to_string(),
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };

        // Try to process the notification (Should be due now)
        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config,
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();

        assert_eq!(
            result,
            ProcessingResult {
                skipped_count: 0,
                notifications_created: 1,
                failed_count: 0
            }
        );

        // Query the database to check that we have a notification events
        let repo = NotificationEventRowRepository::new(&service_context.connection);
        let notification_events = repo.un_sent().unwrap();

        assert_eq!(notification_events.len(), 2);
    }

    // Test that we get a notification when we have a sql recipient list & notification query
    #[tokio::test]
    async fn test_try_process_scheduled_notifications_with_queries() {
        let (_, _, connection_manager, _) = setup_all(
            "test_try_process_scheduled_notifications_with_queries",
            MockDataInserts::none()
                .sql_recipient_lists()
                .notification_queries(),
        )
        .await;

        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));

        let service_context = ServiceContext::new(service_provider).unwrap();

        // Daily Scheduled Notification that started this time yesterday
        let sch_config = ScheduledNotificationPluginConfig {
            body_template: "Sensor Limit {{ sensor_limit }}, Latest Temperature: {{ latest_temperature }}, is over limit ? {{ query1.0.is_above_limit }}".to_string(),
            subject_template: "Sensor Data".to_string(),
            schedule_frequency: "daily".to_string(),
            schedule_start_time: Utc::now().checked_sub_days(Days::new(1)).unwrap(),
            notification_query_ids: vec![mock_notification_query_with_params().id],
            ..Default::default()
        };

        // Create a notification config with 2 sql recipient lists
        let notification_config = NotificationConfig {
            id: "notification_config_1".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_ids: vec![],
            recipient_list_ids: vec![],
            sql_recipient_list_ids: vec![
                mock_sql_recipient_list_with_no_param().id,
                mock_sql_recipient_list_with_param().id,
            ],
            parameters: "[{\"email_address\":\"test-user@example.com\",\"sensor_limit\":\"8\",\"latest_temperature\":\"8.5\"}]".to_string(),
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };

        // Try to process the notification (Should be due now)
        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config,
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();

        assert_eq!(
            result,
            ProcessingResult {
                skipped_count: 0,
                notifications_created: 1,
                failed_count: 0
            }
        );

        // Query the database to check that we have a notification events
        let repo = NotificationEventRowRepository::new(&service_context.connection);
        let notification_events = repo.un_sent().unwrap();

        assert_eq!(notification_events.len(), 2);

        assert_eq!(
            notification_events[0].message,
            "Sensor Limit 8, Latest Temperature: 8.5, is over limit ? true"
        );

        send_test_notifications(&service_context).await;
        send_test_emails(&service_context);
    }

    // Test that we don't send notifications if template fails to render
    #[tokio::test]
    async fn test_try_process_scheduled_notifications_with_template_error() {
        let (_, _, connection_manager, _) = setup_all(
            "test_try_process_scheduled_notifications_with_template_error",
            MockDataInserts::none()
                .sql_recipient_lists()
                .notification_queries(),
        )
        .await;

        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));

        let service_context = ServiceContext::new(service_provider).unwrap();

        // Daily Scheduled Notification that started this time yesterday
        let sch_config = ScheduledNotificationPluginConfig {
            body_template: "Sensor Limit {{ sensor_limit }}, Latest Temperature: {{ latest_temperature }}, is over limit ? {{ query1.is_above_limit }}".to_string(), // This will cause a template render error, Need to get the first query row with .0
            subject_template: "Sensor Data".to_string(),
            schedule_frequency: "daily".to_string(),
            schedule_start_time: Utc::now().checked_sub_days(Days::new(1)).unwrap(),
            notification_query_ids: vec![mock_notification_query_with_params().id],
            ..Default::default()
        };

        // Create a notification config with 2 sql recipient lists
        let notification_config = NotificationConfig {
            id: "notification_config_1".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_ids: vec![],
            recipient_list_ids: vec![],
            sql_recipient_list_ids: vec![
                mock_sql_recipient_list_with_no_param().id,
                mock_sql_recipient_list_with_param().id,
            ],
            parameters: "[{\"email_address\":\"test-user@example.com\",\"sensor_limit\":\"8\",\"latest_temperature\":\"8.5\"}]".to_string(),
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };

        // Try to process the notification (Should be due now)
        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config,
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();

        assert_eq!(
            result,
            ProcessingResult {
                skipped_count: 0,
                notifications_created: 1,
                failed_count: 0
            }
        ); // Should be skipped due to template error

        // Query the database to check that we have no unsent notification events (There is a template error so nothing should be sent!)
        let repo = NotificationEventRowRepository::new(&service_context.connection);
        let notification_events = repo.un_sent().unwrap();

        assert_eq!(notification_events.len(), 0);
    }

    // A failing query must not send anything, and must record why for each recipient
    #[tokio::test]
    async fn test_try_process_scheduled_notifications_with_failing_query() {
        let (_, _, connection_manager, _) = setup_all(
            "test_try_process_scheduled_notifications_with_failing_query",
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
        let service_context = ServiceContext::new(service_provider).unwrap();

        // The query needs parameters we don't provide, so it fails
        let sch_config = ScheduledNotificationPluginConfig {
            title: "Failing report".to_string(),
            body_template: "{{ query1 }}".to_string(),
            subject_template: "Failing report".to_string(),
            schedule_frequency: "daily".to_string(),
            schedule_start_time: Utc::now().checked_sub_days(Days::new(1)).unwrap(),
            notification_query_ids: vec![mock_notification_query_with_params().id],
            ..Default::default()
        };

        let notification_config = NotificationConfig {
            id: "notification_config_failing_query".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_list_ids: vec![mock_recipient_list_with_recipient_members_a_and_b().id],
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };

        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config,
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();

        assert_eq!(
            result,
            ProcessingResult {
                skipped_count: 0,
                notifications_created: 0,
                failed_count: 1
            }
        );

        let repo = NotificationEventRowRepository::new(&service_context.connection);
        assert_eq!(repo.un_sent().unwrap().len(), 0);

        let failed = repo.errors().unwrap();
        assert_eq!(failed.len(), 2);
        for event in failed {
            assert_eq!(event.status, repository::NotificationEventStatus::Failed);
            assert_eq!(event.title, Some("Failing report".to_string()));
            assert_eq!(
                event.notification_config_id,
                Some("notification_config_failing_query".to_string())
            );
            assert!(event
                .error_message
                .unwrap()
                .contains(&mock_notification_query_with_params().name));
        }
    }

    fn excel_config(query_id: String) -> ScheduledNotificationPluginConfig {
        ScheduledNotificationPluginConfig {
            title: "Stock report".to_string(),
            subject_template: "{{ report.file_name }}".to_string(),
            body_template: "Attached: {{ report.tab_count }} tabs".to_string(),
            schedule_frequency: "daily".to_string(),
            schedule_start_time: Utc::now().checked_sub_days(Days::new(1)).unwrap(),
            notification_query_ids: vec![query_id],
            output: crate::parse::ReportOutput::Excel,
            file_name_date_format: "".to_string(),
            tab_name_parameter: Some("store_name".to_string()),
            ..Default::default()
        }
    }

    // Two stores and two recipients: one file, one email each, both with the file
    #[tokio::test]
    async fn test_try_process_scheduled_notifications_excel() {
        let (_, _, connection_manager, _) = setup_all(
            "test_try_process_scheduled_notifications_excel",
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
        let service_context = ServiceContext::new(service_provider).unwrap();

        let sch_config =
            excel_config(repository::mock::mock_notification_query_with_no_param_2_rows().id);
        let notification_config = NotificationConfig {
            id: "excel_config".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_list_ids: vec![mock_recipient_list_with_recipient_members_a_and_b().id],
            parameters: r#"[{"store_name":"Central"},{"store_name":"Island"}]"#.to_string(),
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };

        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config,
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();
        assert_eq!(
            result,
            ProcessingResult {
                skipped_count: 0,
                notifications_created: 1,
                failed_count: 0
            }
        );

        let events = NotificationEventRowRepository::new(&service_context.connection)
            .un_sent()
            .unwrap();
        assert_eq!(events.len(), 2);
        let attachment_id = events[0].attachment_id.clone().unwrap();
        assert!(events
            .iter()
            .all(|e| e.attachment_id.as_ref() == Some(&attachment_id)));
        assert_eq!(events[0].title, Some("Stock report.xlsx".to_string()));
        assert_eq!(events[0].message, "Attached: 2 tabs");

        let attachment =
            repository::NotificationAttachmentRowRepository::new(&service_context.connection)
                .find_one_by_id(&attachment_id)
                .unwrap()
                .unwrap();
        assert_eq!(attachment.file_name, "Stock report.xlsx");
        assert_eq!(&attachment.data[0..2], b"PK");
    }

    // A failing query in Excel mode: no file, and a failed event per recipient
    #[tokio::test]
    async fn test_try_process_scheduled_notifications_excel_failing_query() {
        let (_, _, connection_manager, _) = setup_all(
            "test_try_process_scheduled_notifications_excel_failing_query",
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
        let service_context = ServiceContext::new(service_provider).unwrap();

        // This query needs parameters the sets don't have, so it fails
        let sch_config = excel_config(mock_notification_query_with_params().id);
        let notification_config = NotificationConfig {
            id: "excel_config_failing".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_list_ids: vec![mock_recipient_list_with_recipient_members_a_and_b().id],
            parameters: r#"[{"store_name":"Central"}]"#.to_string(),
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };

        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config,
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();
        assert_eq!(
            result,
            ProcessingResult {
                skipped_count: 0,
                notifications_created: 0,
                failed_count: 1
            }
        );

        let repo = NotificationEventRowRepository::new(&service_context.connection);
        assert_eq!(repo.un_sent().unwrap().len(), 0);
        let failed = repo.errors().unwrap();
        assert_eq!(failed.len(), 2);
        assert!(failed.iter().all(|e| e.attachment_id.is_none()));
    }

    // Linked filters, split by store: one tab per store in the chosen district
    #[tokio::test]
    async fn test_try_process_scheduled_notifications_excel_with_filters() {
        use repository::{
            FilterType, NotificationFilterRow, NotificationFilterRowRepository,
            NotificationQueryRow, NotificationQueryRowRepository,
        };
        use service::notification_filter::FilterSelection;

        let (_, _, connection_manager, _) = setup_all(
            "test_try_process_scheduled_notifications_excel_with_filters",
            MockDataInserts::none()
                .recipients()
                .recipient_lists()
                .recipient_list_members(),
        )
        .await;
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let service_context = ServiceContext::new(service_provider).unwrap();
        let connection = &service_context.connection;

        let filter =
            |id: &str, key: &str, query: &str, parent: Option<&str>| NotificationFilterRow {
                id: id.to_string(),
                name: id.to_string(),
                key: key.to_string(),
                filter_type: FilterType::List,
                options_query: query.to_string(),
                multi_select: true,
                parent_filter_id: parent.map(|p| p.to_string()),
                ..Default::default()
            };
        let filters = NotificationFilterRowRepository::new(connection);
        filters
            .insert_one(&filter(
                "District",
                "district_ids",
                "SELECT * FROM (VALUES ('n', 'North'), ('s', 'South')) AS t(value, label)",
                None,
            ))
            .unwrap();
        filters
            .insert_one(&filter(
                "Store",
                "store_ids",
                "SELECT value, label FROM (VALUES ('a', 'Store A', 'n'), ('b', 'O''Brien', 'n'), ('c', 'Store C', 's')) AS t(value, label, district) WHERE district IN ({{ district_ids }})",
                Some("District"),
            ))
            .unwrap();
        // The report query only uses the store filter
        NotificationQueryRowRepository::new(connection)
            .insert_one(&NotificationQueryRow {
                id: "stock".to_string(),
                name: "Stock".to_string(),
                reference_name: "stock".to_string(),
                query: "SELECT store, soh FROM (VALUES ('a', 10), ('b', 20), ('c', 30)) AS t(store, soh) WHERE store IN ({{ store_ids }})".to_string(),
                ..Default::default()
            })
            .unwrap();

        let mut sch_config = excel_config("stock".to_string());
        sch_config.tab_name_parameter = None;
        sch_config.body_template = "{{ report.tab_count }} tabs".to_string();
        sch_config.split_by_filter_id = Some("Store".to_string());
        sch_config.filter_selections = HashMap::from([(
            "District".to_string(),
            FilterSelection {
                all: false,
                values: vec!["n".to_string()],
            },
        )]);
        let notification_config = NotificationConfig {
            id: "excel_filters".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_list_ids: vec![mock_recipient_list_with_recipient_members_a_and_b().id],
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };

        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config.clone(),
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();
        assert_eq!(result.notifications_created, 1);

        let events = NotificationEventRowRepository::new(connection)
            .un_sent()
            .unwrap();
        assert_eq!(events.len(), 2);
        // Store A and O'Brien (North); Store C is in the South
        assert_eq!(events[0].message, "2 tabs");

        // A broken options query fails the run instead of sending
        filters
            .update_one(&filter("District", "district_ids", "SELECT nope", None))
            .unwrap();
        let result = try_process_scheduled_notifications(
            &service_context,
            NotificationConfig {
                id: "excel_filters_broken".to_string(),
                ..notification_config
            },
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();
        assert_eq!(result.failed_count, 1);
        let failed = NotificationEventRowRepository::new(connection)
            .errors()
            .unwrap();
        assert_eq!(failed.len(), 2);
        assert!(failed[0]
            .error_message
            .as_ref()
            .unwrap()
            .contains("District"));
    }

    // A failing query alerts the failure contact once, and a late run is reported
    #[tokio::test]
    async fn test_failure_and_late_run_alerts() {
        let (_, _, connection_manager, _) = setup_all(
            "test_failure_and_late_run_alerts",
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
        let service_context = ServiceContext::new(service_provider).unwrap();
        let repo = NotificationEventRowRepository::new(&service_context.connection);

        let sch_config = ScheduledNotificationPluginConfig {
            title: "Stock report".to_string(),
            body_template: "{{ query1 }}".to_string(),
            subject_template: "Stock report".to_string(),
            schedule_frequency: "daily".to_string(),
            schedule_start_time: Utc::now().checked_sub_days(Days::new(1)).unwrap(),
            notification_query_ids: vec![mock_notification_query_with_params().id],
            failure_alert_email: Some("admin@example.org".to_string()),
            ..Default::default()
        };
        let now = chrono::Utc::now().naive_utc();
        let notification_config = NotificationConfig {
            id: "alerts".to_string(),
            kind: NotificationConfigKind::Scheduled,
            recipient_list_ids: vec![mock_recipient_list_with_recipient_members_a_and_b().id],
            // 3 hours late
            next_due_datetime: Some(now - chrono::Duration::hours(3)),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };
        // The config row must exist for the alert to find its failure contact
        repository::NotificationConfigRowRepository::new(&service_context.connection)
            .insert_one(&repository::NotificationConfigRow {
                id: notification_config.id.clone(),
                title: "Stock report".to_string(),
                kind: NotificationConfigKind::Scheduled,
                configuration_data: notification_config.configuration_data.clone(),
                parameters: "[]".to_string(),
                recipient_ids: "[]".to_string(),
                recipient_list_ids: "[]".to_string(),
                sql_recipient_list_ids: "[]".to_string(),
                ..Default::default()
            })
            .unwrap();

        let result =
            try_process_scheduled_notifications(&service_context, notification_config, now)
                .unwrap();
        assert_eq!(result.failed_count, 1);

        // Two failed events (the recipients) and two alerts to the admin, queued
        assert_eq!(repo.errors().unwrap().len(), 2);
        let alerts = repo.un_sent().unwrap();
        assert_eq!(alerts.len(), 2);
        assert!(alerts.iter().all(|a| a.to_address == "admin@example.org"));
        let titles: Vec<String> = alerts.iter().filter_map(|a| a.title.clone()).collect();
        assert!(titles.contains(&"Report ran late: Stock report".to_string()));
        assert!(titles.contains(&"Report failed: Stock report".to_string()));
        let failed = alerts
            .iter()
            .find(|a| a.title.as_deref() == Some("Report failed: Stock report"))
            .unwrap();
        assert!(failed.message.contains("Who missed it (2)"));
        assert!(failed.message.contains("notification_query_with_params"));
        assert!(failed.message.contains("/notifications/scheduled/alerts"));
    }

    // A run that can't start (bad parameters) is recorded and alerted
    #[tokio::test]
    async fn test_run_that_cannot_start_is_recorded() {
        let (_, _, connection_manager, _) = setup_all(
            "test_run_that_cannot_start_is_recorded",
            MockDataInserts::none(),
        )
        .await;
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let service_context = ServiceContext::new(service_provider).unwrap();
        let sch_config = ScheduledNotificationPluginConfig {
            title: "Stock report".to_string(),
            subject_template: "Stock report".to_string(),
            schedule_frequency: "daily".to_string(),
            schedule_start_time: Utc::now().checked_sub_days(Days::new(1)).unwrap(),
            failure_alert_email: Some("admin@example.org".to_string()),
            ..Default::default()
        };
        let notification_config = NotificationConfig {
            id: "cannot_start".to_string(),
            kind: NotificationConfigKind::Scheduled,
            // An object, not a list of parameter sets
            parameters: "{}".to_string(),
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };
        repository::NotificationConfigRowRepository::new(&service_context.connection)
            .insert_one(&repository::NotificationConfigRow {
                id: notification_config.id.clone(),
                title: "Stock report".to_string(),
                kind: NotificationConfigKind::Scheduled,
                configuration_data: notification_config.configuration_data.clone(),
                parameters: "{}".to_string(),
                recipient_ids: "[]".to_string(),
                recipient_list_ids: "[]".to_string(),
                sql_recipient_list_ids: "[]".to_string(),
                ..Default::default()
            })
            .unwrap();

        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config,
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();
        assert_eq!(result.failed_count, 1);

        let repo = NotificationEventRowRepository::new(&service_context.connection);
        let failed = repo.errors().unwrap();
        assert_eq!(failed.len(), 1);
        assert!(failed[0]
            .error_message
            .as_ref()
            .unwrap()
            .starts_with("The report couldn't run"));
        let alerts = repo.un_sent().unwrap();
        assert_eq!(alerts.len(), 1);
        assert_eq!(
            alerts[0].title,
            Some("Report failed: Stock report".to_string())
        );
    }

    // A recipient list can use a filter the report's queries don't
    #[tokio::test]
    async fn test_try_process_scheduled_notifications_sql_recipients_use_filter() {
        use repository::{
            FilterType, NotificationFilterRow, NotificationFilterRowRepository,
            NotificationQueryRow, NotificationQueryRowRepository, SqlRecipientListRow,
            SqlRecipientListRowRepository,
        };
        use service::notification_filter::FilterSelection;

        let (_, _, connection_manager, _) = setup_all(
            "test_try_process_scheduled_notifications_sql_recipients_use_filter",
            MockDataInserts::none(),
        )
        .await;
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let service_context = ServiceContext::new(service_provider).unwrap();
        let connection = &service_context.connection;

        NotificationFilterRowRepository::new(connection)
            .insert_one(&NotificationFilterRow {
                id: "District".to_string(),
                name: "District".to_string(),
                key: "district_ids".to_string(),
                filter_type: FilterType::List,
                options_query:
                    "SELECT * FROM (VALUES ('n', 'North'), ('s', 'South')) AS t(value, label)"
                        .to_string(),
                multi_select: true,
                ..Default::default()
            })
            .unwrap();
        NotificationQueryRowRepository::new(connection)
            .insert_one(&NotificationQueryRow {
                id: "plain".to_string(),
                name: "Plain".to_string(),
                reference_name: "plain".to_string(),
                query: "SELECT 1 AS one".to_string(),
                ..Default::default()
            })
            .unwrap();
        SqlRecipientListRowRepository::new(connection)
            .insert_one(&SqlRecipientListRow {
                id: "district_contacts".to_string(),
                name: "District contacts".to_string(),
                query: "SELECT d AS id, d AS name, 'EMAIL' AS notification_type, d || '@example.com' AS to_address FROM (VALUES ('n'), ('s')) AS t(d) WHERE d IN ({{ district_ids }})".to_string(),
                required_parameters: "[]".to_string(),
                ..Default::default()
            })
            .unwrap();

        let mut sch_config = excel_config("plain".to_string());
        sch_config.filter_selections = HashMap::from([(
            "District".to_string(),
            FilterSelection {
                all: false,
                values: vec!["n".to_string()],
            },
        )]);
        let notification_config = NotificationConfig {
            id: "recipients_filter".to_string(),
            kind: NotificationConfigKind::Scheduled,
            sql_recipient_list_ids: vec!["district_contacts".to_string()],
            next_due_datetime: Some(chrono::Utc::now().naive_utc()),
            configuration_data: serde_json::to_string(&sch_config).unwrap(),
            ..Default::default()
        };

        let result = try_process_scheduled_notifications(
            &service_context,
            notification_config,
            chrono::Utc::now().naive_utc(),
        )
        .unwrap();
        assert_eq!(result.notifications_created, 1);
        let events = NotificationEventRowRepository::new(connection)
            .un_sent()
            .unwrap();
        // Only the North contact
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].to_address, "n@example.com");
    }
}
