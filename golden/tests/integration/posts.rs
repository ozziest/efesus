use crate::common::each_backend;
use efesus::serde_json::json;

async fn author(env: &crate::common::Env) -> i64 {
    env.client.post("/api/v1/users", json!({ "email": "author@x.io", "name": "Author" })).await.body["id"]
        .as_i64()
        .unwrap_or_default()
}

#[tokio::test]
async fn drafts_are_hidden_from_readers() {
    each_backend(|env| async move {
        let user = author(&env).await;
        let draft = env.client.post("/api/v1/posts", json!({ "user_id": user, "title": "Draft", "body": "..." })).await;
        assert_eq!(draft.status, 201, "{}", draft.text);
        assert_eq!(draft.body["published"], false, "database default");
        let live = env
            .client
            .post("/api/v1/posts", json!({ "user_id": user, "title": "Live", "body": "...", "published": true }))
            .await;

        let list = env.client.get("/api/v1/posts").await;
        assert_eq!(list.body["pagination"]["total"], 1, "[{}]", env.backend);
        assert_eq!(list.body["data"][0]["title"], "Live");
        assert_eq!(list.body["pagination"]["perPage"], 20, "the resource overrides the preset");

        let draft_id = draft.body["id"].as_i64().unwrap_or_default();
        assert_eq!(env.client.get(&format!("/api/v1/posts/{draft_id}")).await.status, 404);
        let live_id = live.body["id"].as_i64().unwrap_or_default();
        assert_eq!(env.client.get(&format!("/api/v1/posts/{live_id}")).await.status, 200);

        let published = env
            .client
            .put(&format!("/api/v1/posts/{draft_id}"), json!({ "title": "Draft", "body": "Done", "published": true }))
            .await;
        assert_eq!(published.status, 200, "{}", published.text);
        assert_eq!(env.client.get("/api/v1/posts").await.body["pagination"]["total"], 2);
    })
    .await;
}

#[tokio::test]
async fn the_author_must_exist() {
    each_backend(|env| async move {
        let r = env.client.post("/api/v1/posts", json!({ "user_id": 404, "title": "Hello", "body": "x" })).await;
        assert_eq!(r.status, 400, "[{}]", env.backend);
        assert_eq!(r.body["errors"]["user_id"], json!(["Invalid value: user_id = 404"]), "[{}]", env.backend);
        let r = env.client.post("/api/v1/posts", json!({ "user_id": "one", "title": "Hello", "body": "x" })).await;
        assert_eq!(r.body["errors"]["user_id"], json!(["The user_id must be an integer."]));
        let r = env
            .client
            .post("/api/v1/posts", json!({ "user_id": 1, "title": "Hi", "body": "x", "published": "yes" }))
            .await;
        assert_eq!(r.body["errors"]["published"], json!(["The published must be true or false."]));
        assert_eq!(r.body["errors"]["title"], json!(["The title must be at least 3 characters."]));
    })
    .await;
}

#[tokio::test]
async fn deleted_posts_disappear_until_forced_out() {
    each_backend(|env| async move {
        let user = author(&env).await;
        let post = env
            .client
            .post("/api/v1/posts", json!({ "user_id": user, "title": "Old", "body": "...", "published": true }))
            .await;
        let path = format!("/api/v1/posts/{}", post.body["id"].as_i64().unwrap_or_default());

        assert_eq!(env.admin.delete(&path).await.status, 204, "[{}]", env.backend);
        assert_eq!(env.client.get(&path).await.status, 404);
        assert_eq!(env.client.get("/api/v1/posts").await.body["pagination"]["total"], 0);

        assert_eq!(env.client.delete(&format!("{path}/force")).await.status, 401, "force needs the admin token");
        assert_eq!(env.admin.delete(&format!("{path}/force")).await.status, 204, "[{}]", env.backend);
        assert_eq!(env.admin.delete(&format!("{path}/force")).await.status, 404, "[{}] gone for real", env.backend);
    })
    .await;
}

#[tokio::test]
async fn a_users_posts_live_under_the_user() {
    each_backend(|env| async move {
        let ada = author(&env).await;
        let path = format!("/api/v1/users/{ada}/posts");
        let r =
            env.client.post(&path, json!({ "title": "Mine", "body": "...", "published": true, "user_id": 999 })).await;
        assert_eq!((r.status, &r.body["user_id"]), (201, &json!(ada)), "[{}] {}", env.backend, r.text);

        let list = env.client.get(&path).await;
        assert_eq!(list.body["pagination"]["total"], 1, "[{}]", env.backend);
        assert_eq!(env.client.get("/api/v1/users/999/posts").await.status, 404, "[{}]", env.backend);
    })
    .await;
}

