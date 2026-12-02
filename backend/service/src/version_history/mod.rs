//! Saved copies of reports and queries: history, compare and restore, like Grafana

use chrono::Utc;
use repository::{
    NotificationConfigRow, NotificationConfigRowRepository, NotificationQueryRow,
    NotificationQueryRowRepository, RepositoryError, StorageConnection, VersionHistoryRow,
    VersionHistoryRowRepository,
};
use serde_json::{json, Value};
use util::uuid::uuid;

use crate::{
    notification_config::{
        query::{can_manage, get_notification_config, NotificationConfig},
        ModifyNotificationConfigError,
    },
    notification_query::{
        query::get_notification_query,
        validate::{
            check_notification_query_name_is_unique,
            check_notification_query_reference_name_is_unique,
        },
        ModifyNotificationQueryError,
    },
    service_provider::ServiceContext,
};
use repository::NotificationQuery;

pub const REPORT: &str = "REPORT";
pub const QUERY: &str = "QUERY";
/// Versions kept for each report or query
pub const KEEP_VERSIONS: i32 = 50;

/// JSON text as a value, so versions compare and show nicely
fn json_or_text(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_string()))
}

fn as_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// What a report version holds: its setup, not whether it's on or when it last ran
pub fn report_snapshot(row: &NotificationConfigRow) -> Value {
    json!({
        "title": row.title,
        "configuration_data": json_or_text(&row.configuration_data),
        "parameters": json_or_text(&row.parameters),
        "parameter_query_id": row.parameter_query_id,
        "recipient_ids": json_or_text(&row.recipient_ids),
        "recipient_list_ids": json_or_text(&row.recipient_list_ids),
        "sql_recipient_list_ids": json_or_text(&row.sql_recipient_list_ids),
        "msupply_user_ids": json_or_text(&row.msupply_user_ids),
    })
}

pub fn query_snapshot(row: &NotificationQueryRow) -> Value {
    json!({
        "name": row.name,
        "reference_name": row.reference_name,
        "description": row.description,
        "query": row.query,
        "required_parameters": json_or_text(&row.required_parameters),
    })
}

/// Saves a version if it differs from the newest one
pub fn record_version(
    connection: &StorageConnection,
    kind: &str,
    entity_id: &str,
    data: Value,
    user_id: &str,
    note: &str,
) -> Result<(), RepositoryError> {
    let repo = VersionHistoryRowRepository::new(connection);
    let newest = repo.find_for(kind, entity_id)?.into_iter().next();
    if let Some(newest) = &newest {
        if serde_json::from_str::<Value>(&newest.data).ok().as_ref() == Some(&data) {
            return Ok(());
        }
    }
    repo.insert_one(&VersionHistoryRow {
        id: uuid(),
        kind: kind.to_string(),
        entity_id: entity_id.to_string(),
        version: newest.map(|v| v.version + 1).unwrap_or(1),
        data: data.to_string(),
        user_id: Some(user_id.to_string()).filter(|id| !id.is_empty()),
        note: note.to_string(),
        created_at: Utc::now().naive_utc(),
    })?;
    repo.prune(kind, entity_id, KEEP_VERSIONS)
}

/// Before the first save with history, keeps what was there so it can be restored
pub fn record_original(
    connection: &StorageConnection,
    kind: &str,
    entity_id: &str,
    data: Value,
) -> Result<(), RepositoryError> {
    let repo = VersionHistoryRowRepository::new(connection);
    if repo.find_for(kind, entity_id)?.is_empty() {
        record_version(
            connection,
            kind,
            entity_id,
            data,
            "",
            "Before history was kept",
        )?;
    }
    Ok(())
}

pub fn list_versions(
    ctx: &ServiceContext,
    kind: &str,
    entity_id: &str,
) -> Result<Vec<VersionHistoryRow>, RepositoryError> {
    VersionHistoryRowRepository::new(&ctx.connection).find_for(kind, entity_id)
}

