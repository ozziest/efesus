use efesus::prelude::*;

use crate::app::{AfterInsert, BeforeDelete, BeforeInsert};
use crate::schema::{posts, users};

// docs:start normalize_email
/// `Ada@Example.COM` → `ada@example.com`. Runs after validation, so the email is present.
pub async fn normalize_email(mut ctx: BeforeInsert) -> HookResult<BeforeInsert> {
    let email = ctx.form.require_str(users::EMAIL)?.to_lowercase();
    ctx.form.set(users::EMAIL, email);
    Ok(ctx)
}
// docs:end normalize_email

// docs:start email_must_be_unique
pub async fn email_must_be_unique(ctx: BeforeInsert) -> HookResult<BeforeInsert> {
    let mut query = SelectQuery::new(&users::TABLE);
    query.where_eq(users::EMAIL, ctx.form.require_str(users::EMAIL)?)?;
    if ctx.db.exists(&query).await? {
        return Err(ApiError::bad_request("The email is already in use.").into());
    }
    Ok(ctx)
}
// docs:end email_must_be_unique

// docs:start send_welcome_email
/// Mail cannot be undone, so it runs only after the user row is committed.
pub async fn send_welcome_email(ctx: AfterInsert) -> TaskResult {
    let email = ctx.item.require_str(users::EMAIL)?;
    ctx.state.mailer.send_welcome(email).await
}
// docs:end send_welcome_email

/// Counts soft-deleted posts too: their rows still reference the user (the foreign key would
/// refuse the DELETE). Remove them for real with `DELETE /posts/{id}/force`.
pub async fn refuse_if_user_has_posts(ctx: BeforeDelete) -> HookResult<BeforeDelete> {
    let mut query = SelectQuery::new(&posts::TABLE);
    query.where_eq(posts::USER_ID, ctx.item.require_i64(users::ID)?)?;
    let count = ctx.db.count(&query).await?;
    if count > 0 {
        return Err(ApiError::new(StatusCode::CONFLICT, format!("The user still has {count} post(s).")).into());
    }
    Ok(ctx)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use efesus::prelude::*;
    use efesus::{EndpointInfo, EndpointKind};

    use super::normalize_email;
    use crate::app::{AppState, BeforeInsert};
    use crate::mailer::Mailer;
    use crate::schema::users;

    // A hook is a plain async function: build a context, call it, check the result.
    // docs:start hook_unit_test
    #[tokio::test]
    async fn lowercases_the_email() -> Result<(), Halt> {
        let state = AppState::new(Arc::new(Mailer::new()), String::new());
        let endpoint = EndpointInfo::test(&users::TABLE, EndpointKind::Insert);
        let ctx = BeforeInsert::test(state, endpoint, Record::new().with(users::EMAIL, "Ada@Example.COM"));

        let ctx = normalize_email(ctx).await?;

        assert_eq!(ctx.form.require_str(users::EMAIL)?, "ada@example.com");
        Ok(())
    }
    // docs:end hook_unit_test
}
