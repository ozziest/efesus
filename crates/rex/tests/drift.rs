//! A database that does not match the generated schema is an error, never silently wrong JSON.

mod common;

use common::each_backend;
use common::schema::users;
use rex::prelude::*;
use rex::testing::TestClient;

/// `age` is declared as text in the database, but the generated schema says Integer.
fn drifted_ddl(backend: &str) -> String {
    let (id, ts) = if backend == "postgres" {
        ("BIGSERIAL PRIMARY KEY", "TIMESTAMPTZ")
    } else {
        ("INTEGER PRIMARY KEY", "TIMESTAMP")
    };
    format!(
        "CREATE TABLE users (id {id}, email VARCHAR(255) NOT NULL, name VARCHAR(50) NOT NULL, age TEXT, created_at {ts}, updated_at {ts});
         INSERT INTO users (email, name, age) VALUES ('a@b.co', 'Ada', 'thirty')"
    )
}

#[tokio::test]
async fn type_drift_is_a_500() {
    each_backend(drifted_ddl, |t| async move {
        let app = App::new(AppConfig::default(), t.db.clone(), ())
            .version(Version::new("v1").resource(Resource::new("users", &users::TABLE).add(show())))
            .build()
            .expect("build");
        let r = TestClient::new(&app).get("/api/v1/users/1").await;
        assert_eq!((r.status, r.body["error"].as_str()), (500, Some("Internal server error")), "[{}]", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn drift_message_names_the_fix() {
    each_backend(drifted_ddl, |t| async move {
        let err = Db::new(t.db.clone())
            .first(&SelectQuery::new(&users::TABLE))
            .await
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(err.contains("schema drift: users.age is Integer in the generated schema"), "[{}] {err}", t.name);
        assert!(err.contains("fix: run `rex schema pull`"), "{err}");
        t
    })
    .await;
}
