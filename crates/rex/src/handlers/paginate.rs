use axum::http::StatusCode;

use super::shared::{NOT_ENABLED, Outcome, Step, reject_disabled_features, slot_steps, step};
use crate::context::{ListQuery, RequestCtx};
use crate::endpoints::Paginate;
use crate::error::Halt;
use crate::http::Response;
use crate::query::{Order, Page, PageRequest, SelectQuery};

/// `GET /{path}`
///
/// 1. `query.parse`     page, per_page [.per_page]; disabled features → 400
/// 2. `query.base`      FROM table ORDER BY pk
/// 3. ▸ before_query    ctx: ListQuery
/// 4. `query.paginate`  COUNT(*) + LIMIT/OFFSET
/// 5. ▸ after_query     ctx: PageResult
/// 6. respond 200 `{ data, pagination }`
pub async fn paginate<S: Send + Sync + 'static>(ctx: RequestCtx<S>, cfg: &Paginate<S>) -> Result<Outcome, Halt> {
    let table = ctx.endpoint.table;

    step("query.parse");
    reject_disabled_features(&ctx.req, NOT_ENABLED)?;
    let page = PageRequest::parse(&ctx.req, cfg.per_page)?;

    step("query.base");
    let mut query = SelectQuery::new(table);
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

    Ok(Outcome {
        response: Response::json(StatusCode::OK, ctx.result.to_json()),
        after_commit: cfg.common.commit_events.defer(&ctx),
    })
}

/// The steps of `paginate` for this config, in order.
pub fn describe_paginate<S: Send + Sync + 'static>(cfg: &Paginate<S>) -> Vec<Step> {
    let per_page = match cfg.per_page {
        Some(p) => format!("per_page {}..={} (default {})", p.min, p.max, p.default),
        None => "per_page fixed at 10".to_string(),
    };
    let mut steps =
        vec![Step::new("query.parse", format!("page, {per_page}")), Step::new("query.base", "ORDER BY pk ASC")];
    steps.extend(slot_steps(&cfg.before_query));
    steps.push(Step::new("query.paginate", "COUNT(*) + LIMIT/OFFSET"));
    steps.extend(slot_steps(&cfg.after_query));
    steps
}
