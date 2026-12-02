use std::sync::Arc;

use repository::{
    mock::MockDataInserts, test_db::setup_all, NotificationConfigKind, NotificationConfigRow,
    NotificationConfigRowRepository, NotificationConfigStatus, NotificationQueryRow,
    NotificationQueryRowRepository,
};

use super::*;
use crate::{
    notification_config::update::{update_notification_config, UpdateNotificationConfig},
    notification_query::update::{update_notification_query, UpdateNotificationQuery},
    service_provider::ServiceProvider,
    test_utils::get_test_settings,
};

#[actix_rt::test]
async fn test_query_versions_and_restore() {
    let (_, _, connection_manager, _) =
        setup_all("test_query_versions_and_restore", MockDataInserts::none()).await;
    let ctx = ServiceContext::as_server_admin(Arc::new(ServiceProvider::new(
        connection_manager,
        get_test_settings(""),
    )))
    .unwrap();

    // A query saved before history existed
    NotificationQueryRowRepository::new(&ctx.connection)
        .insert_one(&NotificationQueryRow {
            id: "q".to_string(),
            name: "Stock".to_string(),
            reference_name: "stock".to_string(),
            query: "SELECT 1".to_string(),
            required_parameters: "[]".to_string(),
            ..Default::default()
        })
        .unwrap();
    let edit = |sql: &str| {
        update_notification_query(
            &ctx,
            UpdateNotificationQuery {
                id: "q".to_string(),
                query: Some(sql.to_string()),
                ..Default::default()
            },
        )
        .unwrap()
    };
    edit("SELECT 2");
    edit("SELECT 2"); // no change, no version
    edit("SELECT 3");

    let versions = list_versions(&ctx, QUERY, "q").unwrap();
    // Newest first: 3, 2, and the original
    assert_eq!(
        versions.iter().map(|v| v.version).collect::<Vec<_>>(),
        vec![3, 2, 1]
    );
    assert_eq!(versions[2].note, "Before history was kept");

    let original = versions[2].id.clone();
    let restored = restore_query_version(&ctx, &original).unwrap();
    assert_eq!(restored.query, "SELECT 1");
    let versions = list_versions(&ctx, QUERY, "q").unwrap();
    assert_eq!(versions[0].version, 4);
    assert_eq!(versions[0].note, "Restored version 1");

    // A report's version can't be restored as a query
    assert!(restore_report_version(&ctx, &original).is_err());
}

#[actix_rt::test]
async fn test_report_restore_keeps_status() {
    let (_, _, connection_manager, _) =
        setup_all("test_report_restore_keeps_status", MockDataInserts::none()).await;
    let ctx = ServiceContext::as_server_admin(Arc::new(ServiceProvider::new(
        connection_manager,
        get_test_settings(""),
    )))
    .unwrap();

    NotificationConfigRowRepository::new(&ctx.connection)
        .insert_one(&NotificationConfigRow {
            id: "r".to_string(),
            title: "Stock report".to_string(),
            kind: NotificationConfigKind::Scheduled,
            configuration_data: r#"{"bodyTemplate":"v1"}"#.to_string(),
            status: NotificationConfigStatus::Disabled,
            parameters: "[]".to_string(),
            recipient_ids: "[]".to_string(),
            recipient_list_ids: "[]".to_string(),
            sql_recipient_list_ids: "[]".to_string(),
            msupply_user_ids: "[]".to_string(),
            ..Default::default()
        })
        .unwrap();
    update_notification_config(
        &ctx,
        UpdateNotificationConfig {
            id: "r".to_string(),
            configuration_data: Some(r#"{"bodyTemplate":"v2"}"#.to_string()),
            ..Default::default()
        },
    )
    .unwrap();
    // Switching it on isn't a new version
    update_notification_config(
        &ctx,
        UpdateNotificationConfig {
            id: "r".to_string(),
            status: Some(NotificationConfigStatus::Enabled),
            ..Default::default()
        },
    )
    .unwrap();
    let versions = list_versions(&ctx, REPORT, "r").unwrap();
    assert_eq!(versions.len(), 2);

    restore_report_version(&ctx, &versions[1].id).unwrap();
    let row = NotificationConfigRowRepository::new(&ctx.connection)
        .find_one_by_id("r")
        .unwrap()
        .unwrap();
    assert!(row.configuration_data.contains("v1"));
    // Still on
    assert_eq!(row.status, NotificationConfigStatus::Enabled);
}
