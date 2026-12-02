//! The OpenAPI document of the golden app: valid OpenAPI 3.1, and equal to `openapi.json`, so a
//! change to it shows up in review as a diff of that file.
//!
//! After an intended change: `REX_UPDATE_SNAPSHOT=1 cargo test -p golden --test openapi`.

mod common;
#[path = "../../crates/rex/tests/common/openapi_check.rs"]
mod openapi_check;

use common::each_backend;
use serde_json::Value;

const SNAPSHOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/openapi.json");

#[tokio::test]
async fn the_document_is_valid_and_matches_the_snapshot() {
    each_backend(|env| async move {
        let doc = env.client.get("/openapi.json").await.body;
        let errors = openapi_check::openapi_errors(&doc);
        assert!(errors.is_empty(), "[{}] {errors:#?}", env.backend);

        let pretty = serde_json::to_string_pretty(&doc).unwrap_or_default() + "\n";
        if std::env::var("REX_UPDATE_SNAPSHOT").is_ok_and(|v| v == "1") {
            std::fs::write(SNAPSHOT, &pretty).unwrap_or_else(|e| panic!("cannot write {SNAPSHOT}: {e}"));
        }
        let stored: Value = std::fs::read_to_string(SNAPSHOT)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| panic!("{SNAPSHOT} is missing; create it with REX_UPDATE_SNAPSHOT=1"));
        assert!(
            stored == doc,
            "[{}] the document changed. If that is intended: REX_UPDATE_SNAPSHOT=1 cargo test -p golden --test openapi, then review the diff of golden/openapi.json",
            env.backend
        );
    })
    .await;
}

#[tokio::test]
async fn the_docs_page_shows_the_document() {
    each_backend(|env| async move {
        let r = env.client.get("/docs").await;
        assert_eq!(r.status, 200, "[{}]", env.backend);
        assert!(r.text.contains("data-openapi=\"/openapi.json\"") && r.text.contains("<title>Golden blog API</title>"));
    })
    .await;
}
