//! `App::build()` reports every configuration problem at once, before the server starts.

mod common;

use common::schema::{posts, users};
use rex::prelude::*;
use rex::rules::required;

#[tokio::test]
async fn reports_all_problems_at_once() {
    let users_resource = Resource::new("users", &users::TABLE)
        .add(
            insert()
                .fillable([users::EMAIL, posts::TITLE]) // REX-E010
                .validate(Rules::new().field(users::NAME, [required()])) // REX-E011
                .timestamps(users::NAME, users::UPDATED_AT),
        ) // REX-E016
        .add(update().fillable([users::NAME]).touch(posts::TITLE)) // REX-E010
        .add(patch().fillable([users::NAME]).validate(Rules::new().field(users::AGE, [required()]))) // REX-E011
        .add(show())
        .add(show()); // REX-E030
    let result = App::new(AppConfig::default(), Database::lazy_for_tests(), ())
        .version(Version::new("v1").resource(users_resource))
        .version(Version::new("v1")) // REX-E002
        .version(Version::new("v 2").resource(Resource::new("a/b", &posts::TABLE))) // REX-E001, REX-E003
        .build();

    let errors = result.err().expect("build must fail");
    let mut codes = errors.codes();
    codes.sort_unstable();
    assert_eq!(
        codes,
        ["REX-E001", "REX-E002", "REX-E003", "REX-E010", "REX-E010", "REX-E011", "REX-E011", "REX-E016", "REX-E030"]
    );

    let text = errors.to_string();
    assert!(text.contains("error[REX-E010] v1 · users · insert"), "{text}");
    assert!(text.contains("fillable: posts.title does not belong to table users."), "{text}");
    assert!(text.contains("fix: add name to .fillable([..]) or remove its rule."), "{text}");
    assert!(text.contains("duplicate route: GET /api/v1/users/{id}"), "{text}");
}

#[tokio::test]
async fn a_valid_app_builds_and_lists_routes() {
    let app = App::new(AppConfig { prefix: String::new(), ..AppConfig::default() }, Database::lazy_for_tests(), ())
        .version(Version::new("v1").resource(
            Resource::new("users", &users::TABLE).id_param("user_id").add(paginate()).add(show()).add(delete()),
        ))
        .build()
        .expect("build");
    let routes: Vec<String> = app.routes().iter().map(|r| format!("{} {}", r.method, r.path)).collect();
    assert_eq!(routes, ["GET /v1/users", "GET /v1/users/{user_id}", "DELETE /v1/users/{user_id}"]);
}
