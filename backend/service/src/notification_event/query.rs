use repository::{
    EqualFilter, NotificationEvent, NotificationEventFilter, NotificationEventRepository,
    NotificationEventSort, PaginationOption,
};
use util::number_conversions::i64_to_u32;

use crate::{
    get_default_pagination, service_provider::ServiceContext, ListError, ListResult,
    SingleRecordError,
};

pub const MAX_LIMIT: u32 = 1000;
pub const MIN_LIMIT: u32 = 1;

pub fn get_notification_events(
    ctx: &ServiceContext,
    pagination: Option<PaginationOption>,
    filter: Option<NotificationEventFilter>,
    sort: Option<NotificationEventSort>,
) -> Result<ListResult<NotificationEvent>, ListError> {
    let pagination = get_default_pagination(pagination, MAX_LIMIT, MIN_LIMIT)?;
    let repository = NotificationEventRepository::new(&ctx.connection);
    let filter = limit_to_own_reports(ctx, filter)?;

    Ok(ListResult {
        rows: repository.query(pagination, filter.clone(), sort)?,
        count: i64_to_u32(repository.count(filter)?),
    })
}

pub fn get_notification_event(
    ctx: &ServiceContext,
    id: String,
) -> Result<NotificationEvent, SingleRecordError> {
    let repository = NotificationEventRepository::new(&ctx.connection);

    let mut result = repository
        .query_by_filter(NotificationEventFilter::new().id(EqualFilter::equal_to(&id)))?;

    if let Some(record) = result.pop() {
        Ok(record)
    } else {
        Err(SingleRecordError::NotFound(id))
    }
}

/// Report admins only see events from the reports they own
fn limit_to_own_reports(
    ctx: &ServiceContext,
    filter: Option<NotificationEventFilter>,
) -> Result<Option<NotificationEventFilter>, ListError> {
    if crate::auth::is_server_admin(ctx) {
        return Ok(filter);
    }
    let owned: Vec<String> = repository::NotificationConfigRepository::new(&ctx.connection)
        .query_by_filter(
            repository::NotificationConfigFilter::new()
                .owner_user_id(repository::EqualFilter::equal_to(&ctx.user_id)),
        )?
        .into_iter()
        .map(|config| config.id)
        .collect();

    let mut filter = filter.unwrap_or_default();
    // Keep a filter for one of their own reports; otherwise all their reports
    let asked_for_own = filter
        .notification_config_id
        .as_ref()
        .and_then(|f| f.equal_to.as_ref())
        .map(|id| owned.contains(id))
        .unwrap_or(false);
    if !asked_for_own {
        filter.notification_config_id = Some(repository::EqualFilter::equal_any(owned));
    }
    Ok(Some(filter))
}
