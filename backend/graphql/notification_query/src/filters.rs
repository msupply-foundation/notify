//! Report filters: set up on the Queries page, picked on each report

use std::collections::HashMap;

use async_graphql::*;
use graphql_core::{
    standard_graphql_error::{validate_auth, StandardGraphqlError},
    ContextExt,
};
use repository::{FilterType, NotificationFilterRow, NotificationFilterRowRepository};
use service::{
    auth::{Resource, ResourceAccessRequest},
    notification_filter::{
        delete_filter, options_for_filter, upsert_filter, FilterError, FilterOption,
        FilterSelection, ModifyFilterError, UpsertFilter,
    },
};

#[derive(Enum, Copy, Clone, PartialEq, Eq, Debug)]
pub enum FilterTypeNode {
    List,
    Lookback,
    Text,
}

impl From<FilterType> for FilterTypeNode {
    fn from(t: FilterType) -> Self {
        match t {
            FilterType::List => FilterTypeNode::List,
            FilterType::Lookback => FilterTypeNode::Lookback,
            FilterType::Text => FilterTypeNode::Text,
        }
    }
}

impl From<FilterTypeNode> for FilterType {
    fn from(t: FilterTypeNode) -> Self {
        match t {
            FilterTypeNode::List => FilterType::List,
            FilterTypeNode::Lookback => FilterType::Lookback,
            FilterTypeNode::Text => FilterType::Text,
        }
    }
}

#[derive(SimpleObject)]
pub struct NotificationFilterNode {
    pub id: String,
    pub name: String,
    /// Name the SQL uses, e.g. store_ids
    pub key: String,
    pub filter_type: FilterTypeNode,
    /// List filters: SQL returning value, label
    pub options_query: String,
    pub multi_select: bool,
    /// Filter whose picks narrow this one's options
    pub parent_filter_id: Option<String>,
    /// Reports offer "All" for this filter
    pub include_all: bool,
}

impl From<NotificationFilterRow> for NotificationFilterNode {
    fn from(row: NotificationFilterRow) -> Self {
        NotificationFilterNode {
            id: row.id,
            name: row.name,
            key: row.key,
            filter_type: row.filter_type.into(),
            options_query: row.options_query,
            multi_select: row.multi_select,
            parent_filter_id: row.parent_filter_id,
            include_all: row.include_all,
        }
    }
}

#[derive(SimpleObject)]
pub struct FilterOptionNode {
    pub value: String,
    pub label: String,
}

impl From<FilterOption> for FilterOptionNode {
    fn from(o: FilterOption) -> Self {
        FilterOptionNode {
            value: o.value,
            label: o.label,
        }
    }
}

#[derive(InputObject, Clone)]
pub struct UpsertNotificationFilterInput {
    pub id: String,
    pub name: String,
    pub key: String,
    pub filter_type: FilterTypeNode,
    #[graphql(default)]
    pub options_query: String,
    #[graphql(default = true)]
    pub multi_select: bool,
    pub parent_filter_id: Option<String>,
    #[graphql(default = true)]
    pub include_all: bool,
}

/// What's been picked for one filter
#[derive(InputObject, Clone)]
pub struct FilterSelectionInput {
    pub filter_id: String,
    #[graphql(default)]
    pub all: bool,
    #[graphql(default)]
    pub values: Vec<String>,
}

/// Reading filters and their options: report admins too (they pick values)
fn read_context(ctx: &Context<'_>) -> Result<service::service_provider::ServiceContext> {
    let user = validate_auth(
        ctx,
        &ResourceAccessRequest {
            resource: Resource::ReadReportSetup,
        },
    )?;
    Ok(ctx.service_context(Some(&user))?)
}

/// Setting filters up: server admins only (they contain SQL)
fn admin_context(ctx: &Context<'_>) -> Result<service::service_provider::ServiceContext> {
    let user = validate_auth(
        ctx,
        &ResourceAccessRequest {
            resource: Resource::ServerAdmin,
        },
    )?;
    Ok(ctx.service_context(Some(&user))?)
}

