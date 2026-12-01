//! `cargo run -- rex <command>`: the app prints facts about itself and exits.

use super::explain::RouteInfo;

const USAGE: &str = "usage: rex routes [--explain \"<METHOD> <path>\"] [--json]";

/// `args` are the arguments after `rex`.
pub(crate) fn run(routes: &[RouteInfo], args: &[String]) -> Result<String, String> {
    if args.first().map(String::as_str) != Some("routes") {
        return Err(USAGE.to_string());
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
                return Err(format!("no route `{target}`. Run `rex routes` to list them."));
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

/// The route list, aligned: `GET     /api/v1/users        v1 · users · paginate → rex::handlers::paginate`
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
            handler: "rex::handlers::paginate",
            table: "users",
            primary_key: "id, bigint".into(),
            transaction: false,
            steps: vec![Step::new("query.parse", "page")],
        }
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn lists_explains_and_rejects() {
        let routes = [route()];
        assert_eq!(
            run(&routes, &args(&["routes"])),
            Ok("GET     /api/v1/users  v1 · users · paginate → rex::handlers::paginate".into())
        );
        let explained = run(&routes, &args(&["routes", "--explain", "get /api/v1/users"])).unwrap_or_default();
        assert!(explained.contains("     1  query.parse             page"), "{explained}");
        let json = run(&routes, &args(&["routes", "--json"])).unwrap_or_default();
        assert!(json.starts_with("[{") && json.contains("\"step\":\"query.parse\""), "{json}");
        assert!(run(&routes, &args(&["routes", "--explain", "GET /nope"])).is_err());
        assert!(run(&routes, &args(&["oops"])).is_err());
        assert!(run(&routes, &args(&["routes", "--explain"])).is_err());
    }
}
