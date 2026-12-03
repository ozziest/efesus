//! Nested resources (`Resource::under`), on both backends.

use crate::common::schema::relations::USER_POSTS;
use crate::common::schema::{comments, ddl, posts, users};
use crate::common::{TestDb, each_backend};
use efesus::prelude::*;
use efesus::testing::TestClient;
use serde_json::json;

fn user_parent() -> Parent {
    Parent::new("users", users::ID).param("user_id").link(posts::USER_ID)
}

fn app(t: &TestDb) -> (efesus::BuiltApp<()>, TestClient) {
    let user_posts = Resource::new("posts", &posts::TABLE)
        .under(user_parent())
        .add(insert().fillable([posts::TITLE]))
        .add(paginate())
        .add(list_all())
        .add(show())
        .add(update().fillable([posts::TITLE]))
        .add(patch().fillable([posts::TITLE]))
        .add(delete());
    let post_comments = Resource::new("comments", &comments::TABLE)
        .under(Parent::from_relation(USER_POSTS, "users").param("user_id"))
        .under(Parent::new("posts", posts::ID).param("post_id").link(comments::POST_ID).soft_delete(posts::DELETED_AT))
        .add(insert().fillable([comments::BODY]))
        .add(paginate());
    let config = AppConfig { steps_header: true, ..AppConfig::default() };
    let app = App::new(config, t.db.clone(), ())
        .version(
            Version::new("v1")
                .resource(Resource::new("users", &users::TABLE).add(insert().fillable([users::EMAIL, users::NAME])))
                .resource(user_posts)
                .resource(post_comments),
        )
        .build()
        .expect("build");
    let client = app.test_client();
    (app, client)
}

async fn user(client: &TestClient, email: &str) -> i64 {
    client.post("/api/v1/users", json!({ "email": email, "name": "U" })).await.body["id"].as_i64().unwrap_or_default()
}

#[tokio::test]
async fn the_url_decides_the_parent() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        let (ada, bob) = (user(&client, "ada@x.io").await, user(&client, "bob@x.io").await);

        let r = client.post(&format!("/api/v1/users/{ada}/posts"), json!({ "title": "Hi", "user_id": bob })).await;
        assert_eq!(r.status, 201, "[{}] {}", t.name, r.text);
        assert_eq!(r.body["user_id"], ada, "[{}] the body cannot choose the parent", t.name);
        let post = r.body["id"].as_i64().unwrap_or_default();
        client.post(&format!("/api/v1/users/{bob}/posts"), json!({ "title": "Bob's" })).await;

        let ada_posts = client.get(&format!("/api/v1/users/{ada}/posts")).await;
        assert_eq!(ada_posts.body["pagination"]["total"], 1, "[{}]", t.name);
        let all = client.get(&format!("/api/v1/users/{ada}/posts/all")).await;
        assert_eq!(all.body.as_array().map(Vec::len), Some(1), "[{}]", t.name);
        assert_eq!(client.get(&format!("/api/v1/users/{ada}/posts/{post}")).await.status, 200);

        // Ada's post through Bob's URL does not exist.
        let other = format!("/api/v1/users/{bob}/posts/{post}");
        assert_eq!(client.get(&other).await.status, 404, "[{}] show", t.name);
        assert_eq!(client.put(&other, json!({ "title": "x" })).await.status, 404, "[{}] update", t.name);
        assert_eq!(client.patch(&other, json!({ "title": "x" })).await.status, 404, "[{}] patch", t.name);
        assert_eq!(client.delete(&other).await.status, 404, "[{}] delete", t.name);
        assert_eq!(t.count("posts").await, 2);
        t
    })
    .await;
}

#[tokio::test]
async fn a_missing_or_malformed_parent_stops_the_request() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        let r = client.get("/api/v1/users/404/posts").await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (404, Some("The item is not found on users.")),
            "[{}]",
            t.name
        );
        let r = client.post("/api/v1/users/404/posts", json!({ "title": "Hi" })).await;
        assert_eq!(r.status, 404, "[{}]", t.name);
        assert_eq!(t.count("posts").await, 0);
        let r = client.get("/api/v1/users/abc/posts").await;
        assert_eq!((r.status, r.body["error"].as_str()), (400, Some("Unacceptable parameter: abc")), "[{}]", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn every_level_must_belong_to_the_one_before() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        let (ada, bob) = (user(&client, "ada@x.io").await, user(&client, "bob@x.io").await);
        let post =
            client.post(&format!("/api/v1/users/{ada}/posts"), json!({ "title": "Hi" })).await.body["id"].clone();

        let ok = client.post(&format!("/api/v1/users/{ada}/posts/{post}/comments"), json!({ "body": "Nice" })).await;
        assert_eq!((ok.status, &ok.body["post_id"]), (201, &post), "[{}] {}", t.name, ok.text);

        let r = client.post(&format!("/api/v1/users/{bob}/posts/{post}/comments"), json!({ "body": "x" })).await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (404, Some("The item is not found on posts.")),
            "[{}]",
            t.name
        );

        // A soft-deleted parent is gone too.
        t.exec(&format!("UPDATE posts SET deleted_at = '2026-01-01T00:00:00Z' WHERE id = {post}")).await;
        let r = client.get(&format!("/api/v1/users/{ada}/posts/{post}/comments")).await;
        assert_eq!(r.status, 404, "[{}] {}", t.name, r.text);
        t
    })
    .await;
}

