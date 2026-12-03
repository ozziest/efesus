//! The extra validation rules over HTTP, and their build check. On both backends.

use crate::common::schema::{ddl, posts, users};
use crate::common::{TestDb, each_backend};
use efesus::prelude::*;
use efesus::rules::{alpha_dash, different, not_in, regex, required};
use efesus::testing::TestClient;
use serde_json::json;

fn app(t: &TestDb) -> TestClient {
    let rules = Rules::new()
        .field(users::NAME, [required(), alpha_dash(), not_in(["admin", "root"]), different(users::EMAIL)])
        .field(users::EMAIL, [required(), regex(r"^[^@\s]+@example\.com$")]);
    App::new(AppConfig::default(), t.db.clone(), ())
        .version(Version::new("v1").languages(["en", "tr"], "en").resource(
            Resource::new("users", &users::TABLE).add(insert().fillable([users::EMAIL, users::NAME]).validate(rules)),
        ))
        .build()
        .expect("build")
        .test_client()
}

#[tokio::test]
async fn extra_rules_run_with_the_others() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let r = client.post("/api/v1/users", json!({ "email": "ada@other.io", "name": "root user" })).await;
        assert_eq!(
            r.body["errors"],
            json!({
                "name": ["The name field may only contain letters, numbers, dashes and underscores."],
                "email": ["The email format is invalid."],
            }),
            "[{}]",
            t.name
        );
        let r = client
            .with_header("accept-language", "tr")
            .post("/api/v1/users", json!({ "email": "a@example.com", "name": "root" }))
            .await;
        assert_eq!(r.body["errors"]["name"], json!(["Seçilen name geçersiz."]), "[{}]", t.name);
        let r = client.post("/api/v1/users", json!({ "email": "ada_1@example.com", "name": "ada_1" })).await;
        assert_eq!(r.status, 201, "[{}] {}", t.name, r.text);
        t
    })
    .await;
}

#[tokio::test]
async fn a_broken_rule_stops_the_build() {
    let errors = App::new(AppConfig::default(), Database::lazy_for_tests(), ())
        .version(
            Version::new("v1").resource(
                Resource::new("users", &users::TABLE).add(
                    insert()
                        .fillable([users::NAME])
                        .validate(Rules::new().field(users::NAME, [regex("(unclosed"), different(posts::TITLE)])),
                ),
            ),
        )
        .build()
        .err()
        .expect("build must fail");
    let mut codes = errors.codes();
    codes.sort_unstable();
    assert_eq!(codes, ["EFESUS-E004", "EFESUS-E010"], "{errors}");
    assert!(errors.to_string().contains("cannot work: the pattern does not compile"), "{errors}");
}
