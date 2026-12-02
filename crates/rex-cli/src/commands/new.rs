use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// `rex new <name> [--rex-path <path>]`: writes a project skeleton into `./<name>`.
pub fn new(args: &[&str]) -> Result<ExitCode, String> {
    let (name, rex_path) = match args {
        [name] => (*name, default_rex_path()),
        [name, "--rex-path", path] => (*name, PathBuf::from(path)),
        _ => return Err("usage: rex new <name> [--rex-path <path to the rex crate>]".to_string()),
    };
    let rex_path = rex_path
        .canonicalize()
        .map_err(|e| format!("cannot find the rex crate at {}: {e}. Pass --rex-path", rex_path.display()))?;
    let root = crate::new::create(Path::new("."), name, &rex_path)?;
    println!(
        "created {}\n\nnext:\n  cd {name}\n  cp .env.example .env\n  rex schema pull     # after your first migration\n  cargo run",
        root.display()
    );
    Ok(ExitCode::SUCCESS)
}

/// The `rex` crate next to this CLI in the Rex repository.
fn default_rex_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../rex")
}
