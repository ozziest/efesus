//! OpenAPI 3.1 and the route list, generated from the builders. On both backends.

mod common;
#[path = "common/openapi_check.rs"]
mod openapi_check;

use common::schema::relations::{POST_AUTHOR, POST_COMMENTS};
use common::schema::{comments, ddl, posts, users};
use common::{TestDb, each_backend};
use efesus::RequestCtx;
use efesus::parents::Parent;
use efesus::prelude::*;
use efesus::rules::{between, email, min, required};
use efesus::testing::TestClient;
use serde_json::{Value, json};

async fn stats(_ctx: RequestCtx<()>) -> Result<Response, Halt> {
    Ok(Response::ok(json!({})))
}

fn users_resource() -> Resource<()> {
    Resource::new("users", &users::TABLE)
        .view(View::new(&users::TABLE).hide([users::EMAIL]))
        .add(
            insert()
                .fillable([users::EMAIL, users::NAME, users::AGE])
                .validate(
                    Rules::new()
                        .field(users::EMAIL, [required(), email()])
                        .field(users::NAME, [required(), min(3)])
                        .field(users::AGE, [between(18, 99)]),
                )
                .timestamps(users::CREATED_AT, users::UPDATED_AT),
        )
        .add(
            paginate()
                .sort_by([users::NAME])
                .per_page(PerPage { default: 10, min: 1, max: 50 })
                .fields([users::ID, users::NAME])
                .filter(Filters::new().column(users::AGE, Ops::COMPARE)),
        )
        .add(show())
        .add(patch().form(Form::new().fillable([users::NAME]).reject_unknown()))
        .add(route::get("/stats").handler(stats))
}

fn posts_resource() -> Resource<()> {
    Resource::new("posts", &posts::TABLE)
        .soft_delete(posts::DELETED_AT)
        .add(insert().fillable([posts::TITLE, posts::USER_ID]).check_references([POST_AUTHOR]))
        .add(paginate().include(Include::new(POST_AUTHOR, View::raw(&users::TABLE))))
        .add(
            show()
                .include(Include::new(POST_AUTHOR, View::new(&users::TABLE).hide([users::EMAIL])))
                .include(Include::new(POST_COMMENTS, View::raw(&comments::TABLE)).fields([comments::BODY])),
        )
        .add(delete())
}

fn comments_resource() -> Resource<()> {
    Resource::new("comments", &comments::TABLE)
        .under(Parent::new("posts", posts::ID).param("post_id").link(comments::POST_ID))
        .add(insert().fillable([comments::BODY]))
        .add(list_all())
}

fn app(t: &TestDb, docs: bool) -> TestClient {
    let version = Version::new("v1")
        .languages(["en", "tr"], "en")
        .resource(users_resource())
        .resource(posts_resource())
        .resource(comments_resource());
    let mut app = App::new(AppConfig::default(), t.db.clone(), ()).version(version);
    if docs {
        app = app
            .openapi("/openapi.json")
            .openapi_base(json!({
                "info": { "title": "Test API", "version": "1.2.3" },
                "components": { "schemas": { "Error": { "description": "mine" } } },
            }))
            .routes_endpoint("/routes");
    }
    app.build().expect("build").test_client()
}

/// Follows a `$ref` into `components/schemas`.
fn deref<'a>(doc: &'a Value, schema: &'a Value) -> &'a Value {
    match schema["$ref"].as_str().and_then(|r| r.strip_prefix("#/components/schemas/")) {
        Some(name) => &doc["components"]["schemas"][name],
        None => schema,
    }
}

fn ref_name(schema: &Value) -> &str {
    schema["$ref"].as_str().and_then(|r| r.strip_prefix("#/components/schemas/")).unwrap_or("")
}

fn param<'a>(op: &'a Value, name: &str) -> &'a Value {
    op["parameters"].as_array().and_then(|list| list.iter().find(|p| p["name"] == name)).unwrap_or(&Value::Null)
}

fn param_names(op: &Value) -> Vec<&str> {
    op["parameters"].as_array().into_iter().flatten().filter_map(|p| p["name"].as_str()).collect()
}

