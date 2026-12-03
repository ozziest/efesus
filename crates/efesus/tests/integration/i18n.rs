//! Languages: Accept-Language, Content-Language and translated validation messages. On both
//! backends.

use crate::common::schema::relations::POST_AUTHOR;
use crate::common::schema::{ddl, posts, users};
use crate::common::{TestDb, each_backend};
use efesus::prelude::*;
use efesus::rules::{email, required};
use efesus::testing::TestClient;
use serde_json::json;

fn app(t: &TestDb) -> TestClient {
    let rules = Rules::new().field(users::NAME, [required()]).field(users::EMAIL, [required(), email()]).message(
        users::EMAIL,
        "email",
        Messages::new().en("Use a real address.").tr("Gerçek bir adres girin."),
    );
    let version = Version::new("v1")
        .languages(["en", "tr", "de"], "en")
        .resource(
            Resource::new("users", &users::TABLE)
                .add(insert().fillable([users::EMAIL, users::NAME, users::AGE]).validate(rules).reject_unknown())
                .add(delete()),
        )
        .resource(
            Resource::new("posts", &posts::TABLE)
                .add(insert().fillable([posts::TITLE, posts::USER_ID]).check_references([POST_AUTHOR])),
        );
    App::new(AppConfig::default(), t.db.clone(), ()).version(version).build().expect("build").test_client()
}

fn content_language(r: &efesus::testing::TestResponse) -> Option<&str> {
    r.headers.get("content-language").and_then(|v| v.to_str().ok())
}

#[tokio::test]
async fn messages_follow_accept_language() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let bad = json!({ "email": "nope", "age": "old", "is_admin": true });

        let r = client.with_header("accept-language", "tr-TR, en;q=0.5").post("/api/v1/users", bad.clone()).await;
        assert_eq!(content_language(&r), Some("tr"), "[{}]", t.name);
        assert_eq!(r.body["errors"]["is_admin"][0], "is_admin alanı gönderilemez.");

        let r = client
            .with_header("accept-language", "tr")
            .post("/api/v1/users", json!({ "email": "nope", "age": "old" }))
            .await;
        assert_eq!(
            r.body["errors"],
            json!({
                "name": ["name alanı zorunludur."],
                "email": ["Gerçek bir adres girin."],
                "age": ["age bir tam sayı olmalıdır."],
            }),
            "[{}]",
            t.name
        );

        let r = client.with_header("accept-language", "de").post("/api/v1/users", json!({ "email": "a@b.co" })).await;
        assert_eq!(
            (content_language(&r), &r.body["errors"]["name"][0]),
            (Some("de"), &json!("Das Feld name ist erforderlich."))
        );

        let r = client
            .with_header("accept-language", "fr")
            .post("/api/v1/users", json!({ "email": "nope", "name": "Ada" }))
            .await;
        assert_eq!((content_language(&r), &r.body["errors"]["email"][0]), (Some("en"), &json!("Use a real address.")));

        let r = client
            .with_header("accept-language", "tr")
            .post("/api/v1/posts", json!({ "title": "x", "user_id": 9 }))
            .await;
        assert_eq!(r.body["errors"]["user_id"][0], "Geçersiz değer: user_id = 9", "[{}]", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn every_json_response_says_its_language() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let r = client.post("/api/v1/users", json!({ "email": "a@b.co", "name": "Ada" })).await;
        assert_eq!((r.status, content_language(&r)), (201, Some("en")), "[{}]", t.name);
        let r = client.delete("/api/v1/users/1").await;
        assert_eq!((r.status, content_language(&r)), (204, None), "[{}] no body, no language", t.name);
        t
    })
    .await;
}

#[tokio::test]
async fn build_rejects_languages_without_messages() {
    let errors = App::new(AppConfig::default(), Database::lazy_for_tests(), ())
        .version(Version::new("v1").languages(["en", "fr"], "en"))
        .version(Version::new("v2").languages(["en-GB"], "en"))
        .build()
        .err()
        .expect("build must fail");
    assert_eq!(errors.codes(), ["EFESUS-E060", "EFESUS-E060"], "{errors}");
    let text = errors.to_string();
    assert!(text.contains("languages: Efesus has no messages for `fr`."), "{text}");
    assert!(text.contains("languages: the default `en` is not in the supported list."), "{text}");
}
