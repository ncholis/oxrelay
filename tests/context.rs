use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};
fn run(root: &Path, cwd: &str, args: &[&str], ok: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_oxrelay"))
        .arg("--home")
        .arg(root)
        .current_dir(root.join(cwd))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let msg = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.success(), ok, "{args:?} {msg}");
    msg
}
fn setup() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().canonicalize().unwrap();
    for dir in ["a", "a/sub", "b", "c", "d"] {
        fs::create_dir(root.join(dir)).unwrap();
    }
    for name in ["work", "personal", "other"] {
        run(&root, "a", &["profile", "create", name], true);
    }
    run(
        &root,
        "a",
        &[
            "project",
            "add",
            "--profile",
            "personal",
            "--brand",
            "ox",
            "--yes",
        ],
        true,
    );
    d
}
#[test]
fn exact_root_and_dry_run() {
    let d = setup();
    let p = d.path().canonicalize().unwrap();
    run(&p, "a/sub", &["privacy", "check"], false);
    run(
        &p,
        "b",
        &["project", "add", "--profile", "work", "--yes"],
        false,
    );
    run(
        &p,
        "b",
        &["project", "add", "--profile", "personal", "--dry-run"],
        true,
    );
    run(&p, "b", &["project", "status"], false);
    run(
        &p,
        "a",
        &["project", "add", "--profile", "other", "--yes"],
        false,
    );
    fs::write(p.join("a/input.md"), "No writes yet").unwrap();
    run(
        &p,
        "a",
        &[
            "memory",
            "import",
            "claude",
            "demo",
            "--file",
            "input.md",
            "--dry-run",
        ],
        true,
    );
    assert!(!p.join(".oxrelay/context").exists());
    run(&p, "a", &["privacy", "check"], true);
    run(&p, "a", &["project", "remove", "--dry-run"], true);
    run(&p, "a", &["privacy", "check"], true);
    run(&p, "a", &["project", "remove", "--yes"], true);
    run(&p, "a", &["memory", "list"], false);
}
#[test]
fn notes_scoped_by_profile_brand_and_project() {
    let d = setup();
    let p = d.path().canonicalize().unwrap();
    for (dir, profile, brand) in [
        ("b", "personal", "ox"),
        ("c", "personal", "kan"),
        ("d", "other", "ox"),
    ] {
        run(
            &p,
            dir,
            &[
                "project",
                "add",
                "--profile",
                profile,
                "--brand",
                brand,
                "--yes",
            ],
            true,
        );
    }
    fs::write(p.join("a/input.md"), "Known Facts\n").unwrap();
    for scope in ["project", "brand", "global"] {
        run(
            &p,
            "a",
            &[
                "memory", "add", scope, "--file", "input.md", "--scope", scope, "--yes",
            ],
            true,
        );
    }
    assert_eq!(
        run(&p, "b", &["memory", "search", "known facts"], true),
        "global/global\nbrand/brand\n"
    );
    assert_eq!(run(&p, "c", &["memory", "list"], true), "global/global\n");
    assert!(run(&p, "d", &["memory", "list"], true).is_empty());
    assert_eq!(
        run(&p, "a", &["memory", "export", "project"], true),
        "Known Facts\n"
    );
    run(
        &p,
        "a",
        &["memory", "add", "project", "--file", "input.md", "--yes"],
        false,
    );
}
#[test]
fn handoff_resume_and_audit() {
    let d = setup();
    let p = d.path().canonicalize().unwrap();
    fs::write(p.join("a/input.md"), "Build locally").unwrap();
    run(
        &p,
        "a",
        &[
            "memory", "import", "claude", "facts", "--scope", "global", "--file", "input.md",
            "--yes",
        ],
        true,
    );
    for text in ["First", "Second"] {
        fs::write(p.join("a/input.md"), text).unwrap();
        run(
            &p,
            "a",
            &["handoff", "create", "--file", "input.md", "--yes"],
            true,
        );
    }
    let ids = run(&p, "a", &["handoff", "list"], true);
    assert_eq!(ids.lines().count(), 2);
    assert_eq!(
        run(
            &p,
            "a",
            &["handoff", "show", ids.lines().next().unwrap()],
            true
        ),
        "First"
    );
    let resume = run(&p, "a", &["handoff", "resume", "--all"], true);
    assert!(
        resume.contains("Second") && resume.contains("Build locally") && !resume.contains("First")
    );
    run(&p, "a", &["privacy", "audit"], true);
    fs::write(
        p.join(".oxrelay/context/personal/global/facts.md"),
        "token=hidden-fixture",
    )
    .unwrap();
    assert!(!run(&p, "a", &["handoff", "resume"], true).contains("hidden-fixture"));
    for cmd in [
        &["privacy", "audit"][..],
        &["handoff", "resume", "--all"][..],
    ] {
        assert!(!run(&p, "a", cmd, false).contains("hidden-fixture"));
    }
}
#[test]
fn import_refuses_outside_and_secret_files() {
    let d = setup();
    let p = d.path().canonicalize().unwrap();
    fs::write(p.join("b/note.md"), "outside").unwrap();
    fs::write(p.join("a/note.md"), "API_KEY=hidden-fixture").unwrap();
    for path in ["../b/note.md", "note.md"] {
        let msg = run(
            &p,
            "a",
            &[
                "memory", "import", "claude", "demo", "--file", path, "--yes",
            ],
            false,
        );
        assert!(!msg.contains("hidden-fixture"));
    }
    assert!(!p.join(".oxrelay/context").exists());
}
