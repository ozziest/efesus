use rex::prelude::*;

use crate::app::{BeforeInsert, ListQuery, ShowQuery};
use crate::schema::{posts, users};

pub async fn author_must_exist(ctx: BeforeInsert) -> HookResult<BeforeInsert> {
    let user_id = ctx.form.require_i64(posts::USER_ID)?;
    let mut query = SelectQuery::new(&users::TABLE);
    query.where_eq(users::ID, user_id)?;
    if !ctx.db.exists(&query).await? {
        return Err(ApiError::bad_request(format!("Invalid value: user_id = {user_id}")).into());
    }
    Ok(ctx)
}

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