fn modify_error(error: ModifyFilterError) -> Error {
    match error {
        ModifyFilterError::BadUserInput(s) => StandardGraphqlError::BadUserInput(s),
        ModifyFilterError::DatabaseError(e) => {
            StandardGraphqlError::InternalError(format!("{:?}", e))
        }
    }
    .extend()
}

fn filter_error(error: FilterError) -> Error {
    StandardGraphqlError::BadUserInput(match error {
        FilterError::InvalidParent(s) | FilterError::InvalidLookback(s) => s,
        FilterError::OptionsQueryFailed { filter, error } => {
            format!("The options query for \"{}\" failed: {}", filter, error)
        }
    })
    .extend()
}

pub fn notification_filters(ctx: &Context<'_>) -> Result<Vec<NotificationFilterNode>> {
    let service_context = read_context(ctx)?;
    let rows = NotificationFilterRowRepository::new(&service_context.connection)
        .find_all()
        .map_err(|e| StandardGraphqlError::InternalError(format!("{:?}", e)).extend())?;
    Ok(rows.into_iter().map(NotificationFilterNode::from).collect())
}

pub fn notification_filter_options(
    ctx: &Context<'_>,
    filter_id: String,
    selections: Vec<FilterSelectionInput>,
) -> Result<Vec<FilterOptionNode>> {
    let service_context = read_context(ctx)?;
    let selections: HashMap<String, FilterSelection> = selections
        .into_iter()
        .map(|s| {
            (
                s.filter_id,
                FilterSelection {
                    all: s.all,
                    values: s.values,
                },
            )
        })
        .collect();
    let options = options_for_filter(
        &service_context,
        &filter_id,
        &selections,
        chrono::Utc::now(),
    )
    .map_err(filter_error)?;
    Ok(options.into_iter().map(FilterOptionNode::from).collect())
}

pub fn notification_filter_options_preview(
    ctx: &Context<'_>,
    options_query: String,
    parent_filter_id: Option<String>,
) -> Result<Vec<FilterOptionNode>> {
    let service_context = admin_context(ctx)?;
    let options = service::notification_filter::preview_filter_options(
        &service_context,
        &options_query,
        parent_filter_id,
        chrono::Utc::now(),
    )
    .map_err(filter_error)?;
    Ok(options.into_iter().map(FilterOptionNode::from).collect())
}

pub fn upsert_notification_filter(
    ctx: &Context<'_>,
    input: UpsertNotificationFilterInput,
) -> Result<NotificationFilterNode> {
    let service_context = admin_context(ctx)?;
    let row = upsert_filter(
        &service_context,
        UpsertFilter {
            id: input.id,
            name: input.name,
            key: input.key,
            filter_type: input.filter_type.into(),
            options_query: input.options_query,
            multi_select: input.multi_select,
            parent_filter_id: input.parent_filter_id,
            include_all: input.include_all,
        },
    )
    .map_err(modify_error)?;
    Ok(row.into())
}

pub fn reorder_notification_filters(ctx: &Context<'_>, ids: Vec<String>) -> Result<bool> {
    let service_context = admin_context(ctx)?;
    service::notification_filter::reorder_filters(&service_context, &ids).map_err(modify_error)?;
    Ok(true)
}

pub fn delete_notification_filter(ctx: &Context<'_>, id: String) -> Result<String> {
    let service_context = admin_context(ctx)?;
    delete_filter(&service_context, &id).map_err(modify_error)?;
    Ok(id)
}

/// Values for testing SQL that uses filters: the filters it uses, with the
/// given picks, as JSON parameters ({"store_ids": "'a', 'b'", ...})
pub fn notification_filter_test_values(
    ctx: &Context<'_>,
    sql: String,
    selections: Vec<FilterSelectionInput>,
) -> Result<String> {
    let service_context = admin_context(ctx)?;
    let selections: HashMap<String, FilterSelection> = selections
        .into_iter()
        .map(|s| {
            (
                s.filter_id,
                FilterSelection {
                    all: s.all,
                    values: s.values,
                },
            )
        })
        .collect();
    let values = service::notification_filter::filter_values_for_sql(
        &service_context,
        &sql,
        &selections,
        chrono::Utc::now(),
    )
    .map_err(filter_error)?;
    Ok(serde_json::to_string(&values).unwrap_or_else(|_| "{}".to_string()))
}
