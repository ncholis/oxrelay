use oxrelay::{Home, Operation, Plan};
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};
use tempfile::TempDir;

const BOTH: &[&str] = &["--profile", "personal", "--target", "both", "--yes"];
fn run(dir: &Path, args: &[&str], ok: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_oxrelay"))
        .current_dir(dir)
        .arg("--home")
        .arg(dir)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let msg = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.success(), ok, "{args:?}: {msg}");
    msg
}
fn setup() -> TempDir {
    let d = sandbox();
    let root = d.path();
    run(root, &["profile", "create", "personal"], true);
    fs::create_dir_all(root.join("source/docs")).unwrap();
    fs::write(
        root.join("source/SKILL.md"),
        "---\r\nname: demo\r\ndescription: >\r\n  Sample skill\r\n---\r\nBody",
    )
    .unwrap();
    fs::write(root.join("source/docs/note"), "v1").unwrap();
    d
}
fn sandbox() -> TempDir {
    // macOS often exposes its temporary directory through /var -> /private/var.
    #[cfg(unix)]
    let base = std::env::temp_dir().canonicalize().unwrap();
    #[cfg(windows)]
    let base = std::env::temp_dir();
    tempfile::tempdir_in(base).unwrap()
}
fn op(root: &Path, action: &str, ok: bool) -> String {
    let name = if action == "remove" { "demo" } else { "source" };
    let out = run(root, &[&["skill", action, name][..], BOTH].concat(), ok);
    out.split_whitespace()
        .find(|s| s.starts_with("tx-"))
        .unwrap_or("")
        .to_string()
}
#[test]
fn discovery_and_preview_do_not_write() {
    let empty = sandbox();
    run(empty.path(), &["init"], true);
    assert_eq!(fs::read_dir(empty.path()).unwrap().count(), 0);
    let d = setup();
    let p = d.path();
    run(
        p,
        &[
            "skill",
            "add",
            "source",
            "--profile",
            "personal",
            "--target",
            "both",
            "--dry-run",
        ],
        true,
    );
    run(p, &["skill", "add", "source", "--yes"], false);
    run(p, &["skill", "add", "source"], false);
    assert!(!p.join(".claude-personal").exists());
    assert!(!p.join(".oxrelay/history").exists());
}
#[test]
fn lifecycle_preserves_work_and_supports_undo() {
    let d = setup();
    let p = d.path();
    fs::create_dir_all(p.join(".claude/skills/demo")).unwrap();
    let work = p.join(".claude/skills/demo/SKILL.md");
    fs::write(&work, "work").unwrap();
    let add = op(p, "add", true);
    assert!(run(p, &["history"], true).contains(&add));
    run(p, &["rollback", &add, "--dry-run"], true);
    assert!(p.join(".claude-personal/skills/demo/SKILL.md").is_file());
    assert!(op(p, "add", true).is_empty());
    run(p, &["doctor", "--profile", "personal"], true);
    fs::write(p.join("source/docs/note"), "v2").unwrap();
    op(p, "add", false);
    let update = op(p, "update", true);
    let file = p.join(".codex-personal/skills/demo/docs/note");
    assert_eq!(fs::read_to_string(&file).unwrap(), "v2");
    let remove = op(p, "remove", true);
    assert!(!file.exists());
    for (id, expected) in [(&remove, "v2"), (&update, "v1")] {
        run(p, &["rollback", id, "--yes"], true);
        assert_eq!(fs::read_to_string(&file).unwrap(), expected);
    }
    run(p, &["rollback", &add, "--yes"], true);
    run(p, &["rollback", &add, "--yes"], false);
    assert!(!file.exists());
    assert_eq!(fs::read_to_string(work).unwrap(), "work");
}
#[test]
fn rollback_checks_all_targets_before_moving_any() {
    let d = setup();
    let p = d.path();
    let id = op(p, "add", true);
    fs::write(p.join(".codex-personal/skills/demo/docs/note"), "manual").unwrap();
    run(p, &["doctor", "--profile", "personal"], false);
    run(p, &["rollback", &id, "--dry-run"], false);
    run(p, &["rollback", &id, "--yes"], false);
    assert!(p.join(".claude-personal/skills/demo/SKILL.md").is_file());
}
#[test]
fn rejects_unsafe_inputs() {
    let d = setup();
    let p = d.path();
    for name in ["../work", "con", "project", "a/b", "personal"] {
        run(p, &["profile", "create", name], false);
    }
    run(p, &["rollback", "tx-../x", "--yes"], false);
    fs::write(p.join("source/.env"), "fixture").unwrap();
    op(p, "add", false);
    fs::write(
        p.join("source/SKILL.md"),
        "---\nname: ../work\ndescription: unsafe\n---",
    )
    .unwrap();
    op(p, "add", false);
    assert!(!p.join(".claude-personal").exists());
}
#[test]
fn refuses_changed_source_after_preview() {
    let d = setup();
    let p = d.path();
    let plan = Plan::new(
        &Home(p.to_owned()),
        "personal".into(),
        &[0, 1],
        Operation::Add(p.join("source")),
    )
    .unwrap();
    fs::write(p.join("source/docs/note"), "changed").unwrap();
    assert!(plan.apply().is_err());
    assert!(!p.join(".claude-personal").exists());
}
#[test]
fn refuses_redirected_root() {
    let d = setup();
    let p = d.path();
    let work = p.join(".claude");
    fs::create_dir(&work).unwrap();
    let dest = p.join(".codex-personal");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&work, &dest).unwrap();
    #[cfg(windows)]
    assert!(
        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "New-Item -ItemType Junction -Path $env:LINK_PATH -Target $env:LINK_ROOT | Out-Null"
            ])
            .env("LINK_PATH", dest)
            .env("LINK_ROOT", &work)
            .status()
            .unwrap()
            .success()
    );
    op(p, "add", false);
    assert!(!work.join("skills").exists());
    assert!(!p.join(".claude-personal").exists());
}
#[test]
fn project_scope_only_changes_current_project() {
    let d = setup();
    let p = d.path();
    let project = p.join("repo");
    fs::create_dir(&project).unwrap();
    let execute = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_oxrelay"))
            .current_dir(&project)
            .arg("--home")
            .arg(p)
            .args(args)
            .output()
            .unwrap()
    };
    let output = execute(&[
        "skill",
        "add",
        "../source",
        "--profile",
        "project",
        "--target",
        "both",
        "--yes",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert!(project.join(".agents/skills/demo/SKILL.md").exists());
    assert!(!project.join(".oxrelay").exists());
    let text = String::from_utf8(output.stdout).unwrap();
    let id = text
        .split_whitespace()
        .find(|s| s.starts_with("tx-"))
        .unwrap();
    assert!(
        execute(&["rollback", id, "--project", "--yes"])
            .status
            .success()
    );
    assert!(!project.join(".agents/skills/demo").exists());
}
