//! Form bodies (`application/x-www-form-urlencoded`) and `reject_unknown`, on both backends.

use crate::common::schema::{ddl, users};
use crate::common::{TestDb, each_backend};
use efesus::http::Method;
use efesus::prelude::*;
use efesus::testing::TestClient;
use serde_json::json;

/// One function for every write endpoint (`WriteEndpoint`). `.reject_unknown()` comes before
/// `.form(..)` on purpose: the form must not turn it off.
fn strict<E: WriteEndpoint>(endpoint: E) -> E {
    endpoint.reject_unknown().form(Form::new().fillable([users::NAME]))
}

fn app(t: &TestDb) -> TestClient {
    let resource = Resource::new("users", &users::TABLE)
        .add(insert().fillable([users::EMAIL, users::NAME, users::AGE]))
        .add(strict(update()))
        .add(patch().fillable([users::NAME]).reject_unknown());
    App::new(AppConfig::default(), t.db.clone(), ())
        .version(Version::new("v1").resource(resource))
        .build()
        .expect("build")
        .test_client()
}

#[tokio::test]
async fn form_values_get_their_column_types() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let r = client.send_form(Method::POST, "/api/v1/users", "email=ada%40x.io&name=Ada+L.&age=36").await;
        assert_eq!(r.status, 201, "[{}] {}", t.name, r.text);
        assert_eq!(
            (&r.body["email"], &r.body["name"], &r.body["age"]),
            (&json!("ada@x.io"), &json!("Ada L."), &json!(36))
        );

        let charset = "application/x-www-form-urlencoded; charset=UTF-8";
        let r = client.send_typed(Method::POST, "/api/v1/users", charset, "email=b%40x.io&name=Bob").await;
        assert_eq!(r.status, 201, "[{}] {}", t.name, r.text);

        let r = client.send_form(Method::POST, "/api/v1/users", "email=c%40x.io&name=Cem&age=old").await;
        assert_eq!(r.body["errors"]["age"][0], "The age must be an integer.", "[{}]", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn ambiguous_or_broken_form_bodies_are_400() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let r = client.send_form(Method::POST, "/api/v1/users", "email=a%40x.io&name=A&name=B").await;
        assert_eq!((r.status, r.body["error"].as_str()), (400, Some("The `name` field is sent more than once.")));
        let r = client.send_form(Method::POST, "/api/v1/users", "email=a%40x.io&name=%FF").await;
        assert_eq!(r.body["error"], "The request body is not valid UTF-8.", "[{}]", t.name);
        assert_eq!(t.count("users").await, 0);
        t
    })
    .await;
}

#[tokio::test]
async fn reject_unknown_names_every_extra_key() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let id = client.post("/api/v1/users", json!({ "email": "a@x.io", "name": "Ada" })).await.body["id"].clone();
        let path = format!("/api/v1/users/{id}");

        let r = client.patch(&path, json!({ "name": "Ada L.", "email": "x@y.zz", "is_admin": true })).await;
        assert_eq!(r.status, 400, "[{}] {}", t.name, r.text);
        assert_eq!(
            r.body["errors"],
            json!({ "email": ["The email field is not allowed."], "is_admin": ["The is_admin field is not allowed."] })
        );
        let r = client.send_form(Method::PATCH, &path, "name=Ada+L.&is_admin=1").await;
        assert_eq!(r.body["errors"]["is_admin"][0], "The is_admin field is not allowed.", "[{}] form body", t.name);
        assert_eq!(client.patch(&path, json!({ "name": "Ada L." })).await.status, 200);
        t
    })
    .await;
}

#[tokio::test]
async fn reject_unknown_survives_a_later_form() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let id = client.post("/api/v1/users", json!({ "email": "a@x.io", "name": "Ada" })).await.body["id"].clone();
        let path = format!("/api/v1/users/{id}");

        let r = client.put(&path, json!({ "name": "Ada L.", "is_admin": true })).await;
        assert_eq!(r.status, 400, "[{}] {}", t.name, r.text);
        assert_eq!(r.body["errors"], json!({ "is_admin": ["The is_admin field is not allowed."] }));
        assert_eq!(client.put(&path, json!({ "name": "Ada L." })).await.status, 200, "[{}]", t.name);
        t
    })
    .await;
}
