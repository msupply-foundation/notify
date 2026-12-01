use diesel::prelude::*;

use super::{
    notification_attachment_row::notification_attachment::dsl as notification_attachment_dsl,
    StorageConnection,
};
use crate::repository_error::RepositoryError;

table! {
    notification_attachment (id) {
        id -> Text,
        file_name -> Text,
        content_type -> Text,
        data -> Binary,
        created_at -> Timestamp,
    }
}

#[derive(Clone, Queryable, Insertable, Debug, PartialEq, Eq, Default)]
#[table_name = "notification_attachment"]
pub struct NotificationAttachmentRow {
    pub id: String,
    pub file_name: String,
    pub content_type: String,
    pub data: Vec<u8>,
    pub created_at: chrono::NaiveDateTime,
}

pub struct NotificationAttachmentRowRepository<'a> {
    connection: &'a StorageConnection,
}

impl<'a> NotificationAttachmentRowRepository<'a> {
    pub fn new(connection: &'a StorageConnection) -> Self {
        NotificationAttachmentRowRepository { connection }
    }

    pub fn insert_one(&self, row: &NotificationAttachmentRow) -> Result<(), RepositoryError> {
        diesel::insert_into(notification_attachment_dsl::notification_attachment)
            .values(row)
            .execute(&self.connection.connection)?;
        Ok(())
    }

    pub fn find_one_by_id(
        &self,
        id: &str,
    ) -> Result<Option<NotificationAttachmentRow>, RepositoryError> {
        let result = notification_attachment_dsl::notification_attachment
            .filter(notification_attachment_dsl::id.eq(id))
            .first(&self.connection.connection)
            .optional()?;
        Ok(result)
    }

    /// File name only, without loading the file itself
    pub fn find_file_name_by_id(&self, id: &str) -> Result<Option<String>, RepositoryError> {
        let result = notification_attachment_dsl::notification_attachment
            .filter(notification_attachment_dsl::id.eq(id))
            .select(notification_attachment_dsl::file_name)
            .first(&self.connection.connection)
            .optional()?;
        Ok(result)
    }
}

#[cfg(test)]
mod test {
    use crate::{
        mock::MockDataInserts, test_db::setup_all, NotificationAttachmentRow,
        NotificationAttachmentRowRepository,
    };

    #[actix_rt::test]
    async fn notification_attachment_row_round_trip() {
        let (_, connection, _, _) = setup_all(
            "notification_attachment_row_round_trip",
            MockDataInserts::none(),
        )
        .await;
        let repo = NotificationAttachmentRowRepository::new(&connection);

        let row = NotificationAttachmentRow {
            id: "attachment_1".to_string(),
            file_name: "Monthly stock report - Dec 2026.xlsx".to_string(),
            content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                .to_string(),
            data: vec![0x50, 0x4b, 0x03, 0x04, 0x00, 0xff],
            created_at: chrono::Utc::now().naive_utc(),
        };
        repo.insert_one(&row).unwrap();

        assert_eq!(repo.find_one_by_id("attachment_1").unwrap(), Some(row));
        assert_eq!(
            repo.find_file_name_by_id("attachment_1").unwrap(),
            Some("Monthly stock report - Dec 2026.xlsx".to_string())
        );
        assert_eq!(repo.find_one_by_id("missing").unwrap(), None);
    }
}
