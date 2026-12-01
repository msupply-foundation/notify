use chrono::Utc;
use repository::{
    NotificationConfigRowRepository, NotificationEventRow, NotificationEventRowRepository,
    NotificationEventStatus, NotificationType, RecipientRow,
};
use serde::Serialize;
use tera::{Context, Error, Tera};
use util::uuid::uuid;

use crate::service_provider::ServiceContext;

use super::NotificationServiceError;

// This struct is intended to be able to be created by a plugin from a datasource, and defines what a template can expect from a recipient
// Often it will be derived RecipientRow which is why we implement From<RecipientRow> for NotificationRecipient
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NotificationTarget {
    pub name: String,
    pub to_address: String,
    pub notification_type: NotificationType,
}

impl From<RecipientRow> for NotificationTarget {
    fn from(recipient: RecipientRow) -> Self {
        NotificationTarget {
            name: recipient.name,
            notification_type: recipient.notification_type.into(),
            to_address: recipient.to_address,
        }
    }
}

#[derive(Debug)]
pub enum TemplateDefinition {
    TemplateName(String),
    Template(String),
}

#[derive(Debug)]
pub struct NotificationContext {
    pub title_template: Option<TemplateDefinition>,
    pub body_template: TemplateDefinition,
    pub recipients: Vec<NotificationTarget>,
    pub template_data: serde_json::Value,
    /// File attached to every event, e.g. a scheduled report's Excel file
    pub attachment_id: Option<String>,
}

pub fn create_notification_events(
    ctx: &ServiceContext,
    config_id: Option<String>,
    notification: NotificationContext,
) -> Result<(), NotificationServiceError> {
    let repo = NotificationEventRowRepository::new(&ctx.connection);

    // Dedup recipients by to_address
    let mut recipients = notification.recipients.clone();
    recipients.sort_by(|a, b| a.to_address.cmp(&b.to_address));
    recipients.dedup_by(|a, b| (a.to_address == b.to_address));

    // Create a tera instance for this notification
    let mut tera = Tera::default();

    // Add any configured templates to our new tera instance
    tera.extend(ctx.service_provider.notification_service.tera())
        .map_err(|e| create_failed_event_row(e, &config_id, ctx))?;

    let title_template_name = match &notification.title_template {
        Some(TemplateDefinition::TemplateName(title_template_name)) => title_template_name.clone(),
        Some(TemplateDefinition::Template(title_template)) => {
            // Add the title template to the tera instance
            tera.add_raw_template("title_template", &title_template)
                .map_err(|e| create_failed_event_row(e, &config_id, ctx))?;
            "title_template".to_string()
        }
        None => "default/title.md".to_string(),
    };

    let body_template_name = match &notification.body_template {
        TemplateDefinition::TemplateName(body_template_name) => body_template_name.clone(),
        TemplateDefinition::Template(body_template) => {
            // Add the body template to the tera instance
            tera.add_raw_template("body_template", &body_template)
                .map_err(|e| create_failed_event_row(e, &config_id, ctx))?;
            "body_template".to_string()
        }
    };

    let mut tera_context = Context::from_value(notification.template_data)
        .map_err(|e| create_failed_event_row(e, &config_id, ctx))?;

    // Loop through recipients and create a notification for each
    for recipient in recipients {
        let notification_type = recipient.notification_type.clone();

        // Replace the recipient data in the template context
        tera_context.insert("recipient", &recipient);

        let base_row = NotificationEventRow {
            id: uuid(),
            to_address: recipient.to_address,
            created_at: Utc::now().naive_utc(),
            sent_at: None,
            error_message: None,
            send_attempts: 0,
            updated_at: Utc::now().naive_utc(),
            notification_config_id: config_id.clone(),
            notification_type,
            retry_at: None,
            attachment_id: notification.attachment_id.clone(),
            context: match serde_json::to_string(&tera_context.clone().into_json()) {
                Ok(context) => Some(context),
                Err(e) => {
                    log::error!("Failed to stringify tera context: {:?}", e);
                    None
                }
            },
            ..Default::default()
        };

        let base_row_with_title = match tera.render(&title_template_name, &tera_context) {
            Ok(title) => NotificationEventRow {
                title: Some(title),
                ..base_row
            },
            Err(e) => {
                log::error!("Failed to render notification title template: {:?}", e);
                NotificationEventRow {
                    status: NotificationEventStatus::Failed,
                    error_message: Some(format!("{:?}", e)),
                    ..base_row
                }
            }
        };

        let notification_queue_row = match tera.render(&body_template_name, &tera_context) {
            Ok(body) => NotificationEventRow {
                message: body,
                ..base_row_with_title
            },
            Err(e) => {
                log::error!("Failed to render notification body template: {:?}", e);
                NotificationEventRow {
                    status: NotificationEventStatus::Failed, // Failed means this message will not be sent
                    error_message: Some(format!("{:?}", e)),
                    ..base_row_with_title
                }
            }
        };

        repo.insert_one(&notification_queue_row)
            .map_err(|e| NotificationServiceError::DatabaseError(e))?;

        // TODO: trigger async notification send?
    }

    Ok(())
}