#[tokio::test]
async fn bodies_carry_types_rules_and_server_set_fields() {
    each_backend(ddl, |t| async move {
        let doc = app(&t, true).get("/openapi.json").await.body;
        assert_eq!((&doc["openapi"], &doc["info"]["title"]), (&json!("3.1.0"), &json!("Test API")), "[{}]", t.name);

        let insert = &doc["paths"]["/api/v1/users"]["post"];
        let content = &insert["requestBody"]["content"];
        assert_eq!(ref_name(&content["application/json"]["schema"]), "v1.users.insert.body");
        assert_eq!(content["multipart/form-data"], content["application/json"], "same fields in every body type");
        assert_eq!(content["application/x-www-form-urlencoded"], content["application/json"]);
        assert_eq!(insert["requestBody"]["required"], true, "required() rules make an empty body fail");

        let body = deref(&doc, &content["application/json"]["schema"]);
        assert_eq!(body["required"], json!(["email", "name"]));
        assert_eq!(
            body["properties"]["name"],
            json!({ "type": "string", "maxLength": 50, "minLength": 3, "description": "Rules: required, min(3)." })
        );
        assert_eq!(
            body["properties"]["age"],
            json!({ "type": ["integer", "null"], "format": "int32", "minimum": 18, "maximum": 99, "description": "Rules: between(18, 99)." })
        );
        assert_eq!(body["properties"]["email"]["format"], "email");
        assert!(body.get("additionalProperties").is_none(), "unknown keys are dropped, not refused: {body}");
        assert!(insert["description"].as_str().is_some_and(|d| d.contains("`created_at` and `updated_at` are set")));

        let patch = &doc["paths"]["/api/v1/users/{id}"]["patch"];
        let patch_body = deref(&doc, &patch["requestBody"]["content"]["application/json"]["schema"]);
        assert!(patch_body.get("required").is_none(), "patch merges with the stored row");
        assert_eq!(patch_body["additionalProperties"], false, "reject_unknown");
        assert_eq!(patch["requestBody"]["required"], false);

        let posts_insert = &doc["paths"]["/api/v1/posts"]["post"];
        let posts_body = deref(&doc, &posts_insert["requestBody"]["content"]["application/json"]["schema"]);
        assert_eq!(posts_body["properties"]["user_id"]["description"], "When set, must be an existing `users.id`.");

        let nested = &doc["paths"]["/api/v1/posts/{post_id}/comments"]["post"];
        let text = nested["description"].as_str().unwrap_or("");
        assert!(text.contains("Nested under `posts/{post_id}`") && text.contains("`post_id` is taken from `{post_id}`"), "{text}");
        assert_eq!(param(nested, "post_id")["schema"], json!({ "type": "integer", "format": "int64" }));
        assert!(nested["responses"].get("404").is_some(), "a missing parent is a 404");
        for status in ["400", "413", "500"] {
            assert!(insert["responses"].get(status).is_some(), "[{}] {status}", t.name);
        }
        t
    })
    .await;
}

