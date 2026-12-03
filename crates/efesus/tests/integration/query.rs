//! The query language: `fields`, `sort`, `q` (and related filters), `trashed`. On both backends.

use crate::common::schema::relations::{POST_AUTHOR, USER_POSTS};
use crate::common::schema::{ddl, notes, posts, users};
use crate::common::{TestDb, each_backend};
use efesus::prelude::*;
use efesus::testing::TestClient;
use serde_json::json;

fn user_filters() -> Filters {
    Filters::new()
        .column(users::AGE, Ops::COMPARE)
        .column(users::AGE, Ops::NULLS)
        .column(users::AGE, Ops::RANGE)
        .column(users::NAME, Ops::TEXT)
        .column(users::ID, Ops::SET)
}

fn app(t: &TestDb) -> (efesus::BuiltApp<()>, TestClient) {
    let users_resource = Resource::new("users", &users::TABLE)
        .add(insert().fillable([users::EMAIL, users::NAME, users::AGE]))
        .add(
            paginate()
                .fields([users::ID, users::NAME, users::AGE])
                .sort_by([users::NAME, users::AGE])
                .default_sort([desc(users::AGE)])
                .filter(user_filters()),
        )
        .add(list_all())
        .add(show().fields_any().filter(Filters::new().column(users::AGE, Ops::COMPARE)));
    let posts_resource = Resource::new("posts", &posts::TABLE)
        .add(insert().fillable([posts::TITLE, posts::USER_ID]))
        .add(paginate().filter(Filters::new().related(POST_AUTHOR, users::NAME, Ops::TEXT)));
    let notes_resource = Resource::new("notes", &notes::TABLE)
        .soft_delete(notes::DELETED_AT)
        .add(insert().fillable([notes::TITLE]))
        .add(delete())
        .add(paginate().with_trashed().filter(Filters::new().column(notes::ID, Ops::EQUALITY)))
        .add(list_all())
        .add(show().with_trashed());
    let config = AppConfig { steps_header: true, ..AppConfig::default() };
    let app = App::new(config, t.db.clone(), ())
        .version(Version::new("v1").resource(users_resource).resource(posts_resource).resource(notes_resource))
        .build()
        .expect("build");
    let client = app.test_client();
    (app, client)
}

/// Ada 36, Bob (no age), Cem 30, Dan 30 → ids 1..=4.
async fn seed(client: &TestClient) {
    for (name, age) in [("Ada", Some(36)), ("Bob", None), ("Cem", Some(30)), ("Dan", Some(30))] {
        let email = format!("{}@x.io", name.to_lowercase());
        let r = client.post("/api/v1/users", json!({ "email": email, "name": name, "age": age })).await;
        assert_eq!(r.status, 201, "{}", r.text);
    }
}

async fn names(client: &TestClient, query: &str) -> Vec<String> {
    let r = client.get(&format!("/api/v1/users?{query}")).await;
    assert_eq!(r.status, 200, "{query}: {}", r.text);
    r.body["data"].as_array().into_iter().flatten().filter_map(|u| u["name"].as_str().map(String::from)).collect()
}

async fn error(client: &TestClient, path: &str) -> String {
    let r = client.get(path).await;
    assert_eq!(r.status, 400, "{path}: {}", r.text);
    r.body["error"].as_str().unwrap_or_default().to_string()
}

#[tokio::test]
async fn fields_shape_the_response() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        seed(&client).await;

        let r = client.get("/api/v1/users?fields=id,name").await;
        let keys: Vec<&str> =
            r.body["data"][0].as_object().into_iter().flat_map(|o| o.keys().map(String::as_str)).collect();
        assert_eq!(keys, ["id", "name"], "[{}] {}", t.name, r.text);

        assert_eq!(
            error(&client, "/api/v1/users?fields=email").await,
            "The field `email` cannot be selected on this endpoint."
        );
        assert_eq!(error(&client, "/api/v1/users?fields=nope").await, "Undefined column names: nope");
        let shown = client.get("/api/v1/users/1?fields=email").await;
        assert_eq!(shown.body, json!({ "email": "ada@x.io" }), "[{}] fields_any", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn sort_is_explicit_and_stable() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        seed(&client).await;

        // default_sort: -age; equal ages keep primary key order; NULLs last on every backend.
        assert_eq!(names(&client, "").await, ["Ada", "Cem", "Dan", "Bob"], "[{}]", t.name);
        assert_eq!(names(&client, "sort=age").await, ["Cem", "Dan", "Ada", "Bob"], "[{}]", t.name);
        assert_eq!(names(&client, "sort=-name").await, ["Dan", "Cem", "Bob", "Ada"], "[{}]", t.name);
        assert_eq!(
            error(&client, "/api/v1/users?sort=email").await,
            "Sorting by `email` is not allowed. Allowed: name, age"
        );
        assert_eq!(error(&client, "/api/v1/users?sort=name,-name").await, "`name` is sorted twice.");
        t
    })
    .await;
}

