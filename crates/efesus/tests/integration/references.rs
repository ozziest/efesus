//! `check_references`: a has_one foreign key in the form must point at an existing row. On
//! both backends.

use crate::common::schema::relations::{POST_AUTHOR, USER_POSTS};
use crate::common::schema::{ddl, posts, users};
use crate::common::{TestDb, each_backend};
use efesus::prelude::*;
use efesus::testing::TestClient;
use serde_json::json;

fn app(t: &TestDb) -> (efesus::BuiltApp<()>, TestClient) {
    let config = AppConfig { steps_header: true, ..AppConfig::default() };
    let app = App::new(config, t.db.clone(), ())
        .version(
            Version::new("v1")
                .resource(Resource::new("users", &users::TABLE).add(insert().fillable([users::EMAIL, users::NAME])))
                .resource(
                    Resource::new("posts", &posts::TABLE)
                        .add(insert().fillable([posts::TITLE, posts::USER_ID]).check_references([POST_AUTHOR]))
                        .add(update().fillable([posts::TITLE, posts::USER_ID]).check_references([POST_AUTHOR]))
                        .add(patch().transaction().fillable([posts::USER_ID]).check_references([POST_AUTHOR])),
                ),
        )
        .build()
        .expect("build");
    let client = app.test_client();
    (app, client)
}

#[tokio::test]
async fn a_missing_reference_is_a_400() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        let user = client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada" })).await.body["id"].clone();

        let r = client.post("/api/v1/posts", json!({ "title": "Hi", "user_id": 404 })).await;
        assert_eq!(r.status, 400, "[{}] {}", t.name, r.text);
        assert_eq!(r.body, json!({ "errors": { "user_id": ["Invalid value: user_id = 404"] } }));
        assert_eq!(t.count("posts").await, 0);

        let ok = client.post("/api/v1/posts", json!({ "title": "Hi", "user_id": user })).await;
        assert_eq!(ok.status, 201, "[{}] {}", t.name, ok.text);
        let none = client.post("/api/v1/posts", json!({ "title": "No author", "user_id": null })).await;
        assert_eq!(none.status, 201, "[{}] null is not checked: {}", t.name, none.text);

        let id = ok.body["id"].as_i64().unwrap_or_default();
        let r = client.put(&format!("/api/v1/posts/{id}"), json!({ "title": "x", "user_id": 99 })).await;
        assert_eq!(r.body["errors"]["user_id"][0], "Invalid value: user_id = 99", "[{}] update", t.name);
        let r = client.patch(&format!("/api/v1/posts/{id}"), json!({ "user_id": 98 })).await;
        assert_eq!(r.body["errors"]["user_id"][0], "Invalid value: user_id = 98", "[{}] patch", t.name);
        // Patch checks only what was sent: the stored user_id is not checked again.
        assert_eq!(client.patch(&format!("/api/v1/posts/{id}"), json!({})).await.status, 200);
        t
    })
    .await;
}

#[tokio::test]
async fn type_errors_come_first_and_explain_lists_the_step() {
    each_backend(ddl, |t| async move {
        let (app, client) = app(&t);
        let r = client.post("/api/v1/posts", json!({ "title": "Hi", "user_id": "one" })).await;
        assert_eq!(r.body["errors"]["user_id"][0], "The user_id must be an integer.", "[{}]", t.name);
        assert!(!r.steps().contains(&"form.references".to_string()), "validation stopped first");

        let route = app.routes().into_iter().find(|r| r.method == "POST" && r.path == "/api/v1/posts");
        let step = route.and_then(|r| r.steps.into_iter().find(|s| s.label == "form.references"));
        assert_eq!(step.map(|s| s.detail).as_deref(), Some("posts.user_id → users.id"));

        let user = client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada" })).await.body["id"].clone();
        let r = client.post("/api/v1/posts", json!({ "title": "Hi", "user_id": user })).await;
        let described = app
            .routes()
            .into_iter()
            .find(|r| r.method == "POST" && r.path == "/api/v1/posts")
            .map(|r| r.step_labels())
            .unwrap_or_default();
        assert_eq!(r.steps(), described, "[{}]", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn build_rejects_has_many_and_foreign_relations() {
    let errors = App::new(AppConfig::default(), Database::lazy_for_tests(), ())
        .version(
            Version::new("v1")
                .resource(Resource::new("users", &users::TABLE).add(insert().check_references([USER_POSTS]))) // EFESUS-E023
                .resource(Resource::new("u2", &users::TABLE).add(update().check_references([POST_AUTHOR]))), // EFESUS-E010
        )
        .build()
        .err()
        .expect("build must fail");
    let mut codes = errors.codes();
    codes.sort_unstable();
    assert_eq!(codes, ["EFESUS-E010", "EFESUS-E023"]);
    assert!(errors.to_string().contains("`posts` (users.id ← posts.user_id) is has_many"), "{errors}");
}