#[tokio::test]
async fn responses_and_query_parameters_say_exactly_what_is_allowed() {
    each_backend(ddl, |t| async move {
        let doc = app(&t, true).get("/openapi.json").await.body;

        let created = &doc["paths"]["/api/v1/users"]["post"]["responses"]["201"];
        let row = &created["content"]["application/json"]["schema"];
        assert_eq!(ref_name(row), "users.without_email", "[{}]", t.name);
        let row = deref(&doc, row);
        assert_eq!(row["required"], json!(["id", "name", "age", "created_at", "updated_at"]));
        assert_eq!(row["additionalProperties"], false);
        assert!(created["headers"].get("Content-Language").is_some());

        let list = &doc["paths"]["/api/v1/users"]["get"];
        assert_eq!(param_names(list), ["Accept-Language", "page", "per_page", "fields", "sort", "q"]);
        assert_eq!(
            param(list, "per_page")["schema"],
            json!({ "type": "integer", "minimum": 1, "maximum": 50, "default": 10 })
        );
        let fields = param(list, "fields");
        assert_eq!(fields["schema"]["items"]["enum"], json!(["id", "name", "*"]));
        assert_eq!((&fields["style"], &fields["explode"]), (&json!("form"), &json!(false)));
        assert_eq!(param(list, "sort")["schema"]["items"]["enum"], json!(["name", "-name", "+name"]));
        let q = deref(&doc, &param(list, "q")["content"]["application/json"]["schema"]);
        let keys = &q["oneOf"][0]["patternProperties"];
        assert_eq!(keys["^(\\$(or|and)\\.)?age\\.\\$gt$"], json!({ "type": "integer", "format": "int32" }));
        assert_eq!(q["oneOf"][1]["items"]["$ref"], "#/components/schemas/v1.users.paginate.filter", "groups nest");
        let page = &list["responses"]["200"]["content"]["application/json"]["schema"];
        assert_eq!(ref_name(&page["properties"]["data"]["items"]), "users.without_email.partial", "?fields= picks");
        assert!(deref(&doc, &page["properties"]["data"]["items"]).get("required").is_none());
        assert_eq!(ref_name(&page["properties"]["pagination"]), "Pagination");

        let show = &doc["paths"]["/api/v1/users/{id}"]["get"];
        assert_eq!(show["summary"], "Get a users item");
        assert_eq!(param(show, "id")["schema"], json!({ "type": "integer", "format": "int64" }));

        let posts_list = &doc["paths"]["/api/v1/posts"]["get"];
        assert_eq!(param(posts_list, "with")["schema"]["items"]["enum"], json!(["author"]));
        assert!(posts_list["description"].as_str().is_some_and(|d| d.contains("Soft-deleted items are left out.")));
        let post = &doc["paths"]["/api/v1/posts/{id}"]["get"];
        let with = param(post, "with");
        assert_eq!(with["schema"]["type"], "string", "fields in braces: not a plain list");
        assert!(with["description"].as_str().is_some_and(|d| d.contains("comments (fields: body)")), "{with}");
        let shown = deref(&doc, &post["responses"]["200"]["content"]["application/json"]["schema"]);
        assert_eq!(ref_name(&shown["properties"]["author"]["anyOf"][0]), "users.without_email");
        assert_eq!(shown["properties"]["author"]["anyOf"][1], json!({ "type": "null" }));
        assert_eq!(ref_name(&shown["properties"]["comments"]["items"]), "comments.partial");

        let delete = &doc["paths"]["/api/v1/posts/{id}"]["delete"];
        assert_eq!(delete["summary"], "Soft delete a posts item");
        assert_eq!(delete["responses"]["204"]["description"], "Deleted. No body.");

        let custom = &doc["paths"]["/api/v1/users/stats"]["get"];
        assert_eq!(custom["summary"], "Custom endpoint (openapi::stats)");

        let schemas = &doc["components"]["schemas"];
        assert_eq!(schemas["Error"], json!({ "description": "mine" }), "the base's names are kept");
        assert_eq!(schemas["Error_2"]["required"], json!(["error"]));
        assert!(schemas.get("ValidationErrors").is_some());

        let mut ids: Vec<&str> = doc["paths"]
            .as_object()
            .into_iter()
            .flat_map(|p| p.values())
            .flat_map(|ops| ops.as_object().into_iter().flat_map(|o| o.values()))
            .filter_map(|op| op["operationId"].as_str())
            .collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "operation ids are unique");
        t
    })
    .await;
}

#[tokio::test]
async fn the_route_list_and_nothing_unless_asked() {
    each_backend(ddl, |t| async move {
        let client = app(&t, true);
        let routes = client.get("/routes").await.body;
        assert!(routes.as_array().is_some_and(|r| r.contains(&json!("GET /api/v1/users"))), "{routes}");
        assert!(routes.as_array().is_some_and(|r| r.contains(&json!("GET /openapi.json"))));

        let client = app(&t, false);
        assert_eq!(client.get("/openapi.json").await.status, 404, "[{}]", t.name);
        assert_eq!(client.get("/routes").await.status, 404);
        t
    })
    .await;
}

#[tokio::test]
async fn the_document_is_valid_openapi_3_1() {
    each_backend(ddl, |t| async move {
        let doc = app(&t, true).get("/openapi.json").await.body;
        let errors = openapi_check::openapi_errors(&doc);
        assert!(errors.is_empty(), "[{}] {errors:#?}", t.name);

        let mut broken = doc.clone();
        broken["paths"]["/api/v1/users"]["get"]["responses"]["200"] = json!({ "content": {} });
        assert!(
            !openapi_check::openapi_errors(&broken).is_empty(),
            "the check can fail: a response needs a description"
        );
        t
    })
    .await;
}

