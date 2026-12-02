use async_graphql::*;
use chrono::{DateTime, Utc};
use repository::{StorageConnection, UserAccountRowRepository, VersionHistoryRow};

/// A saved copy of a report or query
#[derive(SimpleObject)]
pub struct VersionNode {
    pub id: String,
    pub version: i32,
    pub created_at: DateTime<Utc>,
    /// e.g. "Restored version 3"
    pub note: String,
    /// JSON copy of what can be restored
    pub data: String,
    pub user_name: Option<String>,
}

impl VersionNode {
    pub fn from_rows(rows: Vec<VersionHistoryRow>, connection: &StorageConnection) -> Vec<Self> {
        let users = UserAccountRowRepository::new(connection);
        rows.into_iter()
            .map(|row| VersionNode {
                user_name: row
                    .user_id
                    .as_deref()
                    .and_then(|id| users.find_one_by_id(id).ok().flatten())
                    .map(|u| {
                        if u.display_name.is_empty() {
                            u.username
                        } else {
                            u.display_name
                        }
                    }),
                id: row.id,
                version: row.version,
                created_at: DateTime::<Utc>::from_utc(row.created_at, Utc),
                note: row.note,
                data: row.data,
            })
            .collect()
    }
}
