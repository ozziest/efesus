//! `efesus.toml`:
//!
//! ```toml
//! [database]
//! url_env = "DATABASE_URL"   # read the URL from this variable (`.env` is loaded first)
//! # url = "sqlite://app.db"  # or write it here; exactly one of the two
//!
//! [schema]
//! out = "src/schema"                   # where generated files go
//! exclude = ["_sqlx_migrations"]       # tables to skip
//! ```

use std::path::{Path, PathBuf};

pub struct Config {
    pub database_url: String,
    pub out: PathBuf,
    pub exclude: Vec<String>,
}

/// Reads `--config <path>` (default `efesus.toml`) from `args`, then the file.
pub fn load(args: &[&str]) -> Result<Config, String> {
    let path = match args {
        [] => PathBuf::from("efesus.toml"),
        ["--config", path] => PathBuf::from(path),
        other => return Err(format!("unexpected arguments: {other:?}. expected: [--config efesus.toml]")),
    };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let base = path.parent().unwrap_or(Path::new("."));
    // `.env` next to efesus.toml, if present. Variables already set in the environment win.
    let _ = dotenvy::from_path(base.join(".env"));
    parse(&text, base)
}

pub fn parse(text: &str, base: &Path) -> Result<Config, String> {
    let doc: toml::Table = text.parse().map_err(|e| format!("efesus.toml is not valid TOML: {e}"))?;
    let database = doc.get("database").and_then(|v| v.as_table()).ok_or("efesus.toml: missing [database]")?;
    let database_url =
        match (database.get("url").and_then(|v| v.as_str()), database.get("url_env").and_then(|v| v.as_str())) {
            (Some(url), None) => url.to_string(),
            (None, Some(var)) => {
                std::env::var(var).map_err(|_| format!("efesus.toml: url_env = \"{var}\", but {var} is not set"))?
            }
            _ => return Err("efesus.toml: set exactly one of [database] url or url_env".into()),
        };
    let schema = doc.get("schema").and_then(|v| v.as_table());
    let out = schema.and_then(|s| s.get("out")).and_then(|v| v.as_str()).unwrap_or("src/schema");
    let exclude = schema
        .and_then(|s| s.get("exclude"))
        .and_then(|v| v.as_array())
        .map(|list| list.iter().filter_map(|v| v.as_str().map(String::from)).collect())
        .unwrap_or_else(|| vec!["_sqlx_migrations".to_string()]);
    Ok(Config { database_url, out: base.join(out), exclude })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_literal_url() {
        let c =
            parse("[database]\nurl = \"sqlite://x.db\"\n[schema]\nout = \"gen\"\nexclude = [\"a\"]", Path::new("/p"));
        let c = c.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(c.database_url, "sqlite://x.db");
        assert_eq!(c.out, PathBuf::from("/p/gen"));
        assert_eq!(c.exclude, ["a"]);
    }

    #[test]
    fn rejects_ambiguous_url() {
        assert!(parse("[database]\nurl = \"a\"\nurl_env = \"B\"", Path::new(".")).is_err());
        assert!(parse("[database]", Path::new(".")).is_err());
        assert!(parse("[database]\nurl_env = \"EFESUS_CLI_SURELY_UNSET\"", Path::new(".")).is_err());
    }
}
