//! Views: hidden columns, map functions, resource/endpoint/version levels. On both backends.

use std::sync::{Arc, Mutex};

use crate::common::schema::{ddl, posts, users};
use crate::common::{TestDb, each_backend};
use efesus::prelude::*;
use efesus::testing::TestClient;
use efesus::{AfterInsert, EndpointKind};
use serde_json::json;

#[derive(Clone, Default)]
struct State {
    raw_email_seen: Arc<Mutex<Option<String>>>,
}

fn add_label(mut record: Record, _req: &Request) -> Result<Record, Halt> {
    let label = format!("#{} {}", record.require_i64(users::ID)?, record.require_str(users::NAME)?);
    record.set_extra("label", label);
    Ok(record)
}

/// A buggy map that writes the hidden column back: hiding runs last, so it still disappears.
fn leak_email(mut record: Record, _req: &Request) -> Result<Record, Halt> {
    record.set(users::EMAIL, "leaked@x.io");
    Ok(record)
}

fn mark_version(mut record: Record, _req: &Request) -> Result<Record, Halt> {
    record.set_extra("v", 1);
    Ok(record)
}

fn mark_list(mut record: Record, _req: &Request) -> Result<Record, Halt> {
    record.set_extra("listed", true);
    Ok(record)
}

fn refuse(_record: Record, _req: &Request) -> Result<Record, Halt> {
    Err(Halt::internal("view refused"))
}

async fn remember_raw_email(ctx: AfterInsert<State>) -> HookResult<AfterInsert<State>> {
    if let Ok(mut seen) = ctx.state.raw_email_seen.lock() {
        *seen = ctx.item.opt_str(users::EMAIL)?.map(str::to_string);
    }
    Ok(ctx)
}

fn public_user() -> View {
    View::new(&users::TABLE).map(leak_email).hide([users::EMAIL])
}

fn app(t: &TestDb) -> (efesus::BuiltApp<State>, TestClient, State) {
    let state = State::default();
    let users_resource = Resource::new("users", &users::TABLE)
        .view(public_user())
        .add(insert().fillable([users::EMAIL, users::NAME]).after_insert_hook(remember_raw_email))
        .add(paginate())
        .add(list_all())
        .add(show().view(public_user().map(add_label))) // endpoint view replaces the resource view
        .add(patch().fillable([users::NAME]).view(View::raw(&users::TABLE)));
    let broken = Resource::new("broken", &users::TABLE)
        .add(insert().transaction().fillable([users::EMAIL, users::NAME]).view(View::new(&users::TABLE).map(refuse)));
    let version = Version::new("v1")
        .map_records(mark_version)
        .map_records_for([EndpointKind::Paginate], mark_list)
        .resource(users_resource)
        .resource(broken);
    let config = AppConfig { steps_header: true, ..AppConfig::default() };
    let app = App::new(config, t.db.clone(), state.clone()).version(version).build().expect("build");
    let client = app.test_client();
    (app, client, state)
}

#[tokio::test]
async fn hidden_columns_never_reach_the_client() {
    each_backend(ddl, |t| async move {
        let (_, client, state) = app(&t);
        let r = client.post("/api/v1/users", json!({ "email": "ada@x.io", "name": "Ada" })).await;
        assert_eq!(r.status, 201, "[{}] {}", t.name, r.text);
        assert_eq!(r.body.get("email"), None, "[{}] hidden even though a map wrote it back", t.name);
        let raw = state.raw_email_seen.lock().map(|s| s.clone()).unwrap_or_default();
        assert_eq!(raw.as_deref(), Some("ada@x.io"), "[{}] hooks see the raw row", t.name);
        let id = r.body["id"].as_i64().unwrap_or_default();

        let keys: Vec<&str> = r.body.as_object().into_iter().flat_map(|o| o.keys().map(String::as_str)).collect();
        assert_eq!(keys, ["id", "name", "age", "created_at", "updated_at", "v"], "[{}] order kept", t.name);

        let page = client.get("/api/v1/users").await;
        assert_eq!(page.body["data"][0].get("email"), None, "[{}] paginate", t.name);
        let all = client.get("/api/v1/users/all").await;
        assert_eq!(all.body[0].get("email"), None, "[{}] list_all", t.name);
        let shown = client.get(&format!("/api/v1/users/{id}")).await;
        assert_eq!((shown.body.get("email"), &shown.body["label"]), (None, &json!(format!("#{id} Ada"))));
        t
    })
    .await;
}

#[tokio::test]
async fn levels_and_version_maps() {
    each_backend(ddl, |t| async move {
        let (_, client, _) = app(&t);
        let id = client.post("/api/v1/users", json!({ "email": "ada@x.io", "name": "Ada" })).await.body["id"].clone();

        let patched = client.patch(&format!("/api/v1/users/{id}"), json!({ "name": "Ada L." })).await;
        assert_eq!(patched.body["email"], "ada@x.io", "[{}] View::raw on the endpoint wins", t.name);
        assert_eq!(patched.body["v"], 1, "version maps run on every endpoint");

        let page = client.get("/api/v1/users").await;
        assert_eq!((&page.body["data"][0]["v"], &page.body["data"][0]["listed"]), (&json!(1), &json!(true)));
        let all = client.get("/api/v1/users/all").await;
        assert_eq!(all.body[0].get("listed"), None, "[{}] map_records_for paginate only", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn a_failing_view_rolls_the_write_back() {
    each_backend(ddl, |t| async move {
        let (_, client, _) = app(&t);
        let r = client.post("/api/v1/broken", json!({ "email": "ada@x.io", "name": "Ada" })).await;
        assert_eq!(r.status, 500, "[{}] {}", t.name, r.text);
        assert_eq!(t.count("users").await, 0, "[{}] the transaction was rolled back", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn explain_shows_the_view_step() {
    each_backend(ddl, |t| async move {
        let (app, client, _) = app(&t);
        let route = |method: &str, path: &str| {
            app.routes().into_iter().find(|r| r.method == method && r.path == path).expect("route")
        };
        let show = route("GET", "/api/v1/users/{id}");
        let view = show.steps.iter().find(|s| s.label == "view").map(|s| s.detail.clone()).unwrap_or_default();
        assert_eq!(view, "hide: email · map: integration::view::leak_email, integration::view::add_label · version map: integration::view::mark_version");

        let r = client.post("/api/v1/users", json!({ "email": "ada@x.io", "name": "Ada" })).await;
        assert_eq!(r.steps(), route("POST", "/api/v1/users").step_labels(), "[{}] insert", t.name);
        let r = client.get("/api/v1/users").await;
        assert_eq!(r.steps(), route("GET", "/api/v1/users").step_labels(), "[{}] paginate", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn build_rejects_views_of_other_tables() {
    let errors = App::new(AppConfig::default(), Database::lazy_for_tests(), ())
        .version(
            Version::new("v1")
                .resource(Resource::new("a", &users::TABLE).view(View::new(&posts::TABLE)).add(show())) // EFESUS-E021
                .resource(
                    Resource::new("b", &users::TABLE).add(show().view(View::new(&users::TABLE).hide([posts::TITLE]))), // EFESUS-E010
                ),
        )
        .build()
        .err()
        .expect("build must fail");
    let mut codes = errors.codes();
    codes.sort_unstable();
    assert_eq!(codes, ["EFESUS-E010", "EFESUS-E021"], "{errors}");
    assert!(errors.to_string().contains("view: the view is for table posts, but this resource publishes users."));
}