/// A body is valid by the document exactly when the server takes it (the reference check,
/// which needs the database, aside).
#[tokio::test]
async fn bodies_the_document_allows_are_the_bodies_the_server_takes() {
    each_backend(ddl, |t| async move {
        let client = app(&t, true);
        let doc = client.get("/openapi.json").await.body;
        let email = "ada@example.com";
        let cases = [
            ("POST", "/api/v1/users", "/api/v1/users", json!({ "email": email, "name": "Ada", "age": 30 })),
            ("POST", "/api/v1/users", "/api/v1/users", json!({ "email": email, "name": "Ada", "age": null })),
            ("POST", "/api/v1/users", "/api/v1/users", json!({ "email": email, "name": "Ada", "is_admin": true })),
            ("POST", "/api/v1/users", "/api/v1/users", json!({ "email": "nope", "name": "Ada" })),
            ("POST", "/api/v1/users", "/api/v1/users", json!({ "email": email, "name": "Al" })),
            ("POST", "/api/v1/users", "/api/v1/users", json!({ "email": email, "name": "Ada", "age": 12 })),
            ("POST", "/api/v1/users", "/api/v1/users", json!({ "email": email, "name": "Ada", "age": 30.5 })),
            ("POST", "/api/v1/users", "/api/v1/users", json!({ "email": email, "name": "x".repeat(51) })),
            ("POST", "/api/v1/users", "/api/v1/users", json!({ "email": email })),
            ("POST", "/api/v1/users", "/api/v1/users", json!({})),
            ("PATCH", "/api/v1/users/{id}", "/api/v1/users/1", json!({ "name": "Bob" })),
            ("PATCH", "/api/v1/users/{id}", "/api/v1/users/1", json!({ "name": "Bob", "age": 3 })),
            ("PATCH", "/api/v1/users/{id}", "/api/v1/users/1", json!({ "name": null })),
            ("POST", "/api/v1/posts", "/api/v1/posts", json!({ "title": "Hello", "user_id": 1 })),
            ("POST", "/api/v1/posts", "/api/v1/posts", json!({ "title": "Hello", "user_id": "1" })),
            ("POST", "/api/v1/posts", "/api/v1/posts", json!({ "title": null })),
        ];
        for (method, template, path, body) in cases {
            let misfits = openapi_check::misfits(&doc, openapi_check::body_schema(&doc, method, template), &body);
            let r = call(&client, method, path, Some(body.clone())).await;
            assert_eq!(
                misfits.is_empty(),
                r.status < 400,
                "[{}] {method} {path} {body}: document says {misfits:?}, server says {} {}",
                t.name,
                r.status,
                r.text
            );
            check_response(&doc, method, template, r.status, &r.body, t.name);
        }
        t
    })
    .await;
}