#[tokio::test]
async fn readers_can_sort_filter_and_pick_fields() {
    each_backend(|env| async move {
        let ada = author(&env).await;
        for title in ["First", "Second"] {
            let body = json!({ "user_id": ada, "title": title, "body": "...", "published": true });
            assert_eq!(env.client.post("/api/v1/posts", body).await.status, 201);
        }
        let list = env.client.get("/api/v1/posts?fields=title").await;
        assert_eq!(
            list.body["data"],
            json!([{ "title": "Second" }, { "title": "First" }]),
            "[{}] newest first",
            env.backend
        );

        let by_title = env.client.get("/api/v1/posts?sort=title&fields=title").await;
        assert_eq!(by_title.body["data"][0]["title"], "First");

        let q = "%7B%22author.name%22%3A%22Author%22%2C%22title.%24like%22%3A%22F*%22%7D"; // {"author.name":"Author","title.$like":"F*"}
        let filtered = env.client.get(&format!("/api/v1/posts?q={q}")).await;
        assert_eq!(filtered.body["pagination"]["total"], 1, "[{}] {}", env.backend, filtered.text);
    })
    .await;
}

#[tokio::test]
async fn a_post_can_bring_its_author() {
    each_backend(|env| async move {
        let ada = author(&env).await;
        let body = json!({ "user_id": ada, "title": "Hello", "body": "...", "published": true });
        let post = env.client.post("/api/v1/posts", body).await.body["id"].clone();

        let r = env.client.get(&format!("/api/v1/posts/{post}?with=author")).await;
        assert_eq!(r.status, 200, "[{}] {}", env.backend, r.text);
        assert_eq!(r.body["author"]["display_name"], "Author", "the include uses the author's view");
        assert_eq!(r.body["author"].get("email"), None, "[{}] the view hides the email", env.backend);
    })
    .await;
}

#[tokio::test]
async fn tags_are_a_one_line_crud() {
    each_backend(|env| async move {
        let r = env.client.post("/api/v1/tags", json!({ "name": "rust" })).await;
        assert_eq!(r.status, 201, "[{}] {}", env.backend, r.text);
        let id = r.body["id"].as_i64().unwrap_or_default();
        let path = format!("/api/v1/tags/{id}");
        assert_eq!(env.client.patch(&path, json!({ "name": "rustlang" })).await.body["name"], "rustlang");
        assert_eq!(env.client.get("/api/v1/tags").await.body["pagination"]["total"], 1);
        assert_eq!(env.client.post("/api/v1/tags", json!({ "name": "x" })).await.status, 400, "rules apply");
        assert_eq!(env.client.delete(&path).await.status, 401, "the preset's delete is admin-only");
        assert_eq!(env.admin.delete(&path).await.status, 204);
    })
    .await;
}

#[tokio::test]
async fn post_writes_refuse_unknown_keys() {
    each_backend(|env| async move {
        let ada = author(&env).await;
        let r = env
            .client
            .post("/api/v1/posts", json!({ "user_id": ada, "title": "Hello", "body": "x", "views": 9 }))
            .await;
        assert_eq!(r.status, 400, "[{}] {}", env.backend, r.text);
        assert_eq!(r.body["errors"]["views"][0], "The views field is not allowed.");

        let post = env.client.post("/api/v1/posts", json!({ "user_id": ada, "title": "Hello", "body": "x" })).await;
        let path = format!("/api/v1/posts/{}", post.body["id"]);
        let r = env.client.patch(&path, json!({ "user_id": 7 })).await;
        assert_eq!(r.status, 400, "[{}] PATCH cannot move a post to another author: {}", env.backend, r.text);

        let r = env.client.patch(&path, json!({ "title": "Hello again" })).await;
        assert_eq!(r.status, 200, "[{}] {}", env.backend, r.text);
        assert_eq!(
            (&r.body["title"], &r.body["body"]),
            (&json!("Hello again"), &json!("x")),
            "only the sent field changes"
        );
    })
    .await;
}

#[tokio::test]
async fn the_list_can_bring_authors() {
    each_backend(|env| async move {
        let ada = author(&env).await;
        let body = json!({ "user_id": ada, "title": "Hello", "body": "...", "published": true });
        assert_eq!(env.client.post("/api/v1/posts", body).await.status, 201);

        let r = env.client.get("/api/v1/posts?with=author").await;
        assert_eq!(r.status, 200, "[{}] {}", env.backend, r.text);
        assert_eq!(r.body["data"][0]["author"]["display_name"], "Author", "[{}] {}", env.backend, r.text);
        assert_eq!(r.body["data"][0]["author"].get("email"), None, "the include uses the public view");
    })
    .await;
}
