use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// `efesus new <name> [--efesus-path <path>]`: writes a project skeleton into `./<name>`.
pub fn new(args: &[&str]) -> Result<ExitCode, String> {
    let (name, efesus_path) = match args {
        [name] => (*name, default_efesus_path()),
        [name, "--efesus-path", path] => (*name, PathBuf::from(path)),
        _ => return Err("usage: efesus new <name> [--efesus-path <path to the efesus crate>]".to_string()),
    };
    let efesus_path = efesus_path
        .canonicalize()
        .map_err(|e| format!("cannot find the efesus crate at {}: {e}. Pass --efesus-path", efesus_path.display()))?;
    let root = crate::new::create(Path::new("."), name, &efesus_path)?;
    println!(
        "created {}\n\nnext:\n  cd {name}\n  cp .env.example .env\n  efesus schema pull     # after your first migration\n  cargo run",
        root.display()
    );
    Ok(ExitCode::SUCCESS)
}

/// The `efesus` crate next to this CLI in the Efesus repository.
fn default_efesus_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../efesus")
}
