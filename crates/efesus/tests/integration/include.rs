//! `?with=`: related rows in the response (has_one, has_many, nested, fields). On both backends.

use crate::common::schema::relations::{POST_AUTHOR, POST_COMMENTS, USER_POSTS};
use crate::common::schema::{comments, ddl, posts, users};
use crate::common::{TestDb, each_backend};
use efesus::prelude::*;
use efesus::testing::TestClient;
use serde_json::json;

fn mark(mut record: Record, _req: &Request) -> Result<Record, Halt> {
    record.set_extra("v", 1);
    Ok(record)
}

fn author() -> Include {
    Include::new(POST_AUTHOR, View::new(&users::TABLE).hide([users::EMAIL])).fields([users::ID, users::NAME])
}

fn post_comments() -> Include {
    Include::new(POST_COMMENTS, View::raw(&comments::TABLE)).order_by([desc(comments::ID)])
}

fn app(t: &TestDb) -> (efesus::BuiltApp<()>, TestClient) {
    let posts_resource = Resource::new("posts", &posts::TABLE)
        .soft_delete(posts::DELETED_AT)
        .add(insert().fillable([posts::TITLE, posts::USER_ID]))
        .add(delete())
        .add(paginate().include(author()).include(post_comments()))
        .add(list_all())
        .add(show().include(author()));
    let users_resource = Resource::new("users", &users::TABLE).add(insert().fillable([users::EMAIL, users::NAME])).add(
        show().include(
            Include::new(USER_POSTS, View::raw(&posts::TABLE))
                .soft_delete(posts::DELETED_AT)
                .include(Include::new(POST_COMMENTS, View::raw(&comments::TABLE))),
        ),
    );
    let comments_resource =
        Resource::new("comments", &comments::TABLE).add(insert().fillable([comments::POST_ID, comments::BODY]));
    let config = AppConfig { steps_header: true, ..AppConfig::default() };
    let version = Version::new("v1")
        .map_records(mark)
        .resource(posts_resource)
        .resource(users_resource)
        .resource(comments_resource);
    let app = App::new(config, t.db.clone(), ()).version(version).build().expect("build");
    let client = app.test_client();
    (app, client)
}

/// Ada (1) wrote posts 1 and 2; post 3 has no author. Post 1 has comments 1 and 2.
async fn seed(client: &TestClient) {
    client.post("/api/v1/users", json!({ "email": "ada@x.io", "name": "Ada" })).await;
    for (title, user) in [("one", Some(1)), ("two", Some(1)), ("orphan", None)] {
        client.post("/api/v1/posts", json!({ "title": title, "user_id": user })).await;
    }
    for body in ["first", "second"] {
        client.post("/api/v1/comments", json!({ "post_id": 1, "body": body })).await;
    }
}

#[tokio::test]
async fn has_one_and_has_many_come_under_the_relation_name() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        seed(&client).await;

        let r = client.get("/api/v1/posts?with=author,comments").await;
        assert_eq!(r.status, 200, "[{}] {}", t.name, r.text);
        let data = &r.body["data"];
        assert_eq!(
            data[0]["author"],
            json!({ "id": 1, "name": "Ada", "age": null, "created_at": null, "updated_at": null, "v": 1 })
        );
        assert_eq!(data[2]["author"], json!(null), "[{}] no author", t.name);
        let bodies: Vec<&str> =
            data[0]["comments"].as_array().into_iter().flatten().filter_map(|c| c["body"].as_str()).collect();
        assert_eq!(bodies, ["second", "first"], "[{}] order_by desc", t.name);
        assert_eq!(data[1]["comments"], json!([]), "[{}] none", t.name);

        let plain = client.get("/api/v1/posts").await;
        assert_eq!(plain.body["data"][0].get("author"), None, "nothing unless asked");
        t
    })
    .await;
}

#[tokio::test]
async fn fields_and_nesting() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        seed(&client).await;

        let r = client.get("/api/v1/posts/1?with=author{name}").await;
        assert_eq!(r.body["author"], json!({ "name": "Ada", "v": 1 }), "[{}] {}", t.name, r.text);

        assert_eq!(client.delete("/api/v1/posts/2").await.status, 204);
        let r = client.get("/api/v1/users/1?with=posts{comments}").await;
        assert_eq!(r.status, 200, "[{}] {}", t.name, r.text);
        let posts = r.body["posts"].as_array().cloned().unwrap_or_default();
        assert_eq!(posts.len(), 1, "[{}] the soft-deleted post is not included", t.name);
        assert_eq!(posts[0]["comments"].as_array().map(Vec::len), Some(2));
        t
    })
    .await;
}

#[tokio::test]
async fn bad_with_is_400() {
    each_backend(ddl, |t| async move {
        let (_, client) = app(&t);
        let e = |path: &'static str| {
            let client = &client;
            async move {
                let r = client.get(path).await;
                assert_eq!(r.status, 400, "{path}: {}", r.text);
                r.body["error"].as_str().unwrap_or_default().to_string()
            }
        };
        assert_eq!(e("/api/v1/posts?with=nope").await, "Undefined relation: nope");
        assert_eq!(e("/api/v1/posts?with=author{email}").await, "The field `email` cannot be selected in `author`.");
        assert_eq!(e("/api/v1/posts?with=author{nope}").await, "It is not a field or a relation: author.nope");
        assert_eq!(e("/api/v1/posts?with=comments{body}").await, "The field `body` cannot be selected in `comments`.");
        assert_eq!(e("/api/v1/posts?with=author,author").await, "`author` is requested twice in with: author,author");
        assert_eq!(e("/api/v1/posts?with=author{name").await, "Unacceptable with: author{name");
        assert_eq!(e("/api/v1/posts/all?with=author").await, "The `with` parameter is not enabled on this endpoint.");
        t
    })
    .await;
}

#[tokio::test]
async fn explain_lists_the_includes() {
    each_backend(ddl, |t| async move {
        let (app, client) = app(&t);
        seed(&client).await;
        let route = app.routes().into_iter().find(|r| r.method == "GET" && r.path == "/api/v1/posts").expect("route");
        let step = route.steps.iter().find(|s| s.label == "include.load").map(|s| s.detail.clone()).unwrap_or_default();
        assert_eq!(
            step,
            "one IN (..) query per requested relation: author (posts.user_id → users.id) fields: id, name [hide: email · version map: integration::include::mark · picked fields] · comments (posts.id ← comments.post_id) [version map: integration::include::mark]"
        );
        let r = client.get("/api/v1/posts?with=author").await;
        assert_eq!(r.steps(), route.step_labels(), "[{}]", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn build_rejects_includes_that_do_not_fit() {
    let errors = App::new(AppConfig::default(), Database::lazy_for_tests(), ())
        .version(
            Version::new("v1").resource(
                Resource::new("posts", &posts::TABLE).add(
                    show()
                        .include(Include::new(USER_POSTS, View::raw(&posts::TABLE))) // EFESUS-E020: starts at users
                        .include(Include::new(POST_AUTHOR, View::raw(&posts::TABLE))) // EFESUS-E021: view of posts
                        .include(Include::new(POST_COMMENTS, View::raw(&comments::TABLE)).fields([users::NAME])) // EFESUS-E010
                        .include(Include::new(POST_COMMENTS, View::raw(&comments::TABLE))), // EFESUS-E020: twice
                ),
            ),
        )
        .build()
        .err()
        .expect("build must fail");
    let mut codes = errors.codes();
    codes.sort_unstable();
    assert_eq!(codes, ["EFESUS-E010", "EFESUS-E020", "EFESUS-E020", "EFESUS-E021"], "{errors}");
}
