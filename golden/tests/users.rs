mod common;

use common::{each_backend, eventually};
use efesus::serde_json::json;

#[tokio::test]
async fn sign_up_normalizes_and_sends_welcome_mail() {
    each_backend(|env| async move {
        let r = env.client.post("/api/v1/users", json!({ "email": "Ada@Example.COM", "name": "Ada", "age": 36 })).await;
        assert_eq!(r.status, 201, "[{}] {}", env.backend, r.text);
        assert_eq!(r.body["email"], "ada@example.com");
        eventually("welcome mail", || env.mailer.sent() == ["ada@example.com"]).await;

        let again = env.client.post("/api/v1/users", json!({ "email": "ada@EXAMPLE.com", "name": "Ada 2" })).await;
        assert_eq!((again.status, again.body["error"].as_str()), (400, Some("The email is already in use.")));
        assert_eq!(env.mailer.sent().len(), 1, "a failed sign-up sends no mail");
    })
    .await;
}

#[tokio::test]
async fn validation() {
    each_backend(|env| async move {
        let r = env.client.post("/api/v1/users", json!({ "email": "not-an-email", "name": "A", "age": 7 })).await;
        assert_eq!(r.status, 400);
        assert_eq!(
            r.body["errors"],
            json!({
                "name": ["The name must be at least 2 characters."],
                "age": ["The age field must be between 13 and 130."],
                "email": ["The email format is invalid."],
            }),
            "[{}]",
            env.backend
        );
    })
    .await;
}

#[tokio::test]
async fn update_cannot_change_email_and_touches_updated_at() {
    each_backend(|env| async move {
        let created = env.client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada" })).await;
        let id = created.body["id"].as_i64().unwrap_or_default();
        let r = env.client.put(&format!("/api/v1/users/{id}"), json!({ "name": "Ada L.", "email": "x@y.zz" })).await;
        assert_eq!(r.status, 200, "{}", r.text);
        assert_eq!((r.body["name"].as_str(), r.body["email"].as_str()), (Some("Ada L."), Some("a@b.co")));
        assert!(r.body["updated_at"].as_str() >= created.body["updated_at"].as_str());
    })
    .await;
}

#[tokio::test]
async fn a_user_with_posts_cannot_be_deleted() {
    each_backend(|env| async move {
        let user = env.client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada" })).await.body["id"]
            .as_i64()
            .unwrap_or_default();
        let post =
            env.client.post("/api/v1/posts", json!({ "user_id": user, "title": "Hello", "body": "First" })).await;
        assert_eq!(post.status, 201, "{}", post.text);

        let r = env.admin.delete(&format!("/api/v1/users/{user}")).await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (409, Some("The user still has 1 post(s).")),
            "[{}]",
            env.backend
        );

        // A soft-deleted post still references the user, so it still blocks the delete.
        let post_id = post.body["id"].as_i64().unwrap_or_default();
        assert_eq!(env.admin.delete(&format!("/api/v1/posts/{post_id}")).await.status, 204);
        assert_eq!(env.admin.delete(&format!("/api/v1/users/{user}")).await.status, 409, "[{}]", env.backend);

        assert_eq!(env.admin.delete(&format!("/api/v1/posts/{post_id}/force")).await.status, 204);
        assert_eq!(env.admin.delete(&format!("/api/v1/users/{user}")).await.status, 204);
        assert_eq!(env.client.get(&format!("/api/v1/users/{user}")).await.status, 404);
    })
    .await;
}

#[tokio::test]
async fn deleting_needs_the_admin_token() {
    each_backend(|env| async move {
        let user = env.client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada" })).await.body["id"]
            .as_i64()
            .unwrap_or_default();
        let path = format!("/api/v1/users/{user}");

        let r = env.client.delete(&path).await;
        assert_eq!((r.status, r.body["error"].as_str()), (401, Some("Unauthorized")), "[{}]", env.backend);
        let wrong = env.client.with_header("authorization", "Bearer test-admin-tokeX");
        assert_eq!(wrong.delete(&path).await.status, 401, "[{}]", env.backend);
        assert_eq!(env.client.get(&path).await.status, 200, "[{}] still there", env.backend);

        assert_eq!(env.admin.delete(&path).await.status, 204, "[{}]", env.backend);
    })
    .await;
}

#[tokio::test]
async fn patch_changes_only_what_was_sent() {
    each_backend(|env| async move {
        let created = env.client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada", "age": 36 })).await;
        let id = created.body["id"].as_i64().unwrap_or_default();

        // `name` is required, but PATCH validates the stored row + the sent fields.
        let r = env.client.patch(&format!("/api/v1/users/{id}"), json!({ "age": 37 })).await;
        assert_eq!(r.status, 200, "[{}] {}", env.backend, r.text);
        assert_eq!((r.body["name"].as_str(), r.body["age"].as_i64()), (Some("Ada"), Some(37)));

        let r = env.client.patch(&format!("/api/v1/users/{id}"), json!({ "age": 7 })).await;
        assert_eq!(r.body["errors"]["age"][0], "The age field must be between 13 and 130.", "[{}]", env.backend);
    })
    .await;
}

#[tokio::test]
async fn the_user_list_hides_emails() {
    each_backend(|env| async move {
        env.client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada", "age": 36 })).await;
        let list = env.client.get("/api/v1/users").await;
        let first = &list.body["data"][0];
        assert_eq!(first.get("email"), None, "[{}] {}", env.backend, list.text);
        assert_eq!(first["display_name"], "Ada (36)");
    })
    .await;
}

#[tokio::test]
async fn health_is_a_custom_route() {
    each_backend(|env| async move {
        let r = env.client.get("/health").await;
        assert_eq!((r.status, &r.body), (200, &json!({ "status": "ok" })), "[{}]", env.backend);
    })
    .await;
}

#[tokio::test]
async fn validation_speaks_the_clients_language() {
    each_backend(|env| async move {
        let tr = env.client.with_header("accept-language", "tr-TR,tr;q=0.9,en;q=0.8");
        let r = tr.post("/api/v1/users", json!({ "email": "a@b.co", "name": "A" })).await;
        assert_eq!(r.headers.get("content-language").and_then(|v| v.to_str().ok()), Some("tr"));
        assert_eq!(r.body["errors"]["name"], json!(["name en az 2 karakter olmalıdır."]), "[{}]", env.backend);
    })
    .await;
}

#[tokio::test]
async fn the_openapi_document_lists_the_api() {
    each_backend(|env| async move {
        let doc = env.client.get("/openapi.json").await.body;
        assert_eq!(doc["info"]["title"], "Golden blog API", "[{}]", env.backend);
        let list = &doc["paths"]["/api/v1/users"]["get"]["responses"]["200"]["content"]["application/json"]["schema"];
        assert!(list["properties"]["data"]["items"]["properties"].get("email").is_none(), "the list view hides email");
    })
    .await;
}
