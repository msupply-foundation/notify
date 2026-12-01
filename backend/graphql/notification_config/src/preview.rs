//! Preview a scheduled notification and send a test to yourself

use async_graphql::*;
use base64::Engine;
use graphql_core::{
    standard_graphql_error::{validate_auth, StandardGraphqlError},
    ContextExt,
};
use repository::{NotificationConfigKind, NotificationType, UserAccountRowRepository};
use scheduled::preview::{preview_scheduled_notification, send_test_scheduled_notification};
use service::{
    auth::{Resource, ResourceAccessRequest},
    notification::enqueue::NotificationTarget,
    notification_config::query::NotificationConfig,
    service_provider::ServiceContext,
};

/// The notification as it is on screen, saved or not
#[derive(InputObject, Clone)]
pub struct ScheduledNotificationDraftInput {
    pub id: String,
    pub configuration_data: String,
    #[graphql(default)]
    pub parameters: String,
    pub parameter_query_id: Option<String>,
    #[graphql(default)]
    pub recipient_ids: Vec<String>,
    #[graphql(default)]
    pub recipient_list_ids: Vec<String>,
    #[graphql(default)]
    pub sql_recipient_list_ids: Vec<String>,
}

impl From<ScheduledNotificationDraftInput> for NotificationConfig {
    fn from(d: ScheduledNotificationDraftInput) -> Self {
        NotificationConfig {
            id: d.id,
            kind: NotificationConfigKind::Scheduled,
            configuration_data: d.configuration_data,
            parameters: if d.parameters.is_empty() {
                "[]".to_string()
            } else {
                d.parameters
            },
            parameter_query_id: d.parameter_query_id,
            recipient_ids: d.recipient_ids,
            recipient_list_ids: d.recipient_list_ids,
            sql_recipient_list_ids: d.sql_recipient_list_ids,
            ..Default::default()
        }
    }
}

#[derive(SimpleObject)]
pub struct PreviewRecipientNode {
    pub name: String,
    pub to_address: String,
}

#[derive(SimpleObject)]
pub struct PreviewMessageNode {
    pub subject: String,
    pub body: String,
    pub recipients: Vec<PreviewRecipientNode>,
}

#[derive(SimpleObject)]
pub struct PreviewTableNode {
    /// Excel tab name, or the query's reference name
    pub name: String,
    pub title: String,
    /// Filter (or parameter) values shown on the tab
    pub filters: Vec<String>,
    /// Rows as a JSON array of objects, in the query's column order
    pub rows: String,
}

#[derive(SimpleObject)]
pub struct ScheduledNotificationPreviewNode {
    pub messages: Vec<PreviewMessageNode>,
    pub tables: Vec<PreviewTableNode>,
    pub attachment_file_name: Option<String>,
    /// The Excel file, base64 encoded, for download
    pub attachment_base64: Option<String>,
    /// Why it wouldn't send, e.g. a query failed
    pub error: Option<String>,
}

#[derive(SimpleObject)]
pub struct TestSendNode {
    pub sent_to: String,
    pub email_count: u32,
}

fn admin(ctx: &Context<'_>) -> Result<(ServiceContext, String)> {
    let user = validate_auth(
        ctx,
        &ResourceAccessRequest {
            resource: Resource::ManageReports,
        },
    )?;
    let service_context = ctx.service_context(Some(&user))?;
    Ok((service_context, user.user_id))
}

/// A saved report can only be previewed or tested by someone who can manage it
fn check_can_manage(service_context: &ServiceContext, id: &str) -> Result<()> {
    let existing = repository::NotificationConfigRowRepository::new(&service_context.connection)
        .find_one_by_id(id)
        .map_err(|e| StandardGraphqlError::InternalError(format!("{:?}", e)).extend())?;
    match existing {
        Some(row)
            if !service::notification_config::query::can_manage(
                service_context,
                &row.owner_user_id,
            ) =>
        {
            Err(
                StandardGraphqlError::BadUserInput("NotificationConfigDoesNotExist".to_string())
                    .extend(),
            )
        }
        _ => Ok(()),
    }
}

pub fn preview_scheduled_notification_query(
    ctx: &Context<'_>,
    draft: ScheduledNotificationDraftInput,
) -> Result<ScheduledNotificationPreviewNode> {
    let (service_context, _) = admin(ctx)?;
    check_can_manage(&service_context, &draft.id)?;
    let preview = preview_scheduled_notification(
        &service_context,
        &draft.into(),
        chrono::Utc::now().naive_utc(),
    )
    .map_err(|e| StandardGraphqlError::BadUserInput(format!("{:?}", e)).extend())?;

    let to_recipient = |r: NotificationTarget| PreviewRecipientNode {
        name: r.name,
        to_address: r.to_address,
    };
    Ok(ScheduledNotificationPreviewNode {
        messages: preview
            .messages
            .into_iter()
            .map(|m| PreviewMessageNode {
                subject: m.subject,
                body: m.body,
                recipients: m.recipients.into_iter().map(to_recipient).collect(),
            })
            .collect(),
        tables: preview
            .tables
            .into_iter()
            .map(|t| PreviewTableNode {
                name: t.name,
                title: t.title,
                filters: t
                    .filters
                    .into_iter()
                    .map(|(name, value)| format!("{}: {}", name, value))
                    .collect(),
                rows: serde_json::to_string(&t.rows).unwrap_or_else(|_| "[]".to_string()),
            })
            .collect(),
        attachment_file_name: preview.excel.as_ref().map(|(name, _)| name.clone()),
        attachment_base64: preview
            .excel
            .map(|(_, data)| base64::engine::general_purpose::STANDARD.encode(data)),
        error: preview.error,
    })
}

pub fn send_test_scheduled_notification_mutation(
    ctx: &Context<'_>,
    draft: ScheduledNotificationDraftInput,
) -> Result<TestSendNode> {
    let (service_context, user_id) = admin(ctx)?;
    check_can_manage(&service_context, &draft.id)?;
    let account = UserAccountRowRepository::new(&service_context.connection)
        .find_one_by_id(&user_id)
        .map_err(|e| StandardGraphqlError::InternalError(format!("{:?}", e)).extend())?;
    let Some((name, email)) = account.and_then(|a| {
        let email = a.email.filter(|e| !e.trim().is_empty())?;
        Some((a.display_name, email))
    }) else {
        return Err(StandardGraphqlError::BadUserInput(
            "Your account has no email address. Add one to your user to send tests.".to_string(),
        )
        .extend());
    };

    let to = NotificationTarget {
        name,
        to_address: email.clone(),
        notification_type: NotificationType::Email,
    };
    let count = send_test_scheduled_notification(
        &service_context,
        &draft.into(),
        to,
        chrono::Utc::now().naive_utc(),
    )
    .map_err(|e| StandardGraphqlError::BadUserInput(e).extend())?;

    Ok(TestSendNode {
        sent_to: email,
        email_count: count as u32,
    })
}