// Records a failed event for each recipient, so they show in Events without being sent
pub fn create_failed_notification_events(
    ctx: &ServiceContext,
    config_id: Option<String>,
    recipients: &[NotificationTarget],
    title: &str,
    error_message: &str,
) -> Result<(), NotificationServiceError> {
    let repo = NotificationEventRowRepository::new(&ctx.connection);

    let mut recipients = recipients.to_vec();
    recipients.sort_by(|a, b| a.to_address.cmp(&b.to_address));
    recipients.dedup_by(|a, b| (a.to_address == b.to_address));

    let missed = recipients.clone();
    // No recipients known (e.g. the run couldn't start): one event records the failure
    if recipients.is_empty() {
        repo.insert_one(&NotificationEventRow {
            id: uuid(),
            notification_config_id: config_id.clone(),
            notification_type: NotificationType::Unknown,
            title: Some(title.to_string()),
            status: NotificationEventStatus::Failed,
            error_message: Some(error_message.to_string()),
            created_at: Utc::now().naive_utc(),
            updated_at: Utc::now().naive_utc(),
            ..Default::default()
        })
        .map_err(NotificationServiceError::DatabaseError)?;
    }
    for recipient in recipients {
        let row = NotificationEventRow {
            id: uuid(),
            notification_config_id: config_id.clone(),
            notification_type: recipient.notification_type,
            to_address: recipient.to_address,
            title: Some(title.to_string()),
            status: NotificationEventStatus::Failed,
            error_message: Some(error_message.to_string()),
            created_at: Utc::now().naive_utc(),
            updated_at: Utc::now().naive_utc(),
            ..Default::default()
        };
        repo.insert_one(&row)
            .map_err(|e| NotificationServiceError::DatabaseError(e))?;
    }

    queue_admin_alert(
        ctx,
        &config_id,
        format!("Report failed: {}", title),
        failure_alert_body(ctx, &config_id, title, error_message, &missed),
    )
}

/// The notification's own failure contact (failureAlertEmail in its configuration),
/// else the server's alerts.failure_email
fn failure_contact(ctx: &ServiceContext, config_id: &Option<String>) -> Option<String> {
    let non_empty = |s: &str| Some(s.trim().to_string()).filter(|s| !s.is_empty());
    config_id
        .as_ref()
        .and_then(|id| {
            NotificationConfigRowRepository::new(&ctx.connection)
                .find_one_by_id(id)
                .ok()
                .flatten()
        })
        .and_then(|row| serde_json::from_str::<serde_json::Value>(&row.configuration_data).ok())
        .and_then(|config| non_empty(config.get("failureAlertEmail")?.as_str()?))
        .or_else(|| {
            ctx.service_provider
                .settings
                .alerts
                .failure_email
                .as_deref()
                .and_then(non_empty)
        })
}

