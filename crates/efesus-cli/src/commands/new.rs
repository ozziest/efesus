use std::path::Path;
use std::process::ExitCode;

/// `efesus new <name> [--efesus-path <path>]`: writes a project skeleton into `./<name>`.
pub fn new(args: &[&str]) -> Result<ExitCode, String> {
    let (name, efesus_path) = match args {
        [name] => (*name, None),
        [name, "--efesus-path", path] => {
            let path =
                Path::new(path).canonicalize().map_err(|e| format!("cannot find the efesus crate at {path}: {e}"))?;
            (*name, Some(path))
        }
        _ => return Err("usage: efesus new <name> [--efesus-path <path to the efesus crate>]".to_string()),
    };
    let root = crate::new::create(Path::new("."), name, efesus_path.as_deref())?;
    println!(
        "created {}\n\nnext:\n  cd {name}\n  cp .env.example .env\n  efesus schema pull     # after your first migration\n  cargo run",
        root.display()
    );
    Ok(ExitCode::SUCCESS)
}
