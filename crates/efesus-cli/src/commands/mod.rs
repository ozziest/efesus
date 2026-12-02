//! The `efesus` subcommands.

mod check;
mod new;
mod pull;
mod relations;
mod routes;

pub use check::check;
pub use new::new;
pub use pull::pull;
pub use relations::relations_suggest;
pub use routes::routes;

use crate::config::Config;
use crate::{codegen, config, introspect};

/// Reads the database and generates files. Shared by `pull` and `check`.
async fn generated(args: &[&str]) -> Result<(Config, Vec<(String, String)>, Vec<String>), String> {
    let config = config::load(args)?;
    let found = introspect::read(&config.database_url, &config.exclude).await?;
    let files = codegen::generate(&found.tables).map_err(|problems| report("cannot generate the schema", &problems))?;
    Ok((config, files, found.problems))
}

fn report(title: &str, problems: &[String]) -> String {
    let mut out = format!("error: {title}:");
    for problem in problems {
        out.push_str(&format!("\n  - {problem}"));
    }
    out
}