fn find_version(
    connection: &StorageConnection,
    version_id: &str,
    kind: &str,
) -> Result<Option<(VersionHistoryRow, Value)>, RepositoryError> {
    Ok(VersionHistoryRowRepository::new(connection)
        .find_one_by_id(version_id)?
        .filter(|v| v.kind == kind)
        .map(|v| {
            let data = serde_json::from_str(&v.data).unwrap_or(Value::Null);
            (v, data)
        }))
}

/// Puts a report back as it was in a version; saved as a new version
pub fn restore_report_version(
    ctx: &ServiceContext,
    version_id: &str,
) -> Result<NotificationConfig, ModifyNotificationConfigError> {
    ctx.connection
        .transaction_sync(|connection| {
            let (version, data) = find_version(connection, version_id, REPORT)?
                .ok_or(ModifyNotificationConfigError::ModifiedRecordNotFound)?;
            let repo = NotificationConfigRowRepository::new(connection);
            let mut row = repo
                .find_one_by_id(&version.entity_id)?
                .ok_or(ModifyNotificationConfigError::NotificationConfigDoesNotExist)?;
            if !can_manage(ctx, &row.owner_user_id) {
                return Err(ModifyNotificationConfigError::NotificationConfigDoesNotExist);
            }
            row.title = as_text(&data["title"]);
            row.configuration_data = as_text(&data["configuration_data"]);
            row.parameters = as_text(&data["parameters"]);
            row.parameter_query_id = data["parameter_query_id"].as_str().map(str::to_string);
            row.recipient_ids = as_text(&data["recipient_ids"]);
            row.recipient_list_ids = as_text(&data["recipient_list_ids"]);
            row.sql_recipient_list_ids = as_text(&data["sql_recipient_list_ids"]);
            row.msupply_user_ids = as_text(&data["msupply_user_ids"]);
            repo.update_one(&row)?;
            record_version(
                connection,
                REPORT,
                &row.id,
                report_snapshot(&row),
                &ctx.user_id,
                &format!("Restored version {}", version.version),
            )?;
            get_notification_config(ctx, row.id).map_err(ModifyNotificationConfigError::from)
        })
        .map_err(|error| error.to_inner_error())
}

/// Puts a query back as it was in a version; saved as a new version
pub fn restore_query_version(
    ctx: &ServiceContext,
    version_id: &str,
) -> Result<NotificationQuery, ModifyNotificationQueryError> {
    ctx.connection
        .transaction_sync(|connection| {
            let (version, data) = find_version(connection, version_id, QUERY)?
                .ok_or(ModifyNotificationQueryError::ModifiedRecordNotFound)?;
            let repo = NotificationQueryRowRepository::new(connection);
            let mut row = repo
                .find_one_by_id(&version.entity_id)?
                .ok_or(ModifyNotificationQueryError::NotificationQueryDoesNotExist)?;
            row.name = as_text(&data["name"]);
            row.reference_name = as_text(&data["reference_name"]);
            row.description = as_text(&data["description"]);
            row.query = as_text(&data["query"]);
            row.required_parameters = as_text(&data["required_parameters"]);
            row.updated_at = Utc::now().naive_utc();
            // Another query may have taken the name since
            if !check_notification_query_name_is_unique(
                &row.id,
                Some(row.name.clone()),
                connection,
            )? {
                return Err(ModifyNotificationQueryError::NotificationQueryAlreadyExists);
            }
            if !check_notification_query_reference_name_is_unique(
                &row.id,
                Some(row.reference_name.clone()),
                connection,
            )? {
                return Err(ModifyNotificationQueryError::ReferenceNameAlreadyExists);
            }
            repo.update_one(&row)?;
            record_version(
                connection,
                QUERY,
                &row.id,
                query_snapshot(&row),
                &ctx.user_id,
                &format!("Restored version {}", version.version),
            )?;
            get_notification_query(ctx, row.id).map_err(ModifyNotificationQueryError::from)
        })
        .map_err(|error| error.to_inner_error())
}

#[cfg(test)]
mod tests;
