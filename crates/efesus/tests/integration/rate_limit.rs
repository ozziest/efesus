//! `RateLimit` in a middleware. On both backends.

use std::time::Duration;

use crate::common::schema::{ddl, users};
use crate::common::{TestDb, each_backend};
use efesus::RequestCtx;
use efesus::prelude::*;
use efesus::rate_limit::{KeyBy, RateLimit};
use efesus::testing::TestClient;
use serde_json::json;

struct State {
    signups: RateLimit,
}

async fn limit_signups(ctx: RequestCtx<State>) -> HookResult<RequestCtx<State>> {
    ctx.state.signups.check(&ctx.req)?;
    Ok(ctx)
}

fn app(t: &TestDb) -> TestClient {
    let state = State { signups: RateLimit::new("signup", 2, Duration::from_secs(60)).key(KeyBy::Header("x-client")) };
    let resource = Resource::new("users", &users::TABLE)
        .add(insert().transaction().middleware(limit_signups).fillable([users::EMAIL, users::NAME]));
    App::new(AppConfig::default(), t.db.clone(), state)
        .version(Version::new("v1").resource(resource))
        .build()
        .expect("build")
        .test_client()
}

#[tokio::test]
async fn the_third_request_in_a_window_is_429() {
    each_backend(ddl, |t| async move {
        let client = app(&t);
        let ada = client.with_header("x-client", "ada");
        for n in 0..2 {
            let r = ada.post("/api/v1/users", json!({ "email": format!("{n}@x.io"), "name": "Ada" })).await;
            assert_eq!(r.status, 201, "[{}] {}", t.name, r.text);
        }
        let r = ada.post("/api/v1/users", json!({ "email": "3@x.io", "name": "Ada" })).await;
        assert_eq!((r.status, r.body["error"].as_str()), (429, Some("Rate limit exceeded.")), "[{}]", t.name);
        let header = |name: &str| r.headers.get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        assert_eq!(header("x-ratelimit-limit").as_deref(), Some("2"));
        assert_eq!(header("x-ratelimit-remaining").as_deref(), Some("0"));
        assert!(header("retry-after").and_then(|s| s.parse::<u64>().ok()).is_some_and(|s| (1..=60).contains(&s)));
        assert_eq!(t.count("users").await, 2, "[{}] the rejected request wrote nothing", t.name);

        let bob = client.with_header("x-client", "bob");
        let r = bob.post("/api/v1/users", json!({ "email": "bob@x.io", "name": "Bob" })).await;
        assert_eq!(r.status, 201, "[{}] another key, another counter", t.name);
        t
    })
    .await;
}
