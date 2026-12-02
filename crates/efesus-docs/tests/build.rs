//! The real website builds, and a broken one reports every problem at once.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use efesus_docs::{Paths, build};

/// A fresh folder under the system temp dir; its `dist` subfolder is the build output.
fn temp_dir(name: &str) -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("efesus-docs-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn the_real_website_builds() {
    let out = temp_dir("real");
    let mut paths = Paths::of_this_repository();
    paths.dist = out.join("dist");

    let report = build(&paths).unwrap_or_else(|errors| panic!("{errors}"));

    assert!(report.pages >= 4);
    let home = std::fs::read_to_string(paths.dist.join("index.html")).unwrap();
    assert!(home.contains("REST APIs you can read"));
    let hooks = std::fs::read_to_string(paths.dist.join("docs/business-logic/hooks-and-events/index.html")).unwrap();
    assert!(hooks.contains("golden/src/v1/hooks/users.rs"), "golden code is pulled in");
    assert!(hooks.contains("href=\"/docs/core-concepts/resources-and-endpoints/\""), "links are rewritten");
    assert!(!hooks.contains("style=\""), "no inline styles: the CSP forbids them");
    assert!(paths.dist.join("search-index.json").exists());
    assert!(paths.dist.join("LLM.md").exists());
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn a_broken_site_reports_every_problem_and_writes_nothing() {
    let root = temp_dir("broken");
    let real = Paths::of_this_repository();
    let mut paths = Paths::from_root(&root);
    paths.theme = real.theme.clone();
    paths.llm_md = real.llm_md.clone();

    write(&paths.site_config, "title = \"T\"\ndescription = \"D\"\n");
    write(&paths.golden.join("src/a.rs"), "// docs:start one\nfn one() {}\n// docs:end one\n");
    write(
        &paths.content.join("01-guide/01-start.md"),
        "+++\ntitle = \"Start\"\ndescription = \"First.\"\n+++\n\n## Usage\n\n\
         [missing page](02-nope.md) and [missing anchor](02-next.md#nowhere)\n\n\
         ```rust golden=src/a.rs#two\n```\n",
    );
    write(&paths.content.join("01-guide/02-next.md"), "## No front matter\n");
    write(
        &paths.content.join("01-guide/03-title.md"),
        "+++\ntitle = \"A\"\ndescription = \"B\"\n+++\n\n# A second title\n",
    );

    let errors = build(&paths).expect_err("the build must fail");
    let text = errors.to_string();

    assert!(text.contains("there is no page `01-guide/02-nope.md`"), "{text}");
    assert!(text.contains("02-next.md#nowhere"), "{text}");
    assert!(text.contains("no `// docs:start two`"), "{text}");
    assert!(text.contains("02-next.md: the page has no front matter"), "{text}");
    assert!(text.contains("03-title.md:6: a page has no `#` heading"), "{text}");
    assert!(!paths.dist.exists(), "a failed build writes nothing");
    std::fs::remove_dir_all(root).unwrap();
}
