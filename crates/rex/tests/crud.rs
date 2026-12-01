//! The five MVP endpoints end to end, over HTTP, on both backends.

mod common;

use common::schema::{ddl, users};
use common::{TestDb, each_backend};
use rex::http::Method;
use rex::prelude::*;
use rex::rules::{email, max, min, required};
use rex::testing::TestClient;
use serde_json::json;

fn app(t: &TestDb) -> TestClient {
    let resource = Resource::new("users", &users::TABLE)
        .add(
            insert()
                .fillable([users::EMAIL, users::NAME, users::AGE])
                .validate(
                    Rules::new()
                        .field(users::EMAIL, [required(), email()])
                        .field(users::NAME, [required(), min(2), max(50)]),
                )
                .timestamps(users::CREATED_AT, users::UPDATED_AT),
        )
        .add(paginate().per_page(PerPage { default: 2, min: 1, max: 5 }))
        .add(show())
        .add(update().fillable([users::NAME, users::AGE]).touch(users::UPDATED_AT))
        .add(delete());
    let built = App::new(AppConfig::default(), t.db.clone(), ())
        .version(Version::new("v1").resource(resource))
        .build()
        .expect("build");
    TestClient::new(&built)
}

#[tokio::test]
async fn full_crud_flow() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let created = client
            .post("/api/v1/users", json!({ "email": "ada@example.com", "name": "Ada", "age": 36, "id": 999 }))
            .await;
        assert_eq!(created.status, 201, "[{}] {}", t.name, created.text);
        let id = created.body["id"].as_i64().expect("id");
        assert_ne!(id, 999, "id is not fillable, so the client value is dropped");
        assert_eq!(created.body["name"], "Ada");
        assert_eq!(created.body["age"], 36);
        let created_at = created.body["created_at"].as_str().expect("created_at").to_string();
        assert_eq!(created_at.len(), 27, "fixed-width UTC timestamp: {created_at}");
        assert_eq!(created.body["updated_at"], created.body["created_at"]);

        let shown = client.get(&format!("/api/v1/users/{id}")).await;
        assert_eq!(shown.status, 200);
        assert_eq!(shown.body, created.body, "[{}] show returns what insert returned", t.name);

        let updated =
            client.put(&format!("/api/v1/users/{id}"), json!({ "name": "Ada L.", "email": "ignored@x.io" })).await;
        assert_eq!(updated.status, 200, "{}", updated.text);
        assert_eq!(updated.body["name"], "Ada L.");
        assert_eq!(updated.body["email"], "ada@example.com", "email is not fillable on update");
        assert_eq!(updated.body["created_at"], created_at.as_str());
        assert!(updated.body["updated_at"].as_str() >= Some(created_at.as_str()));

        let deleted = client.delete(&format!("/api/v1/users/{id}")).await;
        assert_eq!(deleted.status, 204);
        assert_eq!(deleted.text, "");
        assert_eq!(client.get(&format!("/api/v1/users/{id}")).await.status, 404);
        assert_eq!(t.count("users").await, 0);
        t
    })
    .await;
}

#[tokio::test]
async fn pagination() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        for i in 0..5 {
            let r = client
                .post("/api/v1/users", json!({ "email": format!("u{i}@x.io"), "name": format!("User {i}") }))
                .await;
            assert_eq!(r.status, 201, "{}", r.text);
        }
        let first = client.get("/api/v1/users").await;
        assert_eq!(first.status, 200);
        assert_eq!(
            first.body["pagination"],
            json!({ "total": 5, "lastPage": 3, "perPage": 2, "currentPage": 1, "from": 0, "to": 2 })
        );
        assert_eq!(first.body["data"][0]["name"], "User 0", "ordered by primary key");

        let last = client.get("/api/v1/users?page=3&per_page=2").await;
        assert_eq!(last.body["data"].as_array().map(Vec::len), Some(1));
        assert_eq!(last.body["pagination"]["from"], 4);
        assert_eq!(last.body["pagination"]["to"], 5);

        let beyond = client.get("/api/v1/users?page=9").await;
        assert_eq!(beyond.status, 200);
        assert_eq!(beyond.body["data"], json!([]));

        let big = client.get("/api/v1/users?per_page=50").await;
        assert_eq!(big.status, 400);
        assert_eq!(big.body["error"], "Unacceptable 'per_page' value! Current value is '50'. It should be between 1-5");

        let sorted = client.get("/api/v1/users?sort=name").await;
        assert_eq!(sorted.status, 400, "features are closed by default");
        assert_eq!(sorted.body["error"], "The `sort` parameter is not enabled on this endpoint.");
        t
    })
    .await;
}

