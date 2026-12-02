use axum::http::StatusCode;

use super::shared::{Outcome, Step, columns_list, slot_steps, step};
use crate::context::{BeforeInsert, EndpointInfo, RequestCtx};
use crate::endpoints::Insert;
use crate::error::Halt;
use crate::form;
use crate::http::Response;
use crate::query::write;

/// `POST /{path}`
///
/// 1. `form.fillable`   body → form, only fillable keys
/// 2. `form.validate`   rules + column types → 400 `{ errors }`
/// 3. `form.references` [.check_references] → 400 `{ errors }`
/// 4. `form.timestamps` [.timestamps]
/// 5. ▸ before_insert   ctx: BeforeInsert
/// 6. `action.insert`   INSERT .. RETURNING all columns → item
/// 7. ▸ after_insert    ctx: AfterInsert
/// 8. respond 201 with the item; after_commit events are handed to the wrapper
pub async fn insert<S: Send + Sync + 'static>(ctx: RequestCtx<S>, cfg: &Insert<S>) -> Result<Outcome, Halt> {
    let table = ctx.endpoint.table;

    step("form.fillable");
    let mut form = form::pick(ctx.req.body(), cfg.form.fillable_columns())?;

    step("form.validate");
    form::validate(table, cfg.form.rules(), &form)?;

    if !cfg.references.is_empty() {
        step("form.references");
        form::check_references(&ctx.db, &cfg.references, &form).await?;
    }

    if let Some((created, updated)) = cfg.timestamps {
        step("form.timestamps");
        form::stamp(&mut form, &[created, updated]);
    }

    let ctx = BeforeInsert { req: ctx.req, db: ctx.db, state: ctx.state, endpoint: ctx.endpoint, form };
    let ctx = cfg.before_insert.run(ctx).await?;

    step("action.insert");
    let stmt = write::insert(table, &ctx.form)?;
    let item = ctx.db.fetch_rows(&stmt, table).await?.into_iter().next();
    let item = item.ok_or_else(|| Halt::internal("INSERT .. RETURNING returned no row"))?;

    let ctx = cfg.after_insert.run(ctx.into_after(item)).await?;

    Ok(Outcome {
        response: Response::json(StatusCode::CREATED, ctx.item.to_json()),
        after_commit: cfg.common.commit_events.defer(&ctx),
    })
}

/// The steps of `insert` for this config, in order.
pub fn describe_insert<S: Send + Sync + 'static>(cfg: &Insert<S>, _info: &EndpointInfo) -> Vec<Step> {
    let mut steps = vec![
        Step::new("form.fillable", columns_list(cfg.form.fillable_columns())),
        Step::new("form.validate", validate_detail(cfg.form.rules())),
    ];
    if !cfg.references.is_empty() {
        steps.push(Step::new("form.references", references_detail(&cfg.references)));
    }
    if let Some((created, updated)) = cfg.timestamps {
        steps.push(Step::new("form.timestamps", format!("{}, {}", created.name, updated.name)));
    }
    steps.extend(slot_steps(&cfg.before_insert));
    steps.push(Step::new("action.insert", "INSERT .. RETURNING *"));
    steps.extend(slot_steps(&cfg.after_insert));
    steps
}

pub(crate) fn references_detail(relations: &[crate::schema::Relation]) -> String {
    relations.iter().map(|r| r.describe()).collect::<Vec<_>>().join(" · ")
}

pub(crate) fn validate_detail(rules: Option<&crate::rules::Rules>) -> String {
    match rules {
        Some(rules) if !rules.describe().is_empty() => format!("{} · column types", rules.describe().join(" · ")),
        _ => "column types".to_string(),
    }
}