/// Queues one alert email to the failure contact; does nothing if there is none
pub fn queue_admin_alert(
    ctx: &ServiceContext,
    config_id: &Option<String>,
    subject: String,
    body: String,
) -> Result<(), NotificationServiceError> {
    let Some(to_address) = failure_contact(ctx, config_id) else {
        log::warn!("No failure contact set, not sending alert: {}", subject);
        return Ok(());
    };
    let row = NotificationEventRow {
        id: uuid(),
        notification_config_id: config_id.clone(),
        notification_type: NotificationType::Email,
        to_address,
        title: Some(subject),
        message: body,
        status: NotificationEventStatus::Queued,
        created_at: Utc::now().naive_utc(),
        updated_at: Utc::now().naive_utc(),
        ..Default::default()
    };
    NotificationEventRowRepository::new(&ctx.connection)
        .insert_one(&row)
        .map_err(NotificationServiceError::DatabaseError)
}

/// Link to a scheduled notification in Notify
pub fn notification_link(ctx: &ServiceContext, config_id: &Option<String>) -> String {
    match config_id {
        Some(id) => format!(
            "{}/notifications/scheduled/{}",
            ctx.service_provider
                .settings
                .server
                .app_url
                .trim_end_matches('/'),
            id
        ),
        None => ctx.service_provider.settings.server.app_url.clone(),
    }
}

fn failure_alert_body(
    ctx: &ServiceContext,
    config_id: &Option<String>,
    title: &str,
    error_message: &str,
    missed: &[NotificationTarget],
) -> String {
    const SHOW: usize = 20;
    let mut who: Vec<String> = missed
        .iter()
        .take(SHOW)
        .map(|r| format!("- {} ({})", r.name, r.to_address))
        .collect();
    if missed.len() > SHOW {
        who.push(format!("- and {} more", missed.len() - SHOW));
    }
    let next_send = config_id
        .as_ref()
        .and_then(|id| {
            NotificationConfigRowRepository::new(&ctx.connection)
                .find_one_by_id(id)
                .ok()
                .flatten()
        })
        .and_then(|row| row.next_due_datetime)
        .map(|d| format!("{} UTC", d.format("%-d %b %Y %H:%M")))
        .unwrap_or_else(|| "not scheduled".to_string());

    format!(
        "The scheduled report **{title}** did not send. Nobody received it.\n\n\
**When:** {when} UTC\n\n\
**Reason:** {error_message}\n\n\
**Who missed it ({count}):**\n\n{who}\n\n\
**Next scheduled send:** {next_send}. It will fail again until the problem is fixed.\n\n\
**What to do:** open the report in Notify, fix the problem, then press **Save & Run** to send this period's report.\n\n\
{link}\n\n\
You get this because you are the failure contact for this report.",
        when = Utc::now().format("%-d %b %Y %H:%M"),
        count = missed.len(),
        who = if who.is_empty() { "- nobody".to_string() } else { who.join("\n") },
        link = notification_link(ctx, config_id),
    )
}

fn create_failed_event_row(
    e: Error,
    config_id: &Option<String>,
    ctx: &ServiceContext,
) -> NotificationServiceError {
    let failed_notification_event_row = NotificationEventRow {
        id: uuid(),
        created_at: Utc::now().naive_utc(),
        updated_at: Utc::now().naive_utc(),
        notification_config_id: config_id.clone(),
        status: NotificationEventStatus::Failed,
        error_message: Some(format!("{:?}", e)),
        notification_type: NotificationType::Unknown,
        ..Default::default()
    };

    match NotificationEventRowRepository::new(&ctx.connection)
        .insert_one(&failed_notification_event_row)
        .map_err(|e| NotificationServiceError::DatabaseError(e))
    {
        Ok(()) => NotificationServiceError::InternalError(format!(
            "Failed to create notification: {:?}",
            e
        )),
        Err(db_err) => db_err,
    }
}

#[cfg(test)]
mod test {
    use std::sync::Arc;

    use repository::{
        mock::MockDataInserts, test_db::setup_all, NotificationEventRowRepository, NotificationType,
    };

    use crate::{
        notification::enqueue::{
            create_notification_events, NotificationContext, NotificationTarget, TemplateDefinition,
        },
        service_provider::{ServiceContext, ServiceProvider},
        test_utils::get_test_settings,
    };

