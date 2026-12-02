//! Middlewares: `async fn(ctx: RequestCtx) -> HookResult<RequestCtx>`, attached with
//! `Resource::middleware(..)` or `<endpoint>.middleware(..)`. They run before the transaction.
//!
//! Efesus cannot see what a middleware checks, so each one is attached as a
//! `DocumentedMiddleware`: the function plus what it means for clients. The OpenAPI document
//! of every endpoint it guards says so.

use efesus::prelude::*;

use crate::app::{AppState, RequestCtx};

/// Admin-only endpoints: the bearer token, or 401.
pub fn admin() -> DocumentedMiddleware<AppState> {
    DocumentedMiddleware::new(require_admin)
        .security(SecurityScheme::bearer("adminToken").description("The server's ADMIN_TOKEN."))
        .responds(401, "The admin token is missing or wrong.")
}

/// Sign-ups: 429 after too many from one client IP in a minute.
pub fn signup_limit() -> DocumentedMiddleware<AppState> {
    DocumentedMiddleware::new(limit_signups).rate_limited()
}

/// Who passed `require_admin`. Hooks read it with `ctx.req.extension::<Admin>()`.
#[derive(Clone)]
pub struct Admin;

/// `Authorization: Bearer <ADMIN_TOKEN>` or `401`.
pub async fn require_admin(mut ctx: RequestCtx) -> HookResult<RequestCtx> {
    let token = ctx.req.bearer_token().unwrap_or_default();
    if !constant_time_eq(token.as_bytes(), ctx.state.admin_token.as_bytes()) {
        return Err(ApiError::unauthorized("Unauthorized").into());
    }
    ctx.req.insert_extension(Admin);
    Ok(ctx)
}

/// 429 after too many sign-ups from one client IP in a minute (see `AppState::signup_limit`).
pub async fn limit_signups(ctx: RequestCtx) -> HookResult<RequestCtx> {
    ctx.state.signup_limit.check(&ctx.req)?;
    Ok(ctx)
}

/// Compares without stopping at the first different byte, so the response time does not tell
/// an attacker how much of a guessed token was right.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use efesus::prelude::*;
    use efesus::{EndpointInfo, EndpointKind};

    use super::{Admin, constant_time_eq, require_admin};
    use crate::app::{AppState, RequestCtx};
    use crate::mailer::Mailer;
    use crate::schema::users;

    fn ctx(authorization: Option<&str>) -> RequestCtx {
        let state = AppState::new(Arc::new(Mailer::new()), "secret".into());
        let mut ctx = RequestCtx::test(state, Some(EndpointInfo::test(&users::TABLE, EndpointKind::Delete)));
        if let Some(value) = authorization {
            ctx.req = Request::test().with_header("authorization", value);
        }
        ctx
    }

    #[tokio::test]
    async fn require_admin_checks_the_token() {
        let ok = require_admin(ctx(Some("Bearer secret"))).await;
        assert!(ok.is_ok_and(|ctx| ctx.req.extension::<Admin>().is_some()));
        assert!(require_admin(ctx(Some("Bearer wrong"))).await.is_err());
        assert!(require_admin(ctx(None)).await.is_err());
    }

    #[test]
    fn compares_tokens() {
        assert!(constant_time_eq(b"secret", b"secret"));
        assert!(!constant_time_eq(b"secret", b"secreT"));
        assert!(!constant_time_eq(b"secret", b"secret!"));
        assert!(!constant_time_eq(b"", b"secret"));
    }
}
