//! OpenAPI 3.1 and the route list, generated from the builders. On both backends.

mod common;

use common::schema::{ddl, users};
use common::{TestDb, each_backend};
use rex::RequestCtx;
use rex::prelude::*;
use rex::rules::{email, required};
use rex::testing::TestClient;
use serde_json::json;

async fn stats(_ctx: RequestCtx<()>) -> Result<Response, Halt> {
    Ok(Response::ok(json!({})))
}

fn app(t: &TestDb, docs: bool) -> TestClient {
    let resource = Resource::new("users", &users::TABLE)
        .view(View::new(&users::TABLE).hide([users::EMAIL]))
        .add(
            insert()
                .fillable([users::EMAIL, users::NAME, users::AGE])
                .validate(Rules::new().field(users::EMAIL, [required(), email()]).field(users::NAME, [required()])),
        )
        .add(paginate().sort_by([users::NAME]))
        .add(show())
        .add(patch().fillable([users::NAME]))
        .add(route::get("/stats").handler(stats));
    let mut app = App::new(AppConfig::default(), t.db.clone(), ()).version(Version::new("v1").resource(resource));
    if docs {
        app = app
            .openapi("/openapi.json")
            .openapi_base(json!({ "info": { "title": "Test API", "version": "1.2.3" } }))
            .routes_endpoint("/routes");
    }
    app.build().expect("build").test_client()
}

#[tokio::test]
async fn the_document_describes_what_the_builders_say() {
    each_backend(ddl, |t| async move {
        let client = app(&t, true);
        let doc = client.get("/openapi.json").await.body;
        assert_eq!((&doc["openapi"], &doc["info"]["title"]), (&json!("3.1.0"), &json!("Test API")), "[{}]", t.name);

        let insert = &doc["paths"]["/api/v1/users"]["post"];
        let body = &insert["requestBody"]["content"]["application/json"]["schema"];
        assert_eq!(body["required"], json!(["email", "name"]));
        assert_eq!(body["properties"]["name"], json!({ "type": "string", "maxLength": 50 }));
        assert_eq!(body["properties"]["age"], json!({ "type": ["integer", "null"], "format": "int32" }));
        assert_eq!(body["additionalProperties"], json!(false), "only fillable keys");
        let created = &insert["responses"]["201"]["content"]["application/json"]["schema"];
        assert!(created["properties"].get("email").is_none(), "the view hides email: {created}");
        assert!(created["properties"].get("id").is_some());

        let list = &doc["paths"]["/api/v1/users"]["get"];
        let params: Vec<&str> =
            list["parameters"].as_array().into_iter().flatten().filter_map(|p| p["name"].as_str()).collect();
        assert_eq!(params, ["page", "sort"], "only opened features");
        let patch_body =
            &doc["paths"]["/api/v1/users/{id}"]["patch"]["requestBody"]["content"]["application/json"]["schema"];
        assert!(patch_body.get("required").is_none(), "patch merges with the stored row");
        assert_eq!(doc["paths"]["/api/v1/users/{id}"]["get"]["parameters"][0]["name"], "id");
        let custom = &doc["paths"]["/api/v1/users/stats"]["get"];
        assert_eq!(custom["summary"], "Custom endpoint (openapi::stats)");

        let routes = client.get("/routes").await.body;
        assert!(routes.as_array().is_some_and(|r| r.contains(&json!("GET /api/v1/users"))), "{routes}");
        assert!(routes.as_array().is_some_and(|r| r.contains(&json!("GET /openapi.json"))));
        t
    })
    .await;
}

#[tokio::test]
async fn nothing_is_served_unless_asked() {
    each_backend(ddl, |t| async move {
        let client = app(&t, false);
        assert_eq!(client.get("/openapi.json").await.status, 404, "[{}]", t.name);
        assert_eq!(client.get("/routes").await.status, 404);
        t
    })
    .await;
}
