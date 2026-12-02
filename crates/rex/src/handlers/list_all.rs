use axum::http::StatusCode;

use super::shared::{
    Deleted, NOT_ENABLED_WITHOUT_PAGES, Outcome, Step, base_detail, base_query, check_parents, parents_steps,
    present_all, reject_disabled_features, slot_steps, step, view_steps,
};
use crate::context::{EndpointInfo, ListQuery, RequestCtx};
use crate::endpoints::ListAll;
use crate::error::Halt;
use crate::http::Response;
use crate::query::Order;
use crate::record::Record;

/// `GET /{path}/all`
///
/// 0. `parents.check`   [Resource::under] → 404
/// 1. `query.parse`     no query features (`page` and `per_page` included) → 400 if sent
/// 2. `query.base`      FROM table [WHERE parent link AND deleted_at IS NULL] ORDER BY pk
/// 3. ▸ before_query    ctx: ListQuery (`page: None`)
/// 4. `query.all`       every matching row, no LIMIT
/// 5. ▸ after_query     ctx: AllResult
/// 6. `view`            [.view | Resource::view | Version::map_records]
/// 7. respond 200 with an array
pub async fn list_all<S: Send + Sync + 'static>(ctx: RequestCtx<S>, cfg: &ListAll<S>) -> Result<Outcome, Halt> {
    let table = ctx.endpoint.table;

    let parent = check_parents(&ctx.db, &ctx.req, &cfg.common.parents).await?;

    step("query.parse");
    reject_disabled_features(&ctx.req, NOT_ENABLED_WITHOUT_PAGES)?;

    step("query.base");
    let mut query = base_query(&ctx.endpoint, Deleted::Hidden, parent.as_ref())?;
    query.order_by(table.primary_key, Order::Asc)?;

    let ctx = ListQuery { req: ctx.req, db: ctx.db, state: ctx.state, endpoint: ctx.endpoint, query, page: None };
    let ctx = cfg.before_query.run(ctx).await?;

    step("query.all");
    let rows = ctx.db.all(&ctx.query).await?;

    let ctx = cfg.after_query.run(ctx.into_all(rows)).await?;

    let rows = present_all(&cfg.common.presenter, &ctx.result, &ctx.req)?;
    let body = rows.iter().map(Record::to_json).collect::<Vec<_>>();
    Ok(Outcome {
        response: Response::json(StatusCode::OK, serde_json::Value::Array(body)),
        after_commit: cfg.common.commit_events.defer(&ctx),
    })
}

/// The steps of `list_all` for this config, in order.
pub fn describe_list_all<S: Send + Sync + 'static>(cfg: &ListAll<S>, info: &EndpointInfo) -> Vec<Step> {
    let parents = &cfg.common.parents;
    let base = format!("{} ORDER BY pk ASC", base_detail(info, Deleted::Hidden, parents, &[]));
    let mut steps = parents_steps(parents);
    steps.push(Step::new("query.parse", "no query features"));
    steps.push(Step::new("query.base", base.trim()));
    steps.extend(slot_steps(&cfg.before_query));
    steps.push(Step::new("query.all", "no LIMIT"));
    steps.extend(slot_steps(&cfg.after_query));
    steps.extend(view_steps(&cfg.common.presenter));
    steps
}
