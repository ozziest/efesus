use std::process::{Command, ExitCode};

/// `rex routes ..`: the routes live in the app, so the app prints them:
/// runs `cargo run --quiet -- rex routes ..` in the current directory.
pub fn routes(args: &[String]) -> Result<ExitCode, String> {
    let status = Command::new("cargo")
        .args(["run", "--quiet", "--", "rex", "routes"])
        .args(args)
        .status()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    Ok(if status.success() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
