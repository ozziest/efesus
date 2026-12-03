//! `list_all` (`GET /{path}/all`), on both backends.

use crate::common::schema::{ddl, users};
use crate::common::{TestDb, each_backend};
use efesus::prelude::*;
use efesus::testing::TestClient;
use efesus::{AllResult, ListQuery};
use serde_json::json;

/// One hook for both list endpoints: the shared `ListQuery` context makes this possible.
async fn only_adults(mut ctx: ListQuery<()>) -> HookResult<ListQuery<()>> {
    ctx.query.where_not_null(users::AGE)?;
    Ok(ctx)
}

async fn add_count(mut ctx: AllResult<()>) -> HookResult<AllResult<()>> {
    let count = ctx.result.len();
    for row in &mut ctx.result {
        row.set_extra("listed_with", count);
    }
    Ok(ctx)
}

fn app(t: &TestDb) -> TestClient {
    let resource = Resource::new("users", &users::TABLE)
        .add(insert().fillable([users::EMAIL, users::NAME, users::AGE]))
        .add(paginate().before_query_hook(only_adults))
        .add(list_all().before_query_hook(only_adults).after_query_hook(add_count))
        .add(show());
    App::new(AppConfig::default(), t.db.clone(), ())
        .version(Version::new("v1").resource(resource))
        .build()
        .expect("build")
        .test_client()
}

async fn seed(client: &TestClient) {
    for (email, name, age) in [("c@x.io", "Cem", Some(30)), ("a@x.io", "Ada", Some(36)), ("b@x.io", "Bob", None)] {
        let r = client.post("/api/v1/users", json!({ "email": email, "name": name, "age": age })).await;
        assert_eq!(r.status, 201, "{}", r.text);
    }
}

#[tokio::test]
async fn returns_every_matching_row_as_an_array() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        seed(&client).await;

        let r = client.get("/api/v1/users/all").await;
        assert_eq!(r.status, 200, "[{}] {}", t.name, r.text);
        let names: Vec<&str> = r.body.as_array().into_iter().flatten().filter_map(|u| u["name"].as_str()).collect();
        assert_eq!(names, ["Cem", "Ada"], "[{}] primary key order, the hook dropped Bob", t.name);
        assert_eq!(r.body[0]["listed_with"], 2, "after_query hook changed the rows");

        let page = client.get("/api/v1/users").await;
        assert_eq!(page.body["pagination"]["total"], 2, "[{}] the same hook narrowed paginate", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn all_is_not_an_id_and_has_no_pages() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        seed(&client).await;

        assert_eq!(client.get("/api/v1/users/1").await.body["name"], "Cem", "[{}] show still works", t.name);
        for query in ["page=2", "per_page=1", "sort=name"] {
            let r = client.get(&format!("/api/v1/users/all?{query}")).await;
            assert_eq!(r.status, 400, "[{}] {query}: {}", t.name, r.text);
        }
        let r = client.get("/api/v1/users/all?per_page=1").await;
        assert_eq!(r.body["error"], "The `per_page` parameter is not enabled on this endpoint.");
        t
    })
    .await;
}
