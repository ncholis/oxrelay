use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

struct Sandbox {
    _dir: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
}
impl Sandbox {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let root = home.join("demo.app");
        for path in ["demo.app", ".claude", ".codex", ".ssh"] {
            fs::create_dir_all(home.join(path)).unwrap();
        }
        let s = Self {
            _dir: dir,
            home,
            root,
        };
        s.cli("init --project . --yes", true);
        s
    }
    fn cli(&self, args: &str, ok: bool) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_oxrelay"))
            .current_dir(&self.root)
            .arg("--home")
            .arg(&self.home)
            .args(args.split_whitespace())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.success(), ok, "{args} {text}");
        text
    }
    fn cwd(&self) -> String {
        let text = self.root.to_str().unwrap();
        text.strip_prefix(r"\\?\").unwrap_or(text).to_owned()
    }
    /// Write a session, `age` minutes old, in the home named by `profile`.
    fn session(&self, profile: &str, id: &str, age: u64, rows: &[Value]) {
        let folder: String = self
            .cwd()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let dir = self.home.join(profile).join("projects").join(folder);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{id}.jsonl"));
        let text: String = rows.iter().map(|r| format!("{r}\n")).collect();
        fs::write(&path, text).unwrap();
        let time = std::time::SystemTime::now() - std::time::Duration::from_secs(age * 60);
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(time).unwrap();
    }
    fn row(&self, kind: &str, content: Value) -> Value {
        json!({"type": kind, "cwd": self.cwd(), "timestamp": "2026-01-02T03:04:05.000Z",
            "message": {"role": kind, "content": content}})
    }
}
fn with(mut row: Value, key: &str, value: Value) -> Value {
    row[key] = value;
    row
}
fn text(words: &str) -> Value {
    json!([{"type": "text", "text": words}])
}

#[test]
fn recovers_the_latest_session_and_saves_only_after_approval() {
    let s = Sandbox::new();
    assert!(
        s.cli("handoff recover --dry-run", false)
            .contains("no Claude Code session")
    );
    s.session(
        ".claude-personal",
        "older",
        60,
        &[s.row("user", json!("older-request"))],
    );
    s.session(
        ".claude",
        "newer",
        1,
        &[
            s.row("assistant", text("The plan has two parts.")),
            s.row("user", json!("fix the login page")),
            s.row("assistant", text("Validation is fixed. The test is left.")),
            s.row(
                "user",
                json!([{"type": "tool_result", "content": "tool-output"}]),
            ),
            with(s.row("user", json!("meta-text")), "isMeta", json!(true)),
            with(
                s.row("user", json!("summary-text")),
                "isCompactSummary",
                json!(true),
            ),
            with(
                s.row("assistant", text("subagent-text")),
                "isSidechain",
                json!(true),
            ),
            with(
                s.row("assistant", text("limit-text")),
                "isApiErrorMessage",
                json!(true),
            ),
            with(
                s.row("user", json!("event-text")),
                "origin",
                json!({"kind": "task-notification"}),
            ),
            s.row("user", json!("<command-name>/clear</command-name>")),
            s.row("user", json!("[Request interrupted by user]")),
            with(
                s.row("user", json!("foreign-text")),
                "cwd",
                json!("/somewhere/else"),
            ),
        ],
    );
    let out = s.cli("handoff recover --dry-run", true);
    assert!(out.contains("> fix the login page") && out.contains("The test is left."));
    let (before, since) = out.split_once("## Replies since").unwrap();
    assert!(before.contains("The plan has two parts.") && since.contains("Validation is fixed."));
    assert!(out.contains("Session newer in ~/.claude, last active 2026-01-02 03:04 UTC"));
    assert!(out.contains("--session ID") && out.contains("older-request"));
    for hidden in [
        "tool-output",
        "meta-text",
        "summary-text",
        "subagent-text",
        "limit-text",
        "event-text",
        "/clear",
        "interrupted",
        "foreign-text",
    ] {
        assert!(!out.contains(hidden), "{hidden} leaked into {out}");
    }
    assert!(s.cli("handoff list", true).is_empty());

    s.cli("handoff recover --yes", true);
    let resumed = s.cli("handoff resume", true);
    assert!(resumed.contains("fix the login page") && !resumed.contains("older-request"));
    s.cli("handoff recover --session older --yes", true);
    assert!(s.cli("handoff show", true).contains("older-request"));
    assert!(
        s.cli("handoff recover --session ../newer --yes", false)
            .contains("no Claude Code session")
    );
}

#[test]
fn withholds_credentials_and_stays_within_the_resume_limit() {
    let s = Sandbox::new();
    let long = "é word ".repeat(2000);
    let mut rows: Vec<Value> = (0..20)
        .flat_map(|_| [s.row("user", json!(long)), s.row("assistant", text(&long))])
        .collect();
    rows.push(s.row(
        "user",
        json!("keep-this\npassword: hunter2-value\nkey AKIAABCDEFGHIJKLMNOP\u{1b}[0m"),
    ));
    rows.push(s.row(
        "assistant",
        text("intro\n-----BEGIN PRIVATE KEY-----\n\nprivate-body\n-----END PRIVATE KEY-----"),
    ));
    rows.push(s.row("assistant", text("last-reply")));
    s.session(".claude", "only", 1, &rows);
    let out = s.cli("handoff recover --yes", true);
    assert!(out.contains("keep-this") && out.contains("last-reply"));
    for secret in ["hunter2-value", "AKIAABCD", "private-body"] {
        assert!(!out.contains(secret), "{secret} leaked");
    }
    let resumed = s.cli("handoff resume", true);
    assert!(resumed.contains("last-reply") && !resumed.contains("Context shortened"));
}

#[test]
fn reads_only_the_end_of_a_large_log_and_lists_changed_files() {
    let s = Sandbox::new();
    let padding = "x".repeat(1024 * 1024);
    let mut rows = vec![s.row("user", json!("far-back"))];
    rows.extend(
        (0..17).map(|_| s.row("user", json!([{"type": "tool_result", "content": padding}]))),
    );
    rows.push(s.row("user", json!("near-the-end")));
    s.session(".claude", "large", 1, &rows);
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&s.root)
        .status();
    assert!(git.unwrap().success());
    fs::write(s.root.join("login.ts"), "x").unwrap();
    let out = s.cli("handoff recover --dry-run", true);
    assert!(out.contains("near-the-end") && !out.contains("far-back"));
    assert!(out.contains("?? login.ts"));
    let log = Path::new(&s.home).join(".claude/projects");
    assert_eq!(fs::read_dir(log).unwrap().count(), 1);
}

#[test]
fn refuses_an_unregistered_folder() {
    let s = Sandbox::new();
    s.session(
        ".claude",
        "only",
        1,
        &[s.row("user", json!("private-request"))],
    );
    s.cli("project remove --yes", true);
    let out = s.cli("handoff recover --dry-run", false);
    assert!(out.contains("unregistered") && !out.contains("private-request"));
}
