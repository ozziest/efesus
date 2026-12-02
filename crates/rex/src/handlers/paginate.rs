use axum::http::StatusCode;

use super::shared::{
    Deleted, NOT_ENABLED, Outcome, Step, base_detail, base_query, check_parents, parents_steps, present_all,
    reject_disabled_features, slot_steps, step, view_steps,
};
use crate::context::{EndpointInfo, ListQuery, RequestCtx};
use crate::endpoints::Paginate;
use crate::error::Halt;
use crate::http::Response;
use crate::query::{Order, Page, PageRequest};

/// `GET /{path}`
///
/// 0. `parents.check`   [Resource::under] → 404
/// 1. `query.parse`     page, per_page [.per_page]; disabled features → 400
/// 2. `query.base`      FROM table [WHERE parent link AND deleted_at IS NULL] ORDER BY pk
/// 3. ▸ before_query    ctx: ListQuery
/// 4. `query.paginate`  COUNT(*) + LIMIT/OFFSET
/// 5. ▸ after_query     ctx: PageResult
/// 6. `view`            [.view | Resource::view | Version::map_records]
/// 7. respond 200 `{ data, pagination }`
pub async fn paginate<S: Send + Sync + 'static>(ctx: RequestCtx<S>, cfg: &Paginate<S>) -> Result<Outcome, Halt> {
    let table = ctx.endpoint.table;

    let parent = check_parents(&ctx.db, &ctx.req, &cfg.common.parents).await?;

    step("query.parse");
    reject_disabled_features(&ctx.req, NOT_ENABLED)?;
    let page = PageRequest::parse(&ctx.req, cfg.per_page)?;

    step("query.base");
    let mut query = base_query(&ctx.endpoint, Deleted::Hidden, parent.as_ref())?;
    query.order_by(table.primary_key, Order::Asc)?;

    let ctx = ListQuery { req: ctx.req, db: ctx.db, state: ctx.state, endpoint: ctx.endpoint, query, page: Some(page) };
    let ctx = cfg.before_query.run(ctx).await?;

    step("query.paginate");
    let page = ctx.page.ok_or_else(|| Halt::internal("a before_query hook set ctx.page to None on paginate"))?;
    let total = ctx.db.count(&ctx.query).await?;
    let offset = page.offset()?;
    let mut rows_query = ctx.query.clone();
    rows_query.limit(page.per_page).offset(offset);
    let data = ctx.db.all(&rows_query).await?;
    let result = Page { data, total, per_page: page.per_page, current_page: page.page, offset };

    let ctx = cfg.after_query.run(ctx.into_result(result)).await?;

    let page = Page { data: present_all(&cfg.common.presenter, &ctx.result.data, &ctx.req)?, ..ctx.result.clone() };
    Ok(Outcome {
        response: Response::json(StatusCode::OK, page.to_json()),
        after_commit: cfg.common.commit_events.defer(&ctx),
    })
}

/// The steps of `paginate` for this config, in order.
pub fn describe_paginate<S: Send + Sync + 'static>(cfg: &Paginate<S>, info: &EndpointInfo) -> Vec<Step> {
    let per_page = match cfg.per_page {
        Some(p) => format!("per_page {}..={} (default {})", p.min, p.max, p.default),
        None => "per_page fixed at 10".to_string(),
    };
    let parents = &cfg.common.parents;
    let base = format!("{} ORDER BY pk ASC", base_detail(info, Deleted::Hidden, parents, &[]));
    let mut steps = parents_steps(parents);
    steps.push(Step::new("query.parse", format!("page, {per_page}")));
    steps.push(Step::new("query.base", base.trim()));
    steps.extend(slot_steps(&cfg.before_query));
    steps.push(Step::new("query.paginate", "COUNT(*) + LIMIT/OFFSET"));
    steps.extend(slot_steps(&cfg.after_query));
    steps.extend(view_steps(&cfg.common.presenter));
    steps
}
