use efesus::prelude::*;

use crate::app::{ListQuery, ShowQuery};
use crate::schema::posts;

/// Drafts are not listed.
pub async fn only_published(mut ctx: ListQuery) -> HookResult<ListQuery> {
    ctx.query.where_eq(posts::PUBLISHED, true)?;
    Ok(ctx)
}

/// A draft is a 404 for readers.
pub async fn only_published_item(mut ctx: ShowQuery) -> HookResult<ShowQuery> {
    ctx.query.where_eq(posts::PUBLISHED, true)?;
    Ok(ctx)
}
