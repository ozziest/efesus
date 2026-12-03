//! `App::layer`: tower layers around the whole app. On both backends.

use crate::common::each_backend;
use crate::common::schema::{ddl, users};
use axum::http::HeaderValue;
use axum::response::Response as AxumResponse;
use efesus::prelude::*;

async fn outer(mut response: AxumResponse) -> AxumResponse {
    let seen = response.headers().get("x-order").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    response
        .headers_mut()
        .insert("x-order", HeaderValue::from_str(&format!("{seen}outer")).unwrap_or(HeaderValue::from_static("?")));
    response
}

async fn inner(mut response: AxumResponse) -> AxumResponse {
    response.headers_mut().insert("x-order", HeaderValue::from_static("inner,"));
    response
}

#[tokio::test]
async fn layers_wrap_every_request() {
    each_backend(ddl, |t| async move {
        let client = App::new(AppConfig::default(), t.db.clone(), ())
            .version(Version::new("v1").resource(Resource::new("users", &users::TABLE).add(paginate())))
            .layer(axum::middleware::map_response(inner))
            .layer(axum::middleware::map_response(outer)) // added last: wraps the one before
            .build()
            .expect("build")
            .test_client();

        let r = client.get("/api/v1/users").await;
        assert_eq!(r.status, 200, "[{}]", t.name);
        assert_eq!(r.headers.get("x-order").and_then(|v| v.to_str().ok()), Some("inner,outer"));
        let missing = client.get("/nope").await;
        assert_eq!(missing.status, 404);
        assert_eq!(missing.headers.get("x-order").and_then(|v| v.to_str().ok()), Some("inner,outer"), "404s too");
        t
    })
    .await;
}
