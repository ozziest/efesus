use super::shared::{Outcome, Step, find, item_query, parse_id, pk_value, slot_steps, step};
use crate::context::{ItemQuery, RequestCtx};
use crate::endpoints::Delete;
use crate::error::Halt;
use crate::http::Response;
use crate::query::write;

/// `DELETE /{path}/{id}`
///
/// 1. `query.base`     WHERE pk = {id}
/// 2. ▸ before_query   ctx: ItemQuery
/// 3. `query.find`     → 404
/// 4. ▸ after_query    ctx: FoundItem
/// 5. ▸ before_delete  ctx: BeforeDelete
/// 6. `action.delete`  DELETE .. WHERE pk
/// 7. ▸ after_delete   ctx: AfterDelete
/// 8. respond 204
pub async fn delete<S: Send + Sync + 'static>(ctx: RequestCtx<S>, cfg: &Delete<S>) -> Result<Outcome, Halt> {
    let table = ctx.endpoint.table;

    step("query.base");
    let id = parse_id(&ctx.req, &ctx.endpoint)?;
    let query = item_query(table, id)?;

    let ctx = ItemQuery { req: ctx.req, db: ctx.db, state: ctx.state, endpoint: ctx.endpoint, query };
    let ctx = cfg.before_query.run(ctx).await?;

    step("query.find");
    let item = find(&ctx.db, &ctx.query).await?;
    let ctx = cfg.after_query.run(ctx.into_found(item)).await?;

    let ctx = cfg.before_delete.run(ctx.into_before_delete()).await?;

    step("action.delete");
    let pk = pk_value(table, &ctx.item)?;
    ctx.db.execute(&write::delete(table, &pk)).await?;

    let ctx = cfg.after_delete.run(ctx.into_after()).await?;

    Ok(Outcome { response: Response::no_content(), after_commit: cfg.common.commit_events.defer(&ctx) })
}

/// The steps of `delete` for this config, in order.
pub fn describe_delete<S: Send + Sync + 'static>(cfg: &Delete<S>) -> Vec<Step> {
    let mut steps = vec![Step::new("query.base", "WHERE pk = {id}")];
    steps.extend(slot_steps(&cfg.before_query));
    steps.push(Step::new("query.find", "LIMIT 1 → 404"));
    steps.extend(slot_steps(&cfg.after_query));
    steps.extend(slot_steps(&cfg.before_delete));
    steps.push(Step::new("action.delete", "DELETE .. WHERE pk"));
    steps.extend(slot_steps(&cfg.after_delete));
    steps
}
