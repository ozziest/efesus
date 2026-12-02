//! `efesus`: the Efesus command line.
//!
//! ```text
//! efesus schema pull [--config efesus.toml]        write src/schema/*.rs from the database
//! efesus schema check [--config efesus.toml]       compare src/schema with the database (exit 1 on drift)
//! efesus new <name> [--efesus-path <path>]         a project skeleton in ./<name>
//! efesus relations suggest [--config efesus.toml]  print Relation drafts from foreign keys
//! efesus routes [--explain "<METHOD> <path>"] [--json]
//!                                                  run the app (`cargo run -- efesus routes ..`) and print its routes
//! ```

use std::process::ExitCode;

use efesus_cli::commands;

const USAGE: &str = "usage:
  efesus new <name> [--efesus-path <path>]
  efesus schema pull [--config efesus.toml]
  efesus schema check [--config efesus.toml]
  efesus relations suggest [--config efesus.toml]
  efesus routes [--explain \"<METHOD> <path>\"] [--json]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("error: cannot start the async runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["schema", "pull", rest @ ..] => runtime.block_on(commands::pull(rest)),
        ["schema", "check", rest @ ..] => runtime.block_on(commands::check(rest)),
        ["new", rest @ ..] => commands::new(rest),
        ["relations", "suggest", rest @ ..] => runtime.block_on(commands::relations_suggest(rest)),
        ["routes", ..] => commands::routes(&args[1..]),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
