use super::{version_history_row::version_history::dsl, StorageConnection};
use crate::repository_error::RepositoryError;
use chrono::NaiveDateTime;
use diesel::prelude::*;

table! {
    version_history (id) {
        id -> Text,
        kind -> Text,
        entity_id -> Text,
        version -> Integer,
        data -> Text,
        user_id -> Nullable<Text>,
        note -> Text,
        created_at -> Timestamp,
    }
}

/// A saved copy of a report or query
#[derive(Clone, Queryable, Identifiable, Insertable, Debug, PartialEq, Eq, Default)]
#[table_name = "version_history"]
pub struct VersionHistoryRow {
    pub id: String,
    /// REPORT or QUERY
    pub kind: String,
    pub entity_id: String,
    pub version: i32,
    /// JSON copy of what can be restored
    pub data: String,
    pub user_id: Option<String>,
    /// e.g. "Restored version 3"
    pub note: String,
    pub created_at: NaiveDateTime,
}

pub struct VersionHistoryRowRepository<'a> {
    connection: &'a StorageConnection,
}

impl<'a> VersionHistoryRowRepository<'a> {
    pub fn new(connection: &'a StorageConnection) -> Self {
        VersionHistoryRowRepository { connection }
    }

    pub fn insert_one(&self, row: &VersionHistoryRow) -> Result<(), RepositoryError> {
        diesel::insert_into(dsl::version_history)
            .values(row)
            .execute(&self.connection.connection)?;
        Ok(())
    }

    /// Newest first
    pub fn find_for(
        &self,
        kind: &str,
        entity_id: &str,
    ) -> Result<Vec<VersionHistoryRow>, RepositoryError> {
        Ok(dsl::version_history
            .filter(dsl::kind.eq(kind))
            .filter(dsl::entity_id.eq(entity_id))
            .order(dsl::version.desc())
            .load(&self.connection.connection)?)
    }

    pub fn find_one_by_id(&self, id: &str) -> Result<Option<VersionHistoryRow>, RepositoryError> {
        Ok(dsl::version_history
            .filter(dsl::id.eq(id))
            .first(&self.connection.connection)
            .optional()?)
    }

    /// Drops versions older than the newest `keep`
    pub fn prune(&self, kind: &str, entity_id: &str, keep: i32) -> Result<(), RepositoryError> {
        if let Some(newest) = self.find_for(kind, entity_id)?.first() {
            diesel::delete(
                dsl::version_history
                    .filter(dsl::kind.eq(kind))
                    .filter(dsl::entity_id.eq(entity_id))
                    .filter(dsl::version.le(newest.version - keep)),
            )
            .execute(&self.connection.connection)?;
        }
        Ok(())
    }
}
