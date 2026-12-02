mod filters;
use self::filters::*;
mod mutations;
use self::mutations::*;
mod types;
use self::types::*;

use async_graphql::*;
use graphql_core::{
    pagination::PaginationInput,
    standard_graphql_error::{validate_auth, StandardGraphqlError},
    ContextExt,
};
use repository::NotificationQueryFilter;
use repository::PaginationOption;
use service::auth::{Resource, ResourceAccessRequest};

#[derive(Default, Clone)]
pub struct NotificationQueryQueries;

#[Object]
impl NotificationQueryQueries {
    pub async fn notification_queries(
        &self,
        ctx: &Context<'_>,
        #[graphql(desc = "Pagination option (first and offset)")] page: Option<PaginationInput>,
        #[graphql(desc = "Filter option")] filter: Option<NotificationQueryFilterInput>,
        #[graphql(desc = "Sort options (only first sort input is evaluated for this endpoint)")]
        sort: Option<Vec<NotificationQuerySortInput>>,
    ) -> Result<NotificationQueriesResponse> {
        let user = validate_auth(
            ctx,
            &ResourceAccessRequest {
                resource: Resource::ReadReportSetup,
            },
        )?;

        let service_context = ctx.service_context(Some(&user))?;

        let configs = service_context
            .service_provider
            .notification_query_service
            .get_notification_queries(
                &service_context,
                page.map(PaginationOption::from),
                filter.map(NotificationQueryFilter::from),
                // Currently only one sort option is supported, use the first from the list.
                sort.and_then(|mut sort_list| sort_list.pop())
                    .map(|sort| sort.to_domain()),
            )
            .map_err(StandardGraphqlError::from_list_error)?;

        Ok(NotificationQueriesResponse::Response(
            NotificationQueryConnector::from_domain(configs),
        ))
    }

    /// Report filters set up on the Queries page
    pub async fn notification_filters(
        &self,
        ctx: &Context<'_>,
    ) -> Result<Vec<NotificationFilterNode>> {
        notification_filters(ctx)
    }

    /// Values for testing SQL that uses filters, as JSON parameters
    pub async fn notification_filter_test_values(
        &self,
        ctx: &Context<'_>,
        sql: String,
        selections: Option<Vec<FilterSelectionInput>>,
    ) -> Result<String> {
        notification_filter_test_values(ctx, sql, selections.unwrap_or_default())
    }

    /// Options for one filter's dropdown, narrowed by what's picked for its parents
    pub async fn notification_filter_options(
        &self,
        ctx: &Context<'_>,
        filter_id: String,
        selections: Option<Vec<FilterSelectionInput>>,
    ) -> Result<Vec<FilterOptionNode>> {
        notification_filter_options(ctx, filter_id, selections.unwrap_or_default())
    }

    /// Options an options query returns as it's being edited, parents on All
    pub async fn notification_filter_options_preview(
        &self,
        ctx: &Context<'_>,
        options_query: String,
        parent_filter_id: Option<String>,
    ) -> Result<Vec<FilterOptionNode>> {
        notification_filter_options_preview(ctx, options_query, parent_filter_id)
    }
}

#[derive(Default, Clone)]
pub struct NotificationQueryMutations;

#[Object]
impl NotificationQueryMutations {
    async fn create_notification_query(
        &self,
        ctx: &Context<'_>,
        input: CreateNotificationQueryInput,
    ) -> Result<ModifyNotificationQueryResponse> {
        create_notification_query(ctx, input)
    }

    async fn update_notification_query(
        &self,
        ctx: &Context<'_>,
        input: UpdateNotificationQueryInput,
    ) -> Result<ModifyNotificationQueryResponse> {
        update_notification_query(ctx, input)
    }

    async fn delete_notification_query(
        &self,
        ctx: &Context<'_>,
        id: String,
    ) -> Result<DeleteNotificationQueryResponse> {
        delete_notification_query(ctx, &id)
    }

    async fn upsert_notification_filter(
        &self,
        ctx: &Context<'_>,
        input: UpsertNotificationFilterInput,
    ) -> Result<NotificationFilterNode> {
        upsert_notification_filter(ctx, input)
    }

    /// Order filters are shown in on reports
    async fn reorder_notification_filters(
        &self,
        ctx: &Context<'_>,
        ids: Vec<String>,
    ) -> Result<bool> {
        reorder_notification_filters(ctx, ids)
    }

    async fn delete_notification_filter(&self, ctx: &Context<'_>, id: String) -> Result<String> {
        delete_notification_filter(ctx, id)
    }
}