#[tokio::test]
async fn explain_shows_the_check_the_filter_and_the_binding() {
    each_backend(ddl, |t| async move {
        let (app, client) = app(&t);
        let route = |method: &str, path: &str| {
            app.routes().into_iter().find(|r| r.method == method && r.path == path).expect("route")
        };
        let detail = |method: &str, path: &str, step: &str| {
            route(method, path).steps.into_iter().find(|s| s.label == step).map(|s| s.detail).unwrap_or_default()
        };
        let items = "/api/v1/users/{user_id}/posts";
        assert_eq!(detail("GET", items, "parents.check"), "users.id = {user_id}");
        assert_eq!(detail("GET", items, "query.base"), "WHERE user_id = {user_id}");
        assert_eq!(detail("POST", items, "form.bind_parent"), "posts.user_id = {user_id}");
        let nested = "/api/v1/users/{user_id}/posts/{post_id}/comments";
        assert_eq!(
            detail("POST", nested, "parents.check"),
            "users.id = {user_id} · posts.id = {post_id} AND posts.deleted_at IS NULL AND posts.user_id = {user_id}"
        );

        let ada = user(&client, "ada@x.io").await;
        let base = format!("/api/v1/users/{ada}/posts");
        let r = client.post(&base, json!({ "title": "Hi" })).await;
        assert_eq!(r.steps(), route("POST", items).step_labels(), "[{}] insert", t.name);
        let r = client.get(&base).await;
        assert_eq!(r.steps(), route("GET", items).step_labels(), "[{}] paginate", t.name);
        let id = client.get(&base).await.body["data"][0]["id"].as_i64().unwrap_or_default();
        let r = client.patch(&format!("{base}/{id}"), json!({ "title": "Hey" })).await;
        assert_eq!(r.steps(), route("PATCH", &format!("{items}/{{id}}")).step_labels(), "[{}] patch", t.name);
        let r = client.delete(&format!("{base}/{id}")).await;
        assert_eq!(r.steps(), route("DELETE", &format!("{items}/{{id}}")).step_labels(), "[{}] delete", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn build_rejects_incomplete_or_unsafe_nesting() {
    let version = Version::new("v1")
        .resource(Resource::new("a", &posts::TABLE).under(Parent::new("users", users::ID)).add(show())) // E018 x2
        .resource(
            Resource::new("b", &posts::TABLE)
                .under(Parent::new("users", users::ID).param("id").link(posts::USER_ID)) // E018: id is the item param
                .add(show()),
        )
        .resource(
            Resource::new("c", &posts::TABLE)
                .under(Parent::new("users", users::ID).param("user_id").link(comments::POST_ID)) // E010
                .add(show()),
        )
        .resource(
            Resource::new("d", &posts::TABLE)
                .under(user_parent().soft_delete(posts::DELETED_AT)) // E017: not a users column
                .add(insert().fillable([posts::TITLE, posts::USER_ID])) // E019
                .add(patch().fillable([posts::USER_ID])), // E019
        );
    let errors = App::new(AppConfig::default(), Database::lazy_for_tests(), ())
        .version(version)
        .build()
        .err()
        .expect("build must fail");
    let mut codes = errors.codes();
    codes.sort_unstable();
    assert_eq!(
        codes,
        ["EFESUS-E010", "EFESUS-E017", "EFESUS-E018", "EFESUS-E018", "EFESUS-E018", "EFESUS-E019", "EFESUS-E019"],
        "{errors}"
    );
    let text = errors.to_string();
    assert!(text.contains("param `id` is used twice in this path."), "{text}");
    assert!(text.contains("link comments.post_id does not belong to table posts."), "{text}");
    assert!(text.contains("posts.user_id is the parent link of this nested resource"), "{text}");
}
