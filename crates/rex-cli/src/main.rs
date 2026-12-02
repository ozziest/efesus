//! `rex`: the Rex API command line.
//!
//! ```text
//! rex schema pull [--config rex.toml]    write src/schema/*.rs from the database
//! rex schema check [--config rex.toml]   compare src/schema with the database (exit 1 on drift)
//! rex new <name> [--rex-path <path>]       a project skeleton in ./<name>
//! rex relations suggest [--config rex.toml]  print Relation drafts from foreign keys
//! rex routes [--explain "<METHOD> <path>"] [--json]
//!                                         run the app (`cargo run -- rex routes ..`) and print its routes
//! ```

use std::process::ExitCode;

use rex_cli::commands;

const USAGE: &str = "usage:
  rex new <name> [--rex-path <path>]
  rex schema pull [--config rex.toml]
  rex schema check [--config rex.toml]
  rex relations suggest [--config rex.toml]
  rex routes [--explain \"<METHOD> <path>\"] [--json]";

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
