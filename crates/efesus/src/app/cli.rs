//! `cargo run -- efesus <command>`: the app prints facts about itself and exits.
//!
//! - `efesus routes [--explain "<METHOD> <path>"] [--json]`: the routes and their steps.
//! - `efesus openapi`: the OpenAPI 3.1 document (pretty JSON), e.g. `> openapi.json` for client
//!   generators or a CI diff. Nothing is served.

use super::explain::RouteInfo;

const USAGE: &str = "usage: efesus routes [--explain \"<METHOD> <path>\"] [--json] | efesus openapi";

/// `args` are the arguments after `efesus`.
pub(crate) fn run(routes: &[RouteInfo], openapi: &serde_json::Value, args: &[String]) -> Result<String, String> {
    match args.first().map(String::as_str) {
        Some("routes") => {}
        Some("openapi") if args.len() == 1 => {
            return serde_json::to_string_pretty(openapi).map_err(|e| format!("cannot write the document: {e}"));
        }
        Some("openapi") => return Err(format!("`efesus openapi` takes no arguments. {USAGE}")),
        _ => return Err(USAGE.to_string()),
    }
    let mut json = false;
    let mut explain: Option<&str> = None;
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--explain" => explain = Some(rest.next().ok_or_else(|| USAGE.to_string())?),
            other => return Err(format!("unknown argument `{other}`. {USAGE}")),
        }
    }

    let selected: Vec<&RouteInfo> = match explain {
        None => routes.iter().collect(),
        Some(target) => {
            let (method, path) =
                target.split_once(' ').ok_or_else(|| format!("expected \"<METHOD> <path>\", got `{target}`"))?;
            let found: Vec<&RouteInfo> =
                routes.iter().filter(|r| r.method.eq_ignore_ascii_case(method) && r.path == path.trim()).collect();
            if found.is_empty() {
                return Err(format!("no route `{target}`. Run `efesus routes` to list them."));
            }
            found
        }
    };

    Ok(match (json, explain.is_some()) {
        (true, _) => serde_json::Value::from(selected.iter().map(|r| r.to_json()).collect::<Vec<_>>()).to_string(),
        (false, true) => selected.iter().map(|r| r.explain()).collect::<Vec<_>>().join("\n"),
        (false, false) => table(&selected),
    })
}

/// The route list, aligned: `GET     /api/v1/users        v1 · users · paginate → efesus::handlers::paginate`
fn table(routes: &[&RouteInfo]) -> String {
    let path_width = routes.iter().map(|r| r.path.len()).max().unwrap_or(0);
    routes
        .iter()
        .map(|r| {
            format!(
                "{:<7} {:<path_width$}  {} · {} · {} → {}",
                r.method, r.path, r.version, r.resource, r.kind, r.handler
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handlers::Step;

    fn route() -> RouteInfo {
        RouteInfo {
            method: "GET".into(),
            path: "/api/v1/users".into(),
            version: "v1",
            resource: "users",
            kind: "paginate",
            handler: "efesus::handlers::paginate",
            table: "users",
            primary_key: "id, bigint".into(),
            transaction: false,
            steps: vec![Step::new("query.parse", "page")],
        }
    }

    fn run(routes: &[RouteInfo], args: &[String]) -> Result<String, String> {
        super::run(routes, &serde_json::json!({ "openapi": "3.1.0" }), args)
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn lists_explains_and_rejects() {
        let routes = [route()];
        assert_eq!(
            run(&routes, &args(&["routes"])),
            Ok("GET     /api/v1/users  v1 · users · paginate → efesus::handlers::paginate".into())
        );
        let explained = run(&routes, &args(&["routes", "--explain", "get /api/v1/users"])).unwrap_or_default();
        assert!(explained.contains("     1  query.parse             page"), "{explained}");
        let json = run(&routes, &args(&["routes", "--json"])).unwrap_or_default();
        assert!(json.starts_with("[{") && json.contains("\"step\":\"query.parse\""), "{json}");
        assert!(run(&routes, &args(&["routes", "--explain", "GET /nope"])).is_err());
        assert!(run(&routes, &args(&["oops"])).is_err());
        assert!(run(&routes, &args(&["routes", "--explain"])).is_err());
    }

    #[test]
    fn prints_the_openapi_document() {
        let printed = run(&[route()], &args(&["openapi"])).unwrap_or_default();
        assert_eq!(printed, "{\n  \"openapi\": \"3.1.0\"\n}");
        assert!(run(&[route()], &args(&["openapi", "--json"])).is_err());
    }
}
