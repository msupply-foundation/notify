use super::{
    notification_filter_row::notification_filter::dsl as notification_filter_dsl, StorageConnection,
};
use crate::repository_error::RepositoryError;
use chrono::NaiveDateTime;
use diesel::prelude::*;
use diesel_derive_enum::DbEnum;

table! {
    notification_filter (id) {
        id -> Text,
        name -> Text,
        key -> Text,
        filter_type -> crate::db_diesel::notification_filter_row::FilterTypeMapping,
        options_query -> Text,
        multi_select -> Bool,
        parent_filter_id -> Nullable<Text>,
        created_at -> Timestamp,
        updated_at -> Timestamp,
        include_all -> Bool,
        sort_order -> Integer,
    }
}

#[derive(DbEnum, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[DbValueStyle = "SCREAMING_SNAKE_CASE"]
pub enum FilterType {
    /// Pick values from a list returned by options_query
    #[default]
    List,
    /// A period counted back from the send time
    Lookback,
    /// Free text
    Text,
}

#[derive(
    Clone, Queryable, Identifiable, Insertable, AsChangeset, Debug, PartialEq, Eq, Default,
)]
#[changeset_options(treat_none_as_null = "true")]
#[table_name = "notification_filter"]
pub struct NotificationFilterRow {
    pub id: String,
    pub name: String,
    /// Name the SQL uses, e.g. store_ids
    pub key: String,
    pub filter_type: FilterType,
    pub options_query: String,
    pub multi_select: bool,
    /// Filter whose selection narrows this one's options
    pub parent_filter_id: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    /// Reports offer "All" for this filter
    pub include_all: bool,
    /// Position on reports, smallest first
    pub sort_order: i32,
}

pub struct NotificationFilterRowRepository<'a> {
    connection: &'a StorageConnection,
}

impl<'a> NotificationFilterRowRepository<'a> {
    pub fn new(connection: &'a StorageConnection) -> Self {
        NotificationFilterRowRepository { connection }
    }

    pub fn insert_one(&self, row: &NotificationFilterRow) -> Result<(), RepositoryError> {
        diesel::insert_into(notification_filter_dsl::notification_filter)
            .values(row)
            .execute(&self.connection.connection)?;
        Ok(())
    }

    pub fn update_one(&self, row: &NotificationFilterRow) -> Result<(), RepositoryError> {
        diesel::update(row)
            .set(row)
            .execute(&self.connection.connection)?;
        Ok(())
    }

    pub fn delete(&self, id: &str) -> Result<(), RepositoryError> {
        diesel::delete(notification_filter_dsl::notification_filter)
            .filter(notification_filter_dsl::id.eq(id))
            .execute(&self.connection.connection)?;
        Ok(())
    }

    pub fn find_one_by_id(
        &self,
        id: &str,
    ) -> Result<Option<NotificationFilterRow>, RepositoryError> {
        let result = notification_filter_dsl::notification_filter
            .filter(notification_filter_dsl::id.eq(id))
            .first(&self.connection.connection)
            .optional()?;
        Ok(result)
    }

    pub fn find_all(&self) -> Result<Vec<NotificationFilterRow>, RepositoryError> {
        let result = notification_filter_dsl::notification_filter
            .order((
                notification_filter_dsl::sort_order.asc(),
                notification_filter_dsl::name.asc(),
            ))
            .load(&self.connection.connection)?;
        Ok(result)
    }
}

#[cfg(test)]
mod test {
    use crate::{
        mock::MockDataInserts, test_db::setup_all, FilterType, NotificationFilterRow,
        NotificationFilterRowRepository,
    };

    #[actix_rt::test]
    async fn notification_filter_row_crud() {
        let (_, connection, _, _) =
            setup_all("notification_filter_row_crud", MockDataInserts::none()).await;
        let repo = NotificationFilterRowRepository::new(&connection);
        let now = chrono::Utc::now().naive_utc();

        let district = NotificationFilterRow {
            id: "district".to_string(),
            name: "District".to_string(),
            key: "district_ids".to_string(),
            filter_type: FilterType::List,
            options_query: "SELECT id as value, name as label FROM district".to_string(),
            multi_select: true,
            parent_filter_id: None,
            created_at: now,
            updated_at: now,
            include_all: true,
            sort_order: 0,
        };
        let store = NotificationFilterRow {
            id: "store".to_string(),
            name: "Store".to_string(),
            key: "store_ids".to_string(),
            parent_filter_id: Some("district".to_string()),
            ..district.clone()
        };
        repo.insert_one(&district).unwrap();
        repo.insert_one(&store).unwrap();

        assert_eq!(repo.find_one_by_id("store").unwrap(), Some(store.clone()));
        assert_eq!(
            repo.find_all().unwrap(),
            vec![district.clone(), store.clone()]
        );

        // Keys are unique
        let duplicate = NotificationFilterRow {
            id: "other".to_string(),
            ..store.clone()
        };
        assert!(repo.insert_one(&duplicate).is_err());

        let lookback = NotificationFilterRow {
            filter_type: FilterType::Lookback,
            parent_filter_id: None,
            ..store.clone()
        };
        repo.update_one(&lookback).unwrap();
        assert_eq!(repo.find_one_by_id("store").unwrap(), Some(lookback));

        repo.delete("store").unwrap();
        assert_eq!(repo.find_one_by_id("store").unwrap(), None);
    }
}