    #[actix_rt::test]
    async fn test_create_notification_events_email() {
        let (_, _, connection_manager, _) = setup_all(
            "test_create_notification_events_email",
            MockDataInserts::none(),
        )
        .await;

        let connection = connection_manager.connection().unwrap();
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let context = ServiceContext::as_server_admin(service_provider).unwrap();

        let result = create_notification_events(
            &context,
            None,
            NotificationContext {
                title_template: Some(TemplateDefinition::TemplateName(
                    "test_message/email_subject.md".to_string(),
                )),
                body_template: TemplateDefinition::TemplateName(
                    "test_message/email.md".to_string(),
                ),
                recipients: vec![
                    NotificationTarget {
                        name: "test".to_string(),
                        to_address: "test@example.com".to_string(),
                        notification_type: NotificationType::Email,
                    },
                    NotificationTarget {
                        name: "test2".to_string(),
                        to_address: "test@example.com".to_string(),
                        notification_type: NotificationType::Email,
                    },
                ],
                template_data: serde_json::json!({}),
                attachment_id: None,
            },
        );

        assert!(result.is_ok());

        // Check we have a notification event
        let notification_event_row_repository = NotificationEventRowRepository::new(&connection);
        let notification_event_rows = notification_event_row_repository.un_sent().unwrap();

        assert_eq!(notification_event_rows.len(), 1);
        assert_eq!(
            notification_event_rows[0].to_address,
            "test@example.com".to_string()
        );
        assert!(notification_event_rows[0].title.is_some());
    }

    #[actix_rt::test]
    async fn test_create_notification_events_telegram() {
        let (_, _, connection_manager, _) = setup_all(
            "test_create_notification_events_telegram",
            MockDataInserts::none(),
        )
        .await;

        let connection = connection_manager.connection().unwrap();
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let context = ServiceContext::as_server_admin(service_provider).unwrap();

        let result = create_notification_events(
            &context,
            None,
            NotificationContext {
                title_template: None,
                body_template: TemplateDefinition::TemplateName(
                    "test_message/telegram.html".to_string(),
                ),
                recipients: vec![
                    NotificationTarget {
                        name: "telegram".to_string(),
                        to_address: "-12345".to_string(),
                        notification_type: NotificationType::Telegram,
                    },
                    NotificationTarget {
                        name: "telegram2".to_string(),
                        to_address: "-12345".to_string(),
                        notification_type: NotificationType::Telegram,
                    },
                ],
                template_data: serde_json::json!({}),
                attachment_id: None,
            },
        );

        assert!(result.is_ok());

        // Check we have a notification event with no title but does have a message
        let notification_event_row_repository = NotificationEventRowRepository::new(&connection);
        let notification_event_rows = notification_event_row_repository.un_sent().unwrap();

        assert_eq!(notification_event_rows.len(), 1);
        assert_eq!(notification_event_rows[0].to_address, "-12345".to_string());
        assert_ne!(notification_event_rows[0].message, "");
    }

    #[actix_rt::test]
    async fn test_failed_template_parsing() {
        let (_, _, connection_manager, _) =
            setup_all("test_failed_template_parsing", MockDataInserts::none()).await;

        let connection = connection_manager.connection().unwrap();
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let context = ServiceContext::as_server_admin(service_provider).unwrap();

        let result = create_notification_events(
            &context,
            None,
            NotificationContext {
                title_template: None,
                body_template: TemplateDefinition::Template("{{bad_template}".to_string()),
                recipients: vec![],
                attachment_id: None,
                template_data: serde_json::json!({}),
            },
        );

        assert!(result.is_err());

        // Check we have a notification event with error message
        let notification_event_row_repository = NotificationEventRowRepository::new(&connection);
        let notification_event_rows = notification_event_row_repository.errors().unwrap();

        assert_eq!(notification_event_rows.len(), 1);
        assert_eq!(notification_event_rows[0].to_address, "".to_string());
        assert_eq!(
            notification_event_rows[0].notification_type,
            NotificationType::Unknown
        );
        assert_ne!(notification_event_rows[0].error_message, None);
    }
}
