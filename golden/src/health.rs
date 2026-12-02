//! `GET /health`: a custom route. The handler is plain code behind Rex's wrapper (middlewares,
//! panic catching); nothing of a built-in endpoint runs unless it is called here.

use rex::prelude::*;

use crate::app::RequestCtx;
use crate::schema::users;

/// `200 {"status":"ok"}` when the database answers.
pub async fn check(ctx: RequestCtx) -> Result<Response, Halt> {
    ctx.db.count(&SelectQuery::new(&users::TABLE)).await?;
    Ok(Response::ok(json!({ "status": "ok" })))
}
