use axum::http::StatusCode;

use super::insert::validate_detail;
use super::shared::{Outcome, Step, columns_list, find, item_query, parse_id, pk_value, slot_steps, step};
use crate::context::{ItemQuery, RequestCtx};
use crate::endpoints::Update;
use crate::error::Halt;
use crate::form;
use crate::http::Response;
use crate::query::write;

/// `PUT /{path}/{id}`
///
/// 1. `query.base`      WHERE pk = {id}
/// 2. ▸ before_query    ctx: ItemQuery
/// 3. `query.find`      → 404
/// 4. ▸ after_query     ctx: FoundItem
/// 5. `form.fillable`   body → form, only fillable keys
/// 6. `form.validate`   rules + column types on the form → 400 `{ errors }`
/// 7. `form.touch`      [.touch]
/// 8. ▸ before_update   ctx: BeforeUpdate
/// 9. `action.update`   UPDATE .. WHERE pk RETURNING all columns → item (no SQL if the form is empty)
/// 10. ▸ after_update   ctx: AfterUpdate
/// 11. respond 200 with the item
pub async fn update<S: Send + Sync + 'static>(ctx: RequestCtx<S>, cfg: &Update<S>) -> Result<Outcome, Halt> {
    let table = ctx.endpoint.table;

    step("query.base");
    let id = parse_id(&ctx.req, &ctx.endpoint)?;
    let query = item_query(table, id)?;

    let ctx = ItemQuery { req: ctx.req, db: ctx.db, state: ctx.state, endpoint: ctx.endpoint, query };
    let ctx = cfg.before_query.run(ctx).await?;

    step("query.find");
    let item = find(&ctx.db, &ctx.query).await?;
    let ctx = cfg.after_query.run(ctx.into_found(item)).await?;

    step("form.fillable");
    let mut form = form::pick(ctx.req.body(), cfg.form.fillable_columns())?;

    step("form.validate");
    form::validate(table, cfg.form.rules(), &form)?;

    if let Some(column) = cfg.touch {
        step("form.touch");
        form::stamp(&mut form, &[column]);
    }

    let ctx = cfg.before_update.run(ctx.into_before_update(form)).await?;

    step("action.update");
    let pk = pk_value(table, &ctx.item)?;
    let updated = match write::update(table, &pk, &ctx.form)? {
        Some(stmt) => ctx.db.fetch_rows(&stmt, table).await?.into_iter().next(),
        None => Some(ctx.item.clone()),
    };
    // No row back means it disappeared between the lookup and the UPDATE.
    let updated = updated
        .ok_or_else(|| crate::error::ApiError::not_found(format!("The item is not found on {}.", table.name)))?;

    let ctx = cfg.after_update.run(ctx.into_after(updated)).await?;

    Ok(Outcome {
        response: Response::json(StatusCode::OK, ctx.item.to_json()),
        after_commit: cfg.common.commit_events.defer(&ctx),
    })
}

/// The steps of `update` for this config, in order.
pub fn describe_update<S: Send + Sync + 'static>(cfg: &Update<S>) -> Vec<Step> {
    let mut steps = vec![Step::new("query.base", "WHERE pk = {id}")];
    steps.extend(slot_steps(&cfg.before_query));
    steps.push(Step::new("query.find", "LIMIT 1 → 404"));
    steps.extend(slot_steps(&cfg.after_query));
    steps.push(Step::new("form.fillable", columns_list(cfg.form.fillable_columns())));
    steps.push(Step::new("form.validate", validate_detail(cfg.form.rules())));
    if let Some(column) = cfg.touch {
        steps.push(Step::new("form.touch", column.name));
    }
    steps.extend(slot_steps(&cfg.before_update));
    steps.push(Step::new("action.update", "UPDATE .. WHERE pk RETURNING *"));
    steps.extend(slot_steps(&cfg.after_update));
    steps
}
