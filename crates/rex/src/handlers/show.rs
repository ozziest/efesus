use axum::http::StatusCode;

use super::shared::{
    Deleted, NOT_ENABLED, Outcome, Step, base_detail, check_parents, find, item_query, parents_steps, parse_id,
    present, reject_disabled_features, slot_steps, step, view_steps,
};
use crate::context::{EndpointInfo, RequestCtx, ShowQuery};
use crate::endpoints::Show;
use crate::error::Halt;
use crate::http::Response;

/// `GET /{path}/{id}`
///
/// 0. `parents.check` [Resource::under] → 404
/// 1. `query.parse`   disabled features → 400
/// 2. `query.base`    WHERE pk = {id} [AND parent link] [AND deleted_at IS NULL] (id checked against the pk type → 400)
/// 3. ▸ before_query  ctx: ShowQuery
/// 4. `query.find`    → 404 "The item is not found on <table>."
/// 5. ▸ after_query   ctx: ShowResult
/// 6. `view`          [.view | Resource::view | Version::map_records]
/// 7. respond 200 with the item
pub async fn show<S: Send + Sync + 'static>(ctx: RequestCtx<S>, cfg: &Show<S>) -> Result<Outcome, Halt> {
    let parent = check_parents(&ctx.db, &ctx.req, &cfg.common.parents).await?;

    step("query.parse");
    reject_disabled_features(&ctx.req, NOT_ENABLED)?;

    step("query.base");
    let id = parse_id(&ctx.req, &ctx.endpoint)?;
    let query = item_query(&ctx.endpoint, id, Deleted::Hidden, parent.as_ref())?;

    let ctx = ShowQuery { req: ctx.req, db: ctx.db, state: ctx.state, endpoint: ctx.endpoint, query };
    let ctx = cfg.before_query.run(ctx).await?;

    step("query.find");
    let item = find(&ctx.db, &ctx.query).await?;

    let ctx = cfg.after_query.run(ctx.into_result(item)).await?;

    let body = present(&cfg.common.presenter, &ctx.item, &ctx.req)?;
    Ok(Outcome { response: Response::json(StatusCode::OK, body), after_commit: cfg.common.commit_events.defer(&ctx) })
}

/// The steps of `show` for this config, in order.
pub fn describe_show<S: Send + Sync + 'static>(cfg: &Show<S>, info: &EndpointInfo) -> Vec<Step> {
    let parents = &cfg.common.parents;
    let mut steps = parents_steps(parents);
    steps.push(Step::new("query.parse", "no query features"));
    steps.push(Step::new("query.base", base_detail(info, Deleted::Hidden, parents, &["pk = {id}"])));
    steps.extend(slot_steps(&cfg.before_query));
    steps.push(Step::new("query.find", "LIMIT 1 → 404"));
    steps.extend(slot_steps(&cfg.after_query));
    steps.extend(view_steps(&cfg.common.presenter));
    steps
}
