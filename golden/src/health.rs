//! `GET /health`: a custom route. The handler is plain code behind Efesus's wrapper (middlewares,
//! panic catching); nothing of a built-in endpoint runs unless it is called here.

use efesus::prelude::*;

use crate::app::{AppState, RequestCtx};
use crate::schema::users;

/// The route and its documentation (Efesus cannot see what a handler sends).
pub fn route() -> efesus::route::CustomRoute<AppState> {
    route::get("/health").handler(check).doc(
        RouteDocument::new("Health check").description("Answers when the server and its database work.").response(
            200,
            "Up.",
            Shape::json(json!({
                "type": "object",
                "properties": { "status": { "const": "ok" } },
                "required": ["status"],
            })),
        ),
    )
}

/// `200 {"status":"ok"}` when the database answers.
pub async fn check(ctx: RequestCtx) -> Result<Response, Halt> {
    ctx.db.count(&SelectQuery::new(&users::TABLE)).await?;
    Ok(Response::ok(json!({ "status": "ok" })))
}