/// A query parameter is valid by the document exactly when the server takes it.
#[tokio::test]
async fn parameters_the_document_allows_are_the_parameters_the_server_takes() {
    each_backend(ddl, |t| async move {
        let client = app(&t, true);
        let doc = client.get("/openapi.json").await.body;
        client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada", "age": 30 })).await;
        client.post("/api/v1/posts", json!({ "title": "Hi", "user_id": 1 })).await;
        let cases = [
            ("/api/v1/users", "sort", "name"),
            ("/api/v1/users", "sort", "-name"),
            ("/api/v1/users", "sort", "age"),
            ("/api/v1/users", "sort", "name,-name"),
            ("/api/v1/users", "sort", "+name"),
            ("/api/v1/users", "fields", "id,name"),
            ("/api/v1/users", "fields", "email"),
            ("/api/v1/users", "fields", "*"),
            ("/api/v1/users", "fields", "id,*"),
            ("/api/v1/users", "per_page", "50"),
            ("/api/v1/users", "per_page", "51"),
            ("/api/v1/users", "per_page", "0"),
            ("/api/v1/users", "q", r#"{"age.$gt":18}"#),
            ("/api/v1/users", "q", r#"[{"age":30},{"$or.age.$lt":20}]"#),
            ("/api/v1/users", "q", r#"{"age.$like":"3*"}"#),
            ("/api/v1/users", "q", r#"{"name":"Ada"}"#),
            ("/api/v1/users", "q", r#"{"age":"30"}"#),
            ("/api/v1/users", "q", r#"{"age":null}"#),
            ("/api/v1/users", "trashed", "true"),
            ("/api/v1/posts", "with", "author"),
            ("/api/v1/posts", "with", "comments"),
            ("/api/v1/posts", "with", "author,author"),
            ("/api/v1/posts/{id}", "with", "comments{body}"),
            ("/api/v1/posts/{id}", "with", "comments{id}"),
            ("/api/v1/posts/{id}", "with", "author, comments{ body }"),
            ("/api/v1/posts/{id}", "with", "comments{body|nope}"),
            ("/api/v1/posts/{id}", "with", "author{name}"),
            ("/api/v1/posts/{id}", "with", "comments{body"),
        ];
        for (path, name, raw) in cases {
            let fits = openapi_check::param_fits(&doc, "GET", path, name, raw);
            let query: String = url_encode(raw);
            let r = client.get(&format!("{}?{name}={query}", path.replace("{id}", "1"))).await;
            assert_eq!(fits, r.status < 400, "[{}] {path}?{name}={raw}: server says {} {}", t.name, r.status, r.text);
            check_response(&doc, "GET", path, r.status, &r.body, t.name);
        }
        t
    })
    .await;
}

/// Every response the server sends is documented, and fits its schema.
#[tokio::test]
async fn responses_fit_the_document() {
    each_backend(ddl, |t| async move {
        let client = app(&t, true);
        let doc = client.get("/openapi.json").await.body;
        let r = client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada" })).await;
        check_response(&doc, "POST", "/api/v1/users", r.status, &r.body, t.name);
        let calls = [
            ("GET", "/api/v1/users", "/api/v1/users"),
            ("GET", "/api/v1/users/{id}", "/api/v1/users/1"),
            ("GET", "/api/v1/users/{id}", "/api/v1/users/999"),
            ("GET", "/api/v1/users/{id}", "/api/v1/users/abc"),
            ("POST", "/api/v1/posts", "/api/v1/posts"),
            ("GET", "/api/v1/posts/{id}", "/api/v1/posts/1?with=author,comments{body}"),
            ("GET", "/api/v1/posts", "/api/v1/posts?with=author"),
            ("POST", "/api/v1/posts/{post_id}/comments", "/api/v1/posts/1/comments"),
            ("POST", "/api/v1/posts/{post_id}/comments", "/api/v1/posts/999/comments"),
            ("GET", "/api/v1/posts/{post_id}/comments/all", "/api/v1/posts/1/comments/all"),
            ("DELETE", "/api/v1/posts/{id}", "/api/v1/posts/1"),
            ("GET", "/api/v1/posts/{id}", "/api/v1/posts/1"),
        ];
        for (method, template, path) in calls {
            let body = match (method, template) {
                ("POST", "/api/v1/posts") => Some(json!({ "title": "Hi", "user_id": 1 })),
                ("POST", _) => Some(json!({ "body": "Nice" })),
                _ => None,
            };
            let r = call(&client, method, path, body).await;
            check_response(&doc, method, template, r.status, &r.body, t.name);
        }
        t
    })
    .await;
}

fn check_response(doc: &Value, method: &str, template: &str, status: u16, body: &Value, backend: &str) {
    let schema = openapi_check::response_schema(doc, method, template, status)
        .unwrap_or_else(|| panic!("[{backend}] {method} {template}: status {status} is not documented ({body})"));
    if schema.is_null() {
        return; // no body (204)
    }
    let misfits = openapi_check::misfits(doc, schema, body);
    assert!(misfits.is_empty(), "[{backend}] {method} {template} {status}: {misfits:?}\n{body}");
}

async fn call(client: &TestClient, method: &str, path: &str, body: Option<Value>) -> efesus::testing::TestResponse {
    let body = body.map(|b| b.to_string()).unwrap_or_default();
    let method = efesus::http::Method::from_bytes(method.as_bytes()).unwrap_or(efesus::http::Method::GET);
    client.send_raw(method, path, body).await
}

fn url_encode(raw: &str) -> String {
    raw.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b',' => (b as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}
