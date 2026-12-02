use axum::http::StatusCode;

use super::shared::{
    Deleted, Outcome, Step, base_detail, check_parents, find, include_steps, item_query, load_includes, parents_steps,
    parse_id, present, slot_steps, step, view_steps,
};
use crate::context::{EndpointInfo, ResourceCtx, ShowQuery};
use crate::endpoints::Show;
use crate::error::Halt;
use crate::http::Response;
use crate::query;

/// `GET /{path}/{id}`
///
/// 0. `parents.check` [Resource::under] → 404
/// 1. `query.parse`   fields, q, trashed [if opened]; anything not opened → 400
/// 2. `query.base`    WHERE pk = {id} [AND parent link] [AND deleted_at IS NULL (unless trashed)] (id checked → 400)
/// 3. ▸ before_query  ctx: ShowQuery (`ctx.conditions` can still change)
/// 4. `query.find`    + (q); → 404 "The item is not found on <table>."
///    `include.load`  [.include] one IN (..) query per relation in `?with=`
/// 5. ▸ after_query   ctx: ShowResult
/// 6. `view`          [.view | Resource::view | Version::map_records | fields]
/// 7. respond 200 with the item
pub async fn show<S: Send + Sync + 'static>(ctx: ResourceCtx<S>, cfg: &Show<S>) -> Result<Outcome, Halt> {
    let parent = check_parents(&ctx.db, &ctx.req, &cfg.common.parents).await?;

    step("query.parse");
    let conditions = query::parse(&ctx.req, &cfg.query, ctx.endpoint.table, false)?;

    step("query.base");
    let id = parse_id(&ctx.req, &ctx.endpoint)?;
    let deleted = if conditions.trashed() { Deleted::Included } else { Deleted::Hidden };
    let query = item_query(&ctx.endpoint, id, deleted, parent.as_ref())?;

    let ctx = ShowQuery { req: ctx.req, db: ctx.db, state: ctx.state, endpoint: ctx.endpoint, query, conditions };
    let ctx = cfg.before_query.run(ctx).await?;

    step("query.find");
    let mut query = ctx.query.clone();
    query::apply_filter(&mut query, &ctx.conditions);
    let mut item = find(&ctx.db, &query).await?;
    load_includes(&ctx.db, &ctx.req, &cfg.query, &ctx.conditions.with, std::slice::from_mut(&mut item)).await?;

    let ctx = cfg.after_query.run(ctx.into_result(item)).await?;

    let body = present(&cfg.common.presenter, &ctx.item, &ctx.req, ctx.conditions.fields.as_deref())?;
    Ok(Outcome { response: Response::json(StatusCode::OK, body), after_commit: cfg.common.commit_events.defer(&ctx) })
}

/// The steps of `show` for this config, in order.
pub fn describe_show<S: Send + Sync + 'static>(cfg: &Show<S>, info: &EndpointInfo) -> Vec<Step> {
    let parse = cfg.query.describe();
    let parse = if parse.is_empty() { "no query features".to_string() } else { parse.join(" · ") };
    let parents = &cfg.common.parents;
    let mut steps = parents_steps(parents);
    steps.push(Step::new("query.parse", parse));
    steps.push(Step::new("query.base", base_detail(info, Deleted::Hidden, parents, &["pk = {id}"])));
    steps.extend(slot_steps(&cfg.before_query));
    let filter = query::describe_apply(&cfg.query, false);
    let find = if filter.is_empty() { "LIMIT 1 → 404".to_string() } else { format!("{filter} · LIMIT 1 → 404") };
    steps.push(Step::new("query.find", find));
    steps.extend(include_steps(&cfg.query));
    steps.extend(slot_steps(&cfg.after_query));
    steps.extend(view_steps(&cfg.common.presenter));
    steps
}
