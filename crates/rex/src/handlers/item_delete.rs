//! The flow `delete` and `force_delete` share. They differ in two steps: whether soft-deleted
//! rows are found, and whether the action is a soft delete.

use super::shared::{
    Deleted, Outcome, Step, base_detail, check_parents, find, item_query, parents_steps, parse_id, pk_value,
    slot_steps, step,
};
use crate::context::{AfterDelete, BeforeDelete, EndpointInfo, FoundItem, ItemQuery, ResourceCtx};
use crate::endpoints::EndpointCommon;
use crate::error::{ApiError, Halt};
use crate::hooks::Slot;
use crate::http::Response;
use crate::query::write;
use crate::value::{format_timestamp, now};

/// Borrowed config of a delete or force_delete endpoint.
pub(crate) struct ItemDelete<'a, S> {
    pub common: &'a EndpointCommon<S, AfterDelete<S>>,
    pub before_query: &'a Slot<ItemQuery<S>>,
    pub after_query: &'a Slot<FoundItem<S>>,
    pub before_delete: &'a Slot<BeforeDelete<S>>,
    pub after_delete: &'a Slot<AfterDelete<S>>,
    /// `true` for force_delete: finds soft-deleted rows and always runs a real DELETE.
    pub force: bool,
}

impl<S> ItemDelete<'_, S> {
    fn deleted(&self) -> Deleted {
        if self.force { Deleted::Included } else { Deleted::Hidden }
    }
}

pub(crate) async fn run<S: Send + Sync + 'static>(
    ctx: ResourceCtx<S>,
    cfg: ItemDelete<'_, S>,
) -> Result<Outcome, Halt> {
    let table = ctx.endpoint.table;

    let parent = check_parents(&ctx.db, &ctx.req, &cfg.common.parents).await?;

    step("query.base");
    let id = parse_id(&ctx.req, &ctx.endpoint)?;
    let query = item_query(&ctx.endpoint, id, cfg.deleted(), parent.as_ref())?;

    let ctx = ItemQuery { req: ctx.req, db: ctx.db, state: ctx.state, endpoint: ctx.endpoint, query };
    let ctx = cfg.before_query.run(ctx).await?;

    step("query.find");
    let item = find(&ctx.db, &ctx.query).await?;
    let ctx = cfg.after_query.run(ctx.into_found(item)).await?;

    let ctx = cfg.before_delete.run(ctx.into_before_delete()).await?;

    step("action.delete");
    let pk = pk_value(table, &ctx.item)?;
    let ctx = match (ctx.endpoint.soft_delete, cfg.force) {
        (Some(column), false) => {
            let stmt = write::soft_delete(table, &pk, column, &format_timestamp(&now()))?;
            let row = ctx.db.fetch_rows(&stmt, table).await?.into_iter().next();
            // No row back: another request soft-deleted it between the lookup and the UPDATE.
            let row = row.ok_or_else(|| ApiError::not_found(format!("The item is not found on {}.", table.name)))?;
            ctx.into_after_with(row)
        }
        _ => {
            ctx.db.execute(&write::delete(table, &pk)).await?;
            ctx.into_after()
        }
    };

    let ctx = cfg.after_delete.run(ctx).await?;

    Ok(Outcome { response: Response::no_content(), after_commit: cfg.common.commit_events.defer(&ctx) })
}

pub(crate) fn describe<S: Send + Sync + 'static>(cfg: ItemDelete<'_, S>, info: &EndpointInfo) -> Vec<Step> {
    let parents = &cfg.common.parents;
    let mut steps = parents_steps(parents);
    steps.push(Step::new("query.base", base_detail(info, cfg.deleted(), parents, &["pk = {id}"])));
    steps.extend(slot_steps(cfg.before_query));
    steps.push(Step::new("query.find", "LIMIT 1 → 404"));
    steps.extend(slot_steps(cfg.after_query));
    steps.extend(slot_steps(cfg.before_delete));
    let action = match (info.soft_delete, cfg.force) {
        (Some(column), false) => format!("UPDATE SET {} = now() WHERE pk (soft delete)", column.name),
        _ => "DELETE .. WHERE pk".to_string(),
    };
    steps.push(Step::new("action.delete", action));
    steps.extend(slot_steps(cfg.after_delete));
    steps
}
