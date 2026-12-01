//! mSupply users as recipients, read from the mSupply datasource.
//! Only their ids are stored in Notify; the email is looked up at each send,
//! so a change made in mSupply is used straight away.

use serde::Deserialize;
use serde_json::Value;

use crate::{notification::enqueue::NotificationTarget, service_provider::ServiceContext};

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MsupplyUser {
    pub id: String,
    pub name: String,
    /// None when the user has no email in mSupply, so can't be sent to
    pub email: Option<String>,
    /// Names of the stores the user can log in to, comma separated
    pub stores: String,
}

const USERS_SQL: &str = r#"SELECT u.id, u.name, NULLIF(TRIM(u.e_mail), '') AS email,
    COALESCE((
        SELECT string_agg(s.name, ', ' ORDER BY s.name)
        FROM user_store us JOIN store s ON s.id = us.store_id
        WHERE us.user_id = u.id AND us.can_login
    ), '') AS stores
FROM "user" u
WHERE u.active
ORDER BY u.name"#;

/// Quoted, escaped, comma-separated ids for SQL `IN (...)`
fn sql_list(ids: &[String]) -> String {
    ids.iter()
        .map(|id| format!("'{}'", id.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(", ")
}

fn run(ctx: &ServiceContext, sql: String) -> Result<Vec<Value>, String> {
    let result = ctx
        .service_provider
        .datasource_service
        .run_sql_query(sql)
        .map_err(|e| format!("{:?}", e))?;
    if let Some(error) = result.query_error {
        return Err(error);
    }
    serde_json::from_str(&result.results).map_err(|e| e.to_string())
}

/// Active mSupply users, with or without an email
pub fn list_msupply_users(ctx: &ServiceContext) -> Result<Vec<MsupplyUser>, String> {
    run(ctx, USERS_SQL.to_string())?
        .into_iter()
        .map(|row| serde_json::from_value(row).map_err(|e| e.to_string()))
        .collect()
}

/// Email recipients for the picked mSupply users; inactive users and users
/// without an email are left out
pub fn msupply_user_targets(
    ctx: &ServiceContext,
    user_ids: &[String],
) -> Result<Vec<NotificationTarget>, String> {
    if user_ids.is_empty() {
        return Ok(vec![]);
    }
    let sql = format!(
        r#"SELECT u.name, TRIM(u.e_mail) AS email FROM "user" u
WHERE u.active AND NULLIF(TRIM(u.e_mail), '') IS NOT NULL AND u.id IN ({})"#,
        sql_list(user_ids)
    );
    Ok(run(ctx, sql)?
        .into_iter()
        .filter_map(|row| {
            Some(NotificationTarget {
                name: row.get("name")?.as_str()?.to_string(),
                to_address: row.get("email")?.as_str()?.to_string(),
                notification_type: repository::NotificationType::Email,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use repository::{mock::MockDataInserts, test_db::setup_all};

    use super::*;
    use crate::{service_provider::ServiceProvider, test_utils::get_test_settings};

    // Runs against the local mSupply dashboard database when it has users;
    // checks the queries work and the email rules hold, whatever the data
    #[actix_rt::test]
    async fn test_msupply_users() {
        let (_, _, connection_manager, _) =
            setup_all("test_msupply_users", MockDataInserts::none()).await;
        let service_provider = Arc::new(ServiceProvider::new(
            connection_manager,
            get_test_settings(""),
        ));
        let ctx = ServiceContext::as_server_admin(service_provider).unwrap();

        let users = match list_msupply_users(&ctx) {
            Ok(users) => users,
            // No mSupply tables in this datasource: nothing to check
            Err(e) if e.contains("does not exist") => return,
            Err(e) => panic!("{}", e),
        };

        let ids: Vec<String> = users.iter().map(|u| u.id.clone()).collect();
        let targets = msupply_user_targets(&ctx, &ids).unwrap();
        let with_email = users.iter().filter(|u| u.email.is_some()).count();
        assert_eq!(targets.len(), with_email);
        assert!(targets.iter().all(|t| !t.to_address.is_empty()));

        assert_eq!(msupply_user_targets(&ctx, &[]).unwrap(), vec![]);
        // Unknown ids and quotes in ids are harmless
        assert_eq!(
            msupply_user_targets(&ctx, &["nope' OR '1'='1".to_string()]).unwrap(),
            vec![]
        );
    }
}
