//! Middlewares: `async fn(ctx: RequestCtx) -> HookResult<RequestCtx>`, attached with
//! `Resource::middleware(..)` or `<endpoint>.middleware(..)`. They run before the transaction.

use rex::prelude::*;

use crate::app::RequestCtx;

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
    use super::constant_time_eq;

    #[test]
    fn compares_tokens() {
        assert!(constant_time_eq(b"secret", b"secret"));
        assert!(!constant_time_eq(b"secret", b"secreT"));
        assert!(!constant_time_eq(b"secret", b"secret!"));
        assert!(!constant_time_eq(b"", b"secret"));
    }
}
