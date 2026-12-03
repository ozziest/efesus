//! `App::docs_ui`: the Scalar API reference page. On both backends.

use crate::common::schema::{ddl, users};
use crate::common::{TestDb, each_backend};
use efesus::prelude::*;
use serde_json::json;

fn app(t: &TestDb, openapi: bool, docs: bool) -> Result<efesus::BuiltApp<()>, efesus::BuildErrors> {
    let resource = Resource::new("users", &users::TABLE).add(paginate());
    let mut app = App::new(AppConfig::default(), t.db.clone(), ())
        .version(Version::new("v1").resource(resource))
        .openapi_base(json!({ "info": { "title": "Shop <API> & \"Co\"", "version": "1" } }));
    if openapi {
        app = app.openapi("/openapi.json");
    }
    if docs {
        app = app.docs_ui("/docs");
    }
    app.build()
}

#[tokio::test]
async fn the_page_loads_the_pinned_script_under_a_strict_policy() {
    each_backend(ddl, |t| async move {
        let client = app(&t, true, true).expect("build").test_client();
        let r = client.get("/docs").await;
        assert_eq!(r.status, 200, "[{}]", t.name);
        assert_eq!(r.header("content-type").as_deref(), Some("text/html; charset=utf-8"));
        let csp = r.header("content-security-policy").unwrap_or_default();
        for part in ["default-src 'none'", "script-src https://cdn.jsdelivr.net 'sha256-", "connect-src 'self'"] {
            assert!(csp.contains(part), "[{}] {part}: {csp}", t.name);
        }
        assert_eq!(r.header("x-content-type-options").as_deref(), Some("nosniff"));

        let pinned = format!("@scalar/api-reference@{}/dist/browser/standalone.js", efesus::docs_ui::SCALAR_VERSION);
        assert!(r.text.contains(&pinned), "{}", r.text);
        assert!(r.text.contains("integrity=\"sha384-") && r.text.contains("crossorigin=\"anonymous\""));
        assert!(r.text.contains("data-openapi=\"/openapi.json\""));
        assert!(r.text.contains("<title>Shop &lt;API&gt; &amp; &quot;Co&quot;</title>"), "the title is escaped");
        assert!(r.text.contains("telemetry:false"));
        t
    })
    .await;
}

#[tokio::test]
async fn nothing_unless_asked_and_never_without_the_document() {
    each_backend(ddl, |t| async move {
        let client = app(&t, true, false).expect("build").test_client();
        assert_eq!(client.get("/docs").await.status, 404, "[{}]", t.name);

        let errors = app(&t, false, true).err().expect("docs_ui without openapi must fail");
        assert_eq!(errors.codes(), ["EFESUS-E031"]);
        assert!(errors.to_string().contains("add `.openapi(\"/openapi.json\")`"), "{errors}");
        t
    })
    .await;
}
