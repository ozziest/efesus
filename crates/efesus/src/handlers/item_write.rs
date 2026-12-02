//! The flow `update` (PUT) and `patch` (PATCH) share. They differ in one step only: what the
//! rules validate (the sent form, or the current row merged with it).

use axum::http::StatusCode;

use super::insert::{references_detail, validate_detail};
use super::shared::{
    Deleted, Outcome, Step, base_detail, check_parents, fillable_detail, find, item_query, parents_steps, parse_id,
    pk_value, present, slot_steps, step, view_steps,
};
use crate::context::{AfterUpdate, BeforeUpdate, EndpointInfo, FoundItem, ItemQuery, ResourceCtx};
use crate::endpoints::EndpointCommon;
use crate::error::{ApiError, Halt};
use crate::form::{self, Form};
use crate::hooks::Slot;
use crate::http::Response;
use crate::query::write;
use crate::schema::{Column, Relation};

/// What the rules see.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RulesOn {
    /// `update`: the sent (fillable) fields.
    Form,
    /// `patch`: the current row with the sent fields on top.
    ItemAndForm,
}

/// Borrowed config of an update or patch endpoint.
pub(crate) struct ItemWrite<'a, S> {
    pub common: &'a EndpointCommon<S, AfterUpdate<S>>,
    pub form: &'a Form,
    pub references: &'a [Relation],
    pub touch: Option<Column>,
    pub before_query: &'a Slot<ItemQuery<S>>,
    pub after_query: &'a Slot<FoundItem<S>>,
    pub before_write: &'a Slot<BeforeUpdate<S>>,
    pub after_write: &'a Slot<AfterUpdate<S>>,
    pub rules_on: RulesOn,
}

pub(crate) async fn run<S: Send + Sync + 'static>(ctx: ResourceCtx<S>, cfg: ItemWrite<'_, S>) -> Result<Outcome, Halt> {
    let table = ctx.endpoint.table;

    let parent = check_parents(&ctx.db, &ctx.req, &cfg.common.parents).await?;

    step("query.base");
    let id = parse_id(&ctx.req, &ctx.endpoint)?;
    let query = item_query(&ctx.endpoint, id, Deleted::Hidden, parent.as_ref())?;

    let ctx = ItemQuery { req: ctx.req, db: ctx.db, state: ctx.state, endpoint: ctx.endpoint, query };
    let ctx = cfg.before_query.run(ctx).await?;

    step("query.find");
    let item = find(&ctx.db, &ctx.query).await?;
    let ctx = cfg.after_query.run(ctx.into_found(item)).await?;

    step("form.fillable");
    let mut form = form::pick(&ctx.req, cfg.form)?;

    step("form.validate");
    match cfg.rules_on {
        RulesOn::Form => form::validate(table, cfg.form.rules(), &form, ctx.req.language())?,
        RulesOn::ItemAndForm => {
            form::validate_on(table, cfg.form.rules(), &ctx.item.merged(&form), &form, ctx.req.language())?
        }
    }

    if !cfg.references.is_empty() {
        step("form.references");
        form::check_references(&ctx.db, cfg.references, &form, ctx.req.language()).await?;
    }

    if let Some(column) = cfg.touch {
        step("form.touch");
        form::stamp(&mut form, &[column]);
    }

    let ctx = cfg.before_write.run(ctx.into_before_update(form)).await?;

    step("action.update");
    let pk = pk_value(table, &ctx.item)?;
    let updated = match write::update(table, &pk, &ctx.form)? {
        Some(stmt) => ctx.db.fetch_rows(&stmt, table).await?.into_iter().next(),
        None => Some(ctx.item.clone()),
    };
    // No row back means it disappeared between the lookup and the UPDATE.
    let updated = updated.ok_or_else(|| ApiError::not_found(format!("The item is not found on {}.", table.name)))?;

    let ctx = cfg.after_write.run(ctx.into_after(updated)).await?;

    let body = present(&cfg.common.presenter, &ctx.item, &ctx.req, None)?;
    Ok(Outcome { response: Response::json(StatusCode::OK, body), after_commit: cfg.common.commit_events.defer(&ctx) })
}

pub(crate) fn describe<S: Send + Sync + 'static>(cfg: ItemWrite<'_, S>, info: &EndpointInfo) -> Vec<Step> {
    let parents = &cfg.common.parents;
    let mut steps = parents_steps(parents);
    steps.push(Step::new("query.base", base_detail(info, Deleted::Hidden, parents, &["pk = {id}"])));
    steps.extend(slot_steps(cfg.before_query));
    steps.push(Step::new("query.find", "LIMIT 1 → 404"));
    steps.extend(slot_steps(cfg.after_query));
    steps.push(Step::new("form.fillable", fillable_detail(cfg.form)));
    let validate = validate_detail(cfg.form.rules());
    steps.push(Step::new(
        "form.validate",
        match cfg.rules_on {
            RulesOn::Form => validate,
            RulesOn::ItemAndForm => format!("{validate} · rules see item + form"),
        },
    ));
    if !cfg.references.is_empty() {
        steps.push(Step::new("form.references", references_detail(cfg.references)));
    }
    if let Some(column) = cfg.touch {
        steps.push(Step::new("form.touch", column.name));
    }
    steps.extend(slot_steps(cfg.before_write));
    steps.push(Step::new("action.update", "UPDATE .. WHERE pk RETURNING *"));
    steps.extend(slot_steps(cfg.after_write));
    steps.extend(view_steps(&cfg.common.presenter));
    steps
}
