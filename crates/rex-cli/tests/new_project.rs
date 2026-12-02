//! `rex new` writes a skeleton that `rex schema pull` can update. (Compiling it needs network
//! and minutes; it was checked by hand with `cargo check`.)

use std::path::Path;

use rex_cli::codegen::HEADER;
use rex_cli::new::create;

#[test]
fn writes_the_skeleton() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = create(dir.path(), "my-api", Path::new("/opt/rex/crates/rex")).expect("create");
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();

    for file in [
        "Cargo.toml",
        "rex.toml",
        ".env.example",
        ".gitignore",
        "LLM.md",
        "src/main.rs",
        "src/lib.rs",
        "src/app.rs",
        "src/v1/mod.rs",
    ] {
        assert!(root.join(file).is_file(), "{file}");
    }
    assert!(read("Cargo.toml").contains("rex = { path = \"/opt/rex/crates/rex\" }"));
    assert!(read("src/main.rs").contains("use my_api::app::AppState;"), "crate name with `_`");
    assert!(read("src/schema/mod.rs").starts_with(HEADER), "rex schema pull may overwrite it");
    assert!(read("LLM.md").starts_with("# Rex API: Guide for LLM Agents"));
}

#[test]
fn refuses_bad_names_and_busy_directories() {
    let dir = tempfile::tempdir().expect("tmp");
    assert!(create(dir.path(), "My API", Path::new(".")).is_err_and(|e| e.contains("not a valid crate name")));
    std::fs::create_dir_all(dir.path().join("taken")).expect("dir");
    std::fs::write(dir.path().join("taken/keep.txt"), "mine").expect("file");
    let refused = create(dir.path(), "taken", Path::new(".")).err().unwrap_or_default();
    assert!(refused.contains("already exists and is not empty"), "{refused}");
    assert_eq!(std::fs::read_to_string(dir.path().join("taken/keep.txt")).unwrap_or_default(), "mine");
}
