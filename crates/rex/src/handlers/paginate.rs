use axum::http::StatusCode;

use super::shared::{
    Deleted, Outcome, Step, base_detail, base_query, check_parents, include_steps, load_includes, parents_steps,
    present_all, slot_steps, step, view_steps,
};
use crate::context::{EndpointInfo, ListQuery, ResourceCtx};
use crate::endpoints::Paginate;
use crate::error::Halt;
use crate::http::Response;
use crate::query::{self, Page, PageRequest};

/// `GET /{path}`
///
/// 0. `parents.check`   [Resource::under] → 404
/// 1. `query.parse`     page, per_page [.per_page], fields, sort, q, trashed [if opened]; anything not opened → 400
/// 2. `query.base`      FROM table [WHERE parent link AND deleted_at IS NULL (unless trashed)]
/// 3. ▸ before_query    ctx: ListQuery (`ctx.conditions` can still change)
/// 4. `query.paginate`  + (q) + ORDER BY sort, pk; COUNT(*) + LIMIT/OFFSET
///    `include.load`    [.include] one IN (..) query per relation in `?with=`
/// 5. ▸ after_query     ctx: PageResult
/// 6. `view`            [.view | Resource::view | Version::map_records | fields]
/// 7. respond 200 `{ data, pagination }`
pub async fn paginate<S: Send + Sync + 'static>(ctx: ResourceCtx<S>, cfg: &Paginate<S>) -> Result<Outcome, Halt> {
    let table = ctx.endpoint.table;
    let parent = check_parents(&ctx.db, &ctx.req, &cfg.common.parents).await?;

    step("query.parse");
    let page = PageRequest::parse(&ctx.req, cfg.per_page)?;
    let conditions = query::parse(&ctx.req, &cfg.query, table, true)?;

    step("query.base");
    let deleted = if conditions.trashed() { Deleted::Included } else { Deleted::Hidden };
    let query = base_query(&ctx.endpoint, deleted, parent.as_ref())?;

    let ctx = ListQuery {
        req: ctx.req,
        db: ctx.db,
        state: ctx.state,
        endpoint: ctx.endpoint,
        query,
        page: Some(page),
        conditions,
    };
    let ctx = cfg.before_query.run(ctx).await?;

    step("query.paginate");
    let page = ctx.page.ok_or_else(|| Halt::internal("a before_query hook set ctx.page to None on paginate"))?;
    let mut query = ctx.query.clone();
    query::apply(&mut query, &ctx.conditions)?;
    let total = ctx.db.count(&query).await?;
    let offset = page.offset()?;
    query.limit(page.per_page).offset(offset);
    let mut data = ctx.db.all(&query).await?;
    load_includes(&ctx.db, &ctx.req, &cfg.query, &ctx.conditions.with, &mut data).await?;
    let result = Page { data, total, per_page: page.per_page, current_page: page.page, offset };

    let ctx = cfg.after_query.run(ctx.into_result(result)).await?;

    let fields = ctx.conditions.fields.as_deref();
    let data = present_all(&cfg.common.presenter, &ctx.result.data, &ctx.req, fields)?;
    let page = Page { data, ..ctx.result.clone() };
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
    let mut parse = vec![format!("page, {per_page}")];
    parse.extend(cfg.query.describe());
    let parents = &cfg.common.parents;
    let mut steps = parents_steps(parents);
    steps.push(Step::new("query.parse", parse.join(" · ")));
    steps.push(Step::new("query.base", base_detail(info, Deleted::Hidden, parents, &[])));
    steps.extend(slot_steps(&cfg.before_query));
    let apply = query::describe_apply(&cfg.query, true);
    steps.push(Step::new("query.paginate", format!("{apply} · COUNT(*) + LIMIT/OFFSET")));
    steps.extend(include_steps(&cfg.query));
    steps.extend(slot_steps(&cfg.after_query));
    steps.extend(view_steps(&cfg.common.presenter));
    steps
}