#[tokio::test]
async fn validation_and_type_errors() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let r = client.post("/api/v1/users", json!({ "email": "nope", "age": "old" })).await;
        assert_eq!(r.status, 400);
        assert_eq!(
            r.body,
            json!({ "errors": {
                "email": ["The email format is invalid."],
                "name": ["The name field is required."],
                "age": ["The age must be an integer."],
            } })
        );

        let r = client
            .post("/api/v1/users", json!({ "email": "a@b.co", "name": "x".repeat(51), "age": 3_000_000_000_i64 }))
            .await;
        assert_eq!(r.status, 400);
        assert_eq!(r.body["errors"]["age"], json!(["The age must be a 32-bit integer."]));
        assert_eq!(
            r.body["errors"]["name"],
            json!(["The name may not be greater than 50 characters.", "The name must be at most 50 characters."])
        );
        assert_eq!(t.count("users").await, 0, "nothing reached the database");

        let r = client.post("/api/v1/users", json!([1, 2])).await;
        assert_eq!((r.status, r.body["error"].as_str()), (400, Some("The request body must be a JSON object.")));
        let r = client.send_raw(Method::POST, "/api/v1/users", "{not json").await;
        assert_eq!((r.status, r.body["error"].as_str()), (400, Some("The request body is not valid JSON.")));
        t
    })
    .await;
}

#[tokio::test]
async fn ids_and_not_found() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let r = client.get("/api/v1/users/abc").await;
        assert_eq!((r.status, r.body["error"].as_str()), (400, Some("Unacceptable parameter: abc")));
        let r = client.get("/api/v1/users/42").await;
        assert_eq!((r.status, r.body["error"].as_str()), (404, Some("The item is not found on users.")));
        assert_eq!(client.put("/api/v1/users/42", json!({ "name": "X" })).await.status, 404);
        assert_eq!(client.delete("/api/v1/users/42").await.status, 404);
        let r = client.get("/api/v1/nothing").await;
        assert_eq!((r.status, r.body["error"].as_str()), (404, Some("Resource not found")));
        let r = client.send_raw(Method::PATCH, "/api/v1/users/1", "{}").await;
        assert_eq!(r.status, 405);
        assert_eq!(r.headers.get("x-powered-by").and_then(|v| v.to_str().ok()), Some("Rex API"));
        t
    })
    .await;
}

#[tokio::test]
async fn update_with_empty_form_returns_item() {
    each_backend(ddl, |t| async move {
        let client = TestClient::new(
            &App::new(AppConfig::default(), t.db.clone(), ())
                .version(
                    Version::new("v1").resource(
                        Resource::new("users", &users::TABLE)
                            .add(insert().fillable([users::EMAIL, users::NAME]))
                            .add(update().fillable([users::NAME])),
                    ),
                )
                .build()
                .expect("build"),
        );
        let created = client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada" })).await;
        let id = created.body["id"].as_i64().unwrap_or_default();
        let r = client.put(&format!("/api/v1/users/{id}"), json!({})).await;
        assert_eq!(r.status, 200, "{}", r.text);
        assert_eq!(r.body, created.body);
        t
    })
    .await;
}
