//! The committed `src/schema` must be exactly what `efesus schema pull` generates from the
//! migrated database, on both backends.

mod common;

use common::each_backend;

#[tokio::test]
async fn generated_schema_matches_both_backends() {
    each_backend(|env| async move {
        let found =
            efesus_cli::introspect::read(&env.url, &["_sqlx_migrations".to_string()]).await.expect("introspect");
        assert!(found.problems.is_empty(), "{:?}", found.problems);
        for (name, content) in efesus_cli::codegen::generate(&found.tables).expect("codegen") {
            let committed = std::fs::read_to_string(format!("{}/src/schema/{name}", env!("CARGO_MANIFEST_DIR")))
                .unwrap_or_default();
            assert_eq!(
                committed, content,
                "[{}] src/schema/{name} is out of date: run `efesus schema pull`",
                env.backend
            );
        }
    })
    .await;
}
