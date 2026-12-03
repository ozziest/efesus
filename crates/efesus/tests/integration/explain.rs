//! `--explain` must never drift from what really runs: for every endpoint type, the steps a
//! real request records (`x-efesus-steps`) must equal `describe` (what `efesus routes --explain` prints).

use crate::common::each_backend;
use crate::common::schema::{ddl, users};
use efesus::prelude::*;
use efesus::rules::required;
use efesus::{
    AfterDelete, AfterInsert, AfterUpdate, AllResult, BeforeDelete, BeforeInsert, BeforeUpdate, FoundItem, ItemQuery,
    ListQuery, PageResult, ShowQuery, ShowResult,
};
use serde_json::json;

async fn bi(ctx: BeforeInsert<()>) -> HookResult<BeforeInsert<()>> {
    Ok(ctx)
}
async fn ai(ctx: AfterInsert<()>) -> HookResult<AfterInsert<()>> {
    Ok(ctx)
}
async fn ai_event(_: AfterInsert<()>) -> TaskResult {
    Ok(())
}
async fn lq(ctx: ListQuery<()>) -> HookResult<ListQuery<()>> {
    Ok(ctx)
}
async fn pr(ctx: PageResult<()>) -> HookResult<PageResult<()>> {
    Ok(ctx)
}
async fn pr_event(_: PageResult<()>) -> TaskResult {
    Ok(())
}
async fn all_result(ctx: AllResult<()>) -> HookResult<AllResult<()>> {
    Ok(ctx)
}
async fn all_event(_: AllResult<()>) -> TaskResult {
    Ok(())
}
async fn sq(ctx: ShowQuery<()>) -> HookResult<ShowQuery<()>> {
    Ok(ctx)
}
async fn sr(ctx: ShowResult<()>) -> HookResult<ShowResult<()>> {
    Ok(ctx)
}
async fn iq(ctx: ItemQuery<()>) -> HookResult<ItemQuery<()>> {
    Ok(ctx)
}
async fn fi(ctx: FoundItem<()>) -> HookResult<FoundItem<()>> {
    Ok(ctx)
}
async fn bu(ctx: BeforeUpdate<()>) -> HookResult<BeforeUpdate<()>> {
    Ok(ctx)
}
async fn au(ctx: AfterUpdate<()>) -> HookResult<AfterUpdate<()>> {
    Ok(ctx)
}
async fn au_event(_: AfterUpdate<()>) -> TaskResult {
    Ok(())
}
async fn bd(ctx: BeforeDelete<()>) -> HookResult<BeforeDelete<()>> {
    Ok(ctx)
}
async fn bd_event(_: BeforeDelete<()>) -> TaskResult {
    Ok(())
}
async fn ad(ctx: AfterDelete<()>) -> HookResult<AfterDelete<()>> {
    Ok(ctx)
}
async fn ad_event(_: AfterDelete<()>) -> TaskResult {
    Ok(())
}

fn app(db: Database) -> efesus::BuiltApp<()> {
    let resource = Resource::new("users", &users::TABLE)
        .add(
            insert()
                .transaction()
                .fillable([users::EMAIL, users::NAME])
                .validate(Rules::new().field(users::NAME, [required()]))
                .timestamps(users::CREATED_AT, users::UPDATED_AT)
                .before_insert_hook(bi)
                .after_insert_event(ai_event)
                .after_insert_hook(ai)
                .after_commit_event(ai_event),
        )
        .add(
            paginate()
                .before_query_hook(lq)
                .after_query_hook(pr)
                .after_query_event(pr_event)
                .after_commit_event(pr_event),
        )
        .add(list_all().before_query_hook(lq).after_query_hook(all_result).after_commit_event(all_event))
        .add(show().transaction().before_query_hook(sq).after_query_hook(sr))
        .add(
            update()
                .fillable([users::NAME])
                .touch(users::UPDATED_AT)
                .before_query_hook(iq)
                .after_query_hook(fi)
                .before_update_hook(bu)
                .after_update_hook(au)
                .after_commit_event(au_event),
        )
        .add(
            patch()
                .fillable([users::NAME])
                .validate(Rules::new().field(users::NAME, [required()]))
                .touch(users::UPDATED_AT)
                .before_query_hook(iq)
                .after_query_hook(fi)
                .before_patch_hook(bu)
                .after_patch_event(au_event)
                .after_patch_hook(au)
                .after_commit_event(au_event),
        )
        .add(
            delete()
                .transaction()
                .before_query_hook(iq)
                .after_query_hook(fi)
                .before_delete_event(bd_event)
                .before_delete_hook(bd)
                .after_delete_hook(ad)
                .after_commit_event(ad_event),
        );
    let config = AppConfig { steps_header: true, ..AppConfig::default() };
    App::new(config, db, ()).version(Version::new("v1").resource(resource)).build().expect("build")
}

