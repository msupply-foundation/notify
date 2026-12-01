// Report admins manage only their own reports; server admins manage all
use std::sync::Arc;

use repository::{
    mock::{mock_user_account_a, mock_user_account_b, MockDataInserts},
    test_db::setup_all,
    NotificationConfigKind, Permission, UserPermissionRow, UserPermissionRowRepository,
};

use crate::{
    notification_config::{
        create::CreateNotificationConfig, delete::DeleteNotificationConfigError,
        duplicate::DuplicateNotificationConfig, update::UpdateNotificationConfig,
        ModifyNotificationConfigError,
    },
    service_provider::{ServiceContext, ServiceProvider},
    test_utils::get_test_settings,
};

#[actix_rt::test]
async fn report_admins_manage_only_their_own_reports() {
    let (_, connection, connection_manager, _) = setup_all(
        "report_admins_manage_only_their_own_reports",
        MockDataInserts::none().user_accounts(),
    )
    .await;
    let provider = Arc::new(ServiceProvider::new(
        connection_manager,
        get_test_settings(""),
    ));
    for user in [mock_user_account_a(), mock_user_account_b()] {
        UserPermissionRowRepository::new(&connection)
            .insert_one(&UserPermissionRow {
                id: format!("perm_{}", user.id),
                user_id: user.id.clone(),
                permission: Permission::ReportAdmin,
            })
            .unwrap();
    }
    let ctx_a = ServiceContext::with_user(provider.clone(), mock_user_account_a().id).unwrap();
    let ctx_b = ServiceContext::with_user(provider.clone(), mock_user_account_b().id).unwrap();
    let admin = ServiceContext::as_server_admin(provider.clone()).unwrap();
    let service = &provider.notification_config_service;

    let create = |ctx: &ServiceContext, id: &str| {
        service
            .create_notification_config(
                ctx,
                CreateNotificationConfig {
                    id: id.to_string(),
                    title: id.to_string(),
                    kind: NotificationConfigKind::Scheduled,
                },
            )
            .unwrap()
    };
    let a_report = create(&ctx_a, "a_report");
    assert_eq!(a_report.owner_user_id, Some(mock_user_account_a().id));
    create(&ctx_b, "b_report");
    create(&admin, "admin_report");

    let ids = |ctx: &ServiceContext| {
        let mut ids: Vec<String> = service
            .get_notification_configs(ctx, None, None, None)
            .unwrap()
            .rows
            .into_iter()
            .map(|c| c.id)
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(&ctx_a), vec!["a_report"]);
    assert_eq!(ids(&ctx_b), vec!["b_report"]);
    assert_eq!(ids(&admin), vec!["a_report", "admin_report", "b_report"]);

    // B can't change, copy or delete A's report: it doesn't exist for them
    let rename = UpdateNotificationConfig {
        id: "a_report".to_string(),
        title: Some("renamed".to_string()),
        ..Default::default()
    };
    assert_eq!(
        service.update_notification_config(&ctx_b, rename.clone()),
        Err(ModifyNotificationConfigError::NotificationConfigDoesNotExist)
    );
    assert_eq!(
        service.duplicate_notification_config(
            &ctx_b,
            DuplicateNotificationConfig {
                old_id: "a_report".to_string(),
                new_id: "copy".to_string(),
            }
        ),
        Err(ModifyNotificationConfigError::NotificationConfigDoesNotExist)
    );
    assert_eq!(
        service.delete_notification_config(&ctx_b, "a_report"),
        Err(DeleteNotificationConfigError::NotificationConfigDoesNotExist)
    );

    // A can; a copy belongs to whoever made it
    assert!(service.update_notification_config(&ctx_a, rename).is_ok());
    let copy = service
        .duplicate_notification_config(
            &admin,
            DuplicateNotificationConfig {
                old_id: "a_report".to_string(),
                new_id: "admin_copy".to_string(),
            },
        )
        .unwrap();
    assert_eq!(copy.owner_user_id, Some(admin.user_id.clone()));
    assert!(service
        .delete_notification_config(&ctx_a, "a_report")
        .is_ok());
}
