//! `efesus new` writes a skeleton that `efesus schema pull` can update. (Compiling it needs network
//! and minutes; it was checked by hand with `cargo check`.)

use std::path::Path;

use efesus_cli::codegen::HEADER;
use efesus_cli::new::create;

#[test]
fn writes_the_skeleton() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = create(dir.path(), "my-api", None).expect("create");
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();

    for file in [
        "Cargo.toml",
        "efesus.toml",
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
    let version = env!("CARGO_PKG_VERSION");
    assert!(read("Cargo.toml").contains(&format!("efesus = \"{version}\"")), "from crates.io");
    assert!(read("src/main.rs").contains("use my_api::app::AppState;"), "crate name with `_`");
    assert!(read("src/schema/mod.rs").starts_with(HEADER), "efesus schema pull may overwrite it");
    assert!(read("LLM.md").starts_with("# Efesus: Guide for LLM Agents"));
}

#[test]
fn efesus_path_points_at_a_local_checkout() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = create(dir.path(), "my-api", Some(Path::new("/opt/efesus/crates/efesus"))).expect("create");
    let cargo = std::fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    assert!(cargo.contains("efesus = { path = \"/opt/efesus/crates/efesus\" }"), "{cargo}");
}

#[test]
fn refuses_bad_names_and_busy_directories() {
    let dir = tempfile::tempdir().expect("tmp");
    assert!(create(dir.path(), "My API", None).is_err_and(|e| e.contains("not a valid crate name")));
    std::fs::create_dir_all(dir.path().join("taken")).expect("dir");
    std::fs::write(dir.path().join("taken/keep.txt"), "mine").expect("file");
    let refused = create(dir.path(), "taken", None).err().unwrap_or_default();
    assert!(refused.contains("already exists and is not empty"), "{refused}");
    assert_eq!(std::fs::read_to_string(dir.path().join("taken/keep.txt")).unwrap_or_default(), "mine");
}