fn described(app: &efesus::BuiltApp<()>, method: &str, path: &str) -> Vec<String> {
    app.routes().into_iter().find(|r| r.method == method && r.path == path).map(|r| r.step_labels()).unwrap_or_default()
}

#[tokio::test]
async fn recorded_steps_equal_describe() {
    each_backend(ddl, |t| async move {
        let app = app(t.db.clone());
        let client = app.test_client();

        let r = client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada" })).await;
        assert_eq!(r.status, 201, "{}", r.text);
        assert_eq!(r.steps(), described(&app, "POST", "/api/v1/users"), "[{}] insert", t.name);

        let r = client.get("/api/v1/users").await;
        assert_eq!(r.steps(), described(&app, "GET", "/api/v1/users"), "[{}] paginate", t.name);

        let r = client.get("/api/v1/users/all").await;
        assert_eq!(r.status, 200, "{}", r.text);
        assert_eq!(r.steps(), described(&app, "GET", "/api/v1/users/all"), "[{}] list_all", t.name);

        let r = client.get("/api/v1/users/1").await;
        assert_eq!(r.steps(), described(&app, "GET", "/api/v1/users/{id}"), "[{}] show", t.name);

        let r = client.put("/api/v1/users/1", json!({ "name": "Ada L." })).await;
        assert_eq!(r.status, 200, "{}", r.text);
        assert_eq!(r.steps(), described(&app, "PUT", "/api/v1/users/{id}"), "[{}] update", t.name);

        let r = client.patch("/api/v1/users/1", json!({ "name": "Ada" })).await;
        assert_eq!(r.status, 200, "{}", r.text);
        assert_eq!(r.steps(), described(&app, "PATCH", "/api/v1/users/{id}"), "[{}] patch", t.name);

        let r = client.delete("/api/v1/users/1").await;
        assert_eq!(r.status, 204);
        assert_eq!(r.steps(), described(&app, "DELETE", "/api/v1/users/{id}"), "[{}] delete", t.name);

        let failed = client.get("/api/v1/users/99").await;
        assert_eq!(failed.steps().last().map(String::as_str), Some("transaction.rollback"));
        t
    })
    .await;
}

#[tokio::test]
async fn explain_text_names_every_step() {
    let app = app(Database::lazy_for_tests());
    let text = app.explain("POST", "/api/v1/users").unwrap_or_default();
    let expected = [
        "POST /api/v1/users  v1 · users · insert → efesus::handlers::insert",
        "  table        users (pk: id, bigint)",
        "  transaction  yes",
        "  steps",
        "     1  transaction.open",
        "     2  form.fillable           email, name",
        "     3  form.validate           name: required · column types",
        "     4  form.timestamps         created_at, updated_at",
        "     5  ▸ before_insert integration::explain::bi",
        "     6  action.insert           INSERT .. RETURNING *",
        "     7  ▸ after_insert event integration::explain::ai_event",
        "     8  ▸ after_insert integration::explain::ai",
        "     9  transaction.commit",
        "    10  ▸ after_commit event integration::explain::ai_event",
    ];
    assert_eq!(text.lines().collect::<Vec<_>>(), expected, "\n{text}");
}