#[tokio::test]
async fn q_filters_with_every_operator() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        seed(&client).await;
        let q = |filter: &str| format!("q={}", urlencode(filter));

        assert_eq!(names(&client, &q(r#"{"age.$gt":30}"#)).await, ["Ada"], "[{}]", t.name);
        assert_eq!(names(&client, &q(r#"{"age":30}"#)).await, ["Cem", "Dan"]);
        assert_eq!(names(&client, &q(r#"{"age.$not":30}"#)).await, ["Ada"], "<> skips NULL in SQL");
        assert_eq!(names(&client, &q(r#"{"age":null}"#)).await, ["Bob"]);
        assert_eq!(names(&client, &q(r#"{"age.$not":null}"#)).await, ["Ada", "Cem", "Dan"]);
        assert_eq!(names(&client, &q(r#"{"name.$like":"*a*"}"#)).await, ["Ada", "Dan"], "[{}]", t.name);
        assert_eq!(names(&client, &q(r#"{"id.$in":[1,3]}"#)).await, ["Ada", "Cem"]);
        assert_eq!(names(&client, &q(r#"{"age.$between":[29,31]}"#)).await, ["Cem", "Dan"]);
        assert_eq!(names(&client, &q(r#"[{"name":"Ada"},{"$or.name":"Bob"}]"#)).await, ["Ada", "Bob"]);
        assert_eq!(names(&client, &q(r#"{"age":30,"name":"Dan"}"#)).await, ["Dan"], "AND by default");
        let grouped = r#"[{"age":30},[{"$or.name":"Ada"},{"age.$gt":35}]]"#;
        assert_eq!(names(&client, &q(grouped)).await, ["Ada", "Cem", "Dan"], "age = 30 OR (name = Ada AND age > 35)");

        let page = client.get(&format!("/api/v1/users?{}", q(r#"{"age":30}"#))).await;
        assert_eq!(page.body["pagination"]["total"], 2, "[{}] COUNT sees the filter", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn bad_filters_are_400_with_a_reason() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        let e = |filter: &'static str| {
            let client = &client;
            async move { error(client, &format!("/api/v1/users?q={}", urlencode(filter))).await }
        };
        assert!(
            e(r#"{"age":30,"$or.name":"Ada","name":"Bob"}"#)
                .await
                .starts_with("Ambiguous filter: AND and OR are mixed")
        );
        assert_eq!(
            e(r#"{"name.$gt":"A"}"#).await,
            "The filter `name >` is not allowed. Allowed on name: =, <>, like, not like"
        );
        assert_eq!(e(r#"{"email":"x"}"#).await, "Filtering on `email` is not allowed on this endpoint.");
        assert_eq!(e(r#"{"nope":1}"#).await, "Undefined column names: nope");
        assert_eq!(e(r#"{"age":"old"}"#).await, "Invalid filter value for age: The age must be an integer.");
        assert_eq!(e(r#"{"age.$foo":1}"#).await, "Unknown filter operator: $foo");
        assert_eq!(e(r#"{"age.$between":[1]}"#).await, "age.$between needs exactly two values: [from, to].");
        assert_eq!(e(r#"{"name; DROP":1}"#).await, "Unacceptable field name: name; DROP");
        assert_eq!(e("[[[[[[[{}]]]]]]]").await, "The filter is nested too deeply (more than 6 levels).");
        assert_eq!(e("not json").await, "Unacceptable query string: not json");
        assert_eq!(e("[]").await, "A filter group is empty.");
        assert_eq!(t.count("users").await, 0);
        t
    })
    .await;
}

#[tokio::test]
async fn related_filters_join_the_has_one_table() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        seed(&client).await;
        for (title, user) in [("Ada 1", 1), ("Bob 1", 2), ("Ada 2", 1)] {
            client.post("/api/v1/posts", json!({ "title": title, "user_id": user })).await;
        }
        let r = client.get(&format!("/api/v1/posts?q={}", urlencode(r#"{"author.name":"Ada"}"#))).await;
        assert_eq!(r.status, 200, "[{}] {}", t.name, r.text);
        let titles: Vec<&str> =
            r.body["data"].as_array().into_iter().flatten().filter_map(|p| p["title"].as_str()).collect();
        assert_eq!(titles, ["Ada 1", "Ada 2"], "[{}]", t.name);
        assert_eq!(r.body["pagination"]["total"], 2);
        assert_eq!(r.body["data"][0].get("author"), None, "a filter joins, it does not include");
        t
    })
    .await;
}

#[tokio::test]
async fn trashed_and_the_q_group_cannot_widen_the_base_query() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        for title in ["one", "two"] {
            client.post("/api/v1/notes", json!({ "title": title })).await;
        }
        assert_eq!(client.delete("/api/v1/notes/2").await.status, 204);

        // `id = 1 OR id = 2` stays inside its own parentheses: `deleted_at IS NULL AND (..)`.
        let r = client.get(&format!("/api/v1/notes?q={}", urlencode(r#"[{"id":1},{"$or.id":2}]"#))).await;
        assert_eq!(r.body["pagination"]["total"], 1, "[{}] {}", t.name, r.text);

        let all = client.get("/api/v1/notes?trashed=true").await;
        assert_eq!(all.body["pagination"]["total"], 2, "[{}]", t.name);
        assert_eq!(client.get("/api/v1/notes?trashed=no").await.body["pagination"]["total"], 1);
        assert_eq!(client.get("/api/v1/notes/2?trashed=yes").await.status, 200, "[{}] show", t.name);
        assert_eq!(client.get("/api/v1/notes/2").await.status, 404);
        let e = error(&client, "/api/v1/notes/all?trashed=true").await;
        assert_eq!(e, "The `trashed` parameter is not enabled on this endpoint.");
        t
    })
    .await;
}

#[tokio::test]
async fn closed_features_and_explain() {
    each_backend(ddl, |t| async move {
        let (app, client) = app(&t);
        seed(&client).await;
        for path in ["/api/v1/users/all?sort=name", "/api/v1/users/all?fields=id", "/api/v1/users/all?q={}"] {
            assert!(error(&client, path).await.ends_with("parameter is not enabled on this endpoint."), "{path}");
        }

        let route = app.routes().into_iter().find(|r| r.method == "GET" && r.path == "/api/v1/users").expect("route");
        let detail = |step: &str| route.steps.iter().find(|s| s.label == step).map(|s| s.detail.clone()).unwrap_or_default();
        assert_eq!(
            detail("query.parse"),
            "page, per_page fixed at 10 · fields: id, name, age · sort: name, age · q: age: =, <>, >, >=, <, <=, is null, is not null, between, not between · name: =, <>, like, not like · id: in, not in"
        );
        assert_eq!(detail("query.paginate"), "(q) · ORDER BY sort | default -age | pk · COUNT(*) + LIMIT/OFFSET");

        let r = client.get(&format!("/api/v1/users?fields=id&sort=name&q={}", urlencode(r#"{"age":30}"#))).await;
        assert_eq!(r.steps(), route.step_labels(), "[{}]", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn build_rejects_filters_that_cannot_work() {
    let errors = App::new(AppConfig::default(), Database::lazy_for_tests(), ())
        .version(
            Version::new("v1").resource(
                Resource::new("users", &users::TABLE)
                    .add(
                        paginate().filter(
                            Filters::new()
                                .column(users::AGE, [Op::Like]) // EFESUS-E012
                                .column(users::NAME, Ops::TEXT_CI) // EFESUS-E014 x2 (SQLite)
                                .related(USER_POSTS, posts::TITLE, [Op::Eq]) // EFESUS-E022
                                .related(POST_AUTHOR, users::NAME, [Op::Eq]), // EFESUS-E020: starts at posts
                        ),
                    )
                    .add(list_all().fields([posts::TITLE]).with_trashed()), // EFESUS-E010, EFESUS-E013
            ),
        )
        .build()
        .err()
        .expect("build must fail");
    let mut codes = errors.codes();
    codes.sort_unstable();
    assert_eq!(
        codes,
        ["EFESUS-E010", "EFESUS-E012", "EFESUS-E013", "EFESUS-E014", "EFESUS-E014", "EFESUS-E020", "EFESUS-E022"],
        "{errors}"
    );
}

/// Percent-encodes a query value (enough for these tests).
fn urlencode(raw: &str) -> String {
    raw.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[tokio::test]
async fn ilike_works_on_postgres() {
    each_backend(ddl, |t| async move {
        if !t.is_postgres() {
            return t; // ILIKE does not exist on SQLite (EFESUS-E014 at build)
        }
        let resource = Resource::new("users", &users::TABLE)
            .add(insert().fillable([users::EMAIL, users::NAME]))
            .add(paginate().filter(Filters::new().column(users::NAME, Ops::TEXT_CI)));
        let client = App::new(AppConfig::default(), t.db.clone(), ())
            .version(Version::new("v1").resource(resource))
            .build()
            .expect("build on postgres")
            .test_client();
        seed(&client).await;
        let r = client.get(&format!("/api/v1/users?q={}", urlencode(r#"{"name.$iLike":"*ADA*"}"#))).await;
        assert_eq!(r.body["data"][0]["name"], "Ada", "{}", r.text);
        assert_eq!(r.body["pagination"]["total"], 1);
        t
    })
    .await;
}
