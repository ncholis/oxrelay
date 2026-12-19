use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Command, Stdio},
};
struct Sandbox {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    repo: PathBuf,
}
impl Sandbox {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().canonicalize().unwrap();
        let repo = home.join("my project");
        fs::create_dir(&repo).unwrap();
        let s = Self {
            _tmp: tmp,
            home,
            repo,
        };
        s.ok("profile create personal");
        s
    }
    fn cmd(&self, args: &str) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_oxrelay"));
        cmd.current_dir(&self.repo)
            .arg("--home")
            .arg(&self.home)
            .args(args.split_whitespace())
            .stdin(Stdio::null());
        cmd
    }
    fn run(&self, args: &str, ok: bool) -> String {
        let o = self.cmd(args).output().unwrap();
        let msg = format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        assert_eq!(o.status.success(), ok, "{args}: {msg}");
        msg
    }
    fn ok(&self, args: &str) -> String {
        self.run(args, true)
    }
    fn fail(&self, args: &str) -> String {
        self.run(args, false)
    }
    fn register(&self) {
        self.ok("project add --profile personal --yes");
    }
}
fn id(s: &str) -> &str {
    s.split_whitespace().find(|x| x.starts_with("tx-")).unwrap()
}

#[test]
fn offline_registry_validates_hash_and_respects_profiles() {
    let s = Sandbox::new();
    let skill = s.repo.join("sample");
    fs::create_dir(&skill).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        include_str!("../examples/review-notes/SKILL.md"),
    )
    .unwrap();
    s.ok("registry add sample --profile personal --dry-run");
    assert!(!s.home.join(".oxrelay/catalog").exists());
    s.ok("registry add sample --profile personal --yes");
    s.ok("profile create work");
    s.fail("skill add registry:review-notes --profile work --target both --yes");
    assert!(!s.home.join(".claude").exists());
    s.fail("skill add registry:review-notes --yes");
    let result = s.ok("skill add registry:review-notes --profile personal --target both --yes");
    assert!(
        s.home
            .join(".claude-personal/skills/review-notes/SKILL.md")
            .is_file()
    );
    s.ok(&format!("rollback {} --yes", id(&result)));
    fs::write(
        s.home
            .join(".oxrelay/catalog/personal/review-notes/skill/extra"),
        "change",
    )
    .unwrap();
    assert!(s.ok("registry list --profile personal").contains("changed"));
    s.fail("skill add registry:review-notes --profile personal --target claude --yes");
    s.ok("registry remove review-notes --profile personal --yes");
    assert!(s.ok("registry list --profile personal").is_empty());
}
#[test]
fn invalid_remote_specs_never_install() {
    let s = Sandbox::new();
    for src in [
        "github:owner/repo@-flag",
        "github:org/repo@main/../unsafe",
        "https://evil.example/skill",
        "github:me/repo@main/a:b",
    ] {
        s.fail(&format!(
            "skill add {src} --profile personal --target both --yes"
        ));
    }
    assert!(!s.home.join(".codex-personal").exists());
}
#[test]
fn agent_update_and_rollback_preserve_both_native_formats() {
    let s = Sandbox::new();
    let role = s.repo.join("review.toml");
    let input = include_str!("../examples/reviewer.toml");
    fs::write(&role, input).unwrap();
    s.ok("agent add review.toml --profile project --target both --yes");
    let claude = s.repo.join(".claude/agents/reviewer.md");
    let codex = s.repo.join(".codex/agents/reviewer.toml");
    let old = fs::read_to_string(&claude).unwrap();
    assert!(old.contains("name: reviewer"));
    let config = toml::from_str::<toml::Table>(&fs::read_to_string(&codex).unwrap()).unwrap();
    assert!(
        config["developer_instructions"]
            .as_str()
            .unwrap()
            .contains("Inspect")
    );
    assert!(
        s.ok("agent list --profile project")
            .contains("reviewer.toml")
    );
    fs::write(role, input.replace("Inspect", "Check")).unwrap();
    s.fail("agent add review.toml --profile project --target both --yes");
    let update = s.ok("agent update review.toml --profile project --target both --yes");
    s.ok(&format!("rollback {} --project --yes", id(&update)));
    assert_eq!(old, fs::read_to_string(&claude).unwrap());
    let remove = s.ok("agent remove reviewer --profile project --target both --yes");
    assert!(!codex.exists() && !claude.exists());
    s.ok(&format!("rollback {} --project --yes", id(&remove)));
    assert!(codex.exists() && claude.exists());
}
#[test]
fn mcp_inventory_never_prints_settings_or_clobbers_files() {
    let s = Sandbox::new();
    s.fail("mcp connect --target codex --yes");
    s.register();
    for target in ["claude", "codex"] {
        s.ok(&format!("mcp connect --target {target} --yes"));
        s.fail(&format!("mcp connect --target {target} --yes"));
    }
    let servers = s.ok("mcp list --profile project");
    assert_eq!(servers.matches("oxrelay").count(), 2);
    s.ok("mcp disconnect --target codex --yes");
    fs::write(
        s.repo.join(".mcp.json"),
        r#"{"mcpServers":{"demo":{"command":"private-value"}}}"#,
    )
    .unwrap();
    let out = s.ok("mcp list --profile project");
    assert!(out.contains("demo") && !out.contains("private-value"));
    s.fail("mcp disconnect --target claude --yes");
    fs::write(s.repo.join(".mcp.json"), "secret-malformed").unwrap();
    assert!(
        !s.fail("mcp list --profile project")
            .contains("secret-malformed")
    );
}
#[test]
fn stdio_round_trip_and_revocation() {
    let s = Sandbox::new();
    s.fail("mcp serve");
    s.register();
    fs::write(s.repo.join("note.md"), "Private fixture").unwrap();
    s.ok("memory add info --file note.md --yes");
    s.ok("handoff create --file note.md --yes");
    let mut child = s
        .cmd("mcp serve")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut rpc = |id: i32, method: &str, params: Value| {
        writeln!(
            stdin,
            "{}",
            json!({"id":id,"jsonrpc":"2.0","method":method,"params":params})
        )
        .unwrap();
        if method == "initialize" {
            writeln!(
                stdin,
                "{}",
                json!({"jsonrpc":"2.0","method":"notifications/initialized"})
            )
            .unwrap();
        }
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], id);
        reply
    };
    assert_eq!(rpc(0, "tools/list", json!({}))["error"]["code"], -32002);
    assert_eq!(
        rpc(1, "initialize", json!({"protocolVersion":"2025-06-18"}))["result"]["protocolVersion"],
        "2025-06-18"
    );
    assert_eq!(
        rpc(2, "tools/list", json!({}))["result"]["tools"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let req = json!({"name":"oxrelay_read","arguments":{"id":"project/info"}});
    assert_eq!(
        rpc(3, "tools/call", req.clone())["result"]["content"][0]["text"],
        "Private fixture"
    );
    assert_eq!(
        rpc(4, "tools/call", json!({"name":"oxrelay_handoff"}))["result"]["isError"],
        false
    );
    assert_eq!(
        rpc(
            5,
            "tools/call",
            json!({"name":"oxrelay_read","arguments":{"id":"project/../x"}})
        )["result"]["isError"],
        true
    );
    s.ok("project remove --yes");
    assert_eq!(rpc(6, "tools/call", req)["result"]["isError"], true);
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn local_paths_do_not_bypass_profile_scope() {
    let s = Sandbox::new();
    s.ok("profile create work");
    let src = s.home.join(".claude/skills/demo");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("SKILL.md"),
        include_str!("../examples/review-notes/SKILL.md"),
    )
    .unwrap();
    fs::write(
        src.join("role.toml"),
        include_str!("../examples/reviewer.toml"),
    )
    .unwrap();
    for args in [
        "skill add ../.claude/skills/demo --profile personal --target both --yes",
        "agent add ../.claude/skills/demo/role.toml --profile personal --target codex --yes",
        "registry add ../.claude/skills/demo --profile personal --yes",
        "skill add ../.claude/skills/demo --profile project --target codex --yes",
    ] {
        assert!(s.fail(args).contains("cross-profile"));
    }
    s.ok("registry add ../.claude/skills/demo --profile work --yes");
    assert!(s.fail("skill add ../.oxrelay/catalog/work/review-notes/skill --profile personal --target both --yes").contains("cross-profile"));
    assert!(!s.home.join(".codex-personal").exists());
    assert!(!s.home.join(".claude-personal").exists());
}

#[test]
fn revoked_project_can_only_disconnect_unchanged_configs() {
    let s = Sandbox::new();
    s.register();
    for provider in ["claude", "codex"] {
        s.ok(&format!("mcp connect --target {provider} --yes"));
    }
    s.ok("project remove --yes");
    s.fail("mcp serve");
    s.fail("mcp config --target claude");
    s.ok("mcp disconnect --target claude --dry-run");
    assert!(s.repo.join(".mcp.json").exists());
    s.ok("mcp disconnect --target claude --yes");
    assert!(!s.repo.join(".mcp.json").exists());
    s.fail("mcp connect --target claude --yes");
    let path = s.repo.join(".codex/config.toml");
    fs::write(&path, "# manual edit").unwrap();
    s.fail("mcp disconnect --target codex --yes");
    assert_eq!(fs::read_to_string(path).unwrap(), "# manual edit");
}

#[test]
fn setup_only_creates_selected_personal_directories() {
    let s = Sandbox::new();
    s.fail("setup --yes");
    s.fail("setup --profile work --yes");
    s.fail("setup --profile project --yes");
    s.ok("setup --profile second --dry-run");
    assert!(!s.home.join(".claude-second").exists());
    assert!(!s.ok("profile list").contains("second"));
    s.ok("setup --profile second --yes");
    let note = s.home.join(".codex-second/AGENTS.md");
    fs::write(&note, "existing").unwrap();
    s.ok("setup --profile second --yes");
    assert_eq!(fs::read_to_string(note).unwrap(), "existing");
    assert!(s.home.join(".claude-second").is_dir());
    assert!(!s.home.join(".claude").exists());
}

#[test]
fn sync_adds_and_updates_and_rolls_back_together() {
    let s = Sandbox::new();
    let source = s.repo.join("demo");
    fs::create_dir(&source).unwrap();
    let body = include_str!("../examples/review-notes/SKILL.md");
    fs::write(source.join("SKILL.md"), body).unwrap();
    s.ok("skill add demo --profile personal --target claude --yes");
    fs::write(source.join("SKILL.md"), format!("{body}\nNew")).unwrap();
    s.ok("registry add demo --profile personal --yes");
    assert!(
        s.ok("registry check --profile personal")
            .contains("local or pinned")
    );
    s.ok("registry update review-notes --profile personal --yes");
    let a = s.home.join(".claude-personal/skills/review-notes/SKILL.md");
    let b = s.home.join(".codex-personal/skills/review-notes/SKILL.md");
    s.fail("skill sync review-notes --profile personal --yes");
    s.ok("skill sync review-notes --profile personal --target both --dry-run");
    assert!(!b.exists());
    let tx = s.ok("skill sync review-notes --profile personal --target both --yes");
    assert_eq!(fs::read(&a).unwrap(), fs::read(&b).unwrap());
    s.ok(&format!("rollback {} --yes", id(&tx)));
    assert!(!b.exists());
    assert_eq!(fs::read_to_string(a).unwrap(), body);
}

#[test]
fn guides_and_launcher_are_personal_and_project_scoped() {
    let s = Sandbox::new();
    s.ok("setup --profile personal --instructions --dry-run");
    let guide = s.home.join(".claude-personal/CLAUDE.md");
    assert!(!guide.exists());
    s.ok("setup --profile personal --instructions --yes");
    assert!(
        fs::read_to_string(&guide)
            .unwrap()
            .contains("privacy check")
    );
    fs::write(&guide, "custom").unwrap();
    s.ok("setup --profile personal --instructions --yes");
    assert_eq!(fs::read_to_string(guide).unwrap(), "custom");
    assert!(s.home.join(".codex-personal/AGENTS.md").exists());
    s.fail("project add ../.codex-personal --profile personal --yes");
    assert!(
        s.fail("run --profile personal --target claude -- --version")
            .contains("unregistered")
    );
    s.register();
    assert!(
        s.fail("run --profile work --target codex -- --version")
            .contains("different profile")
    );
    s.fail("run --profile personal --target both");
}

#[test]
fn checkpoint_checks_content_before_preview() {
    let s = Sandbox::new();
    s.register();
    assert!(s.ok("handoff resume").contains("No handoff"));
    s.ok("handoff capture --done tests --next demo --dry-run");
    assert!(s.ok("handoff list").is_empty());
    assert!(
        !s.fail("handoff capture --done token=private-value --next demo --yes")
            .contains("private-value")
    );
    s.ok("handoff capture --done tests --next demo --yes");
    let out = s.ok("handoff resume");
    assert!(out.contains("tests") && out.contains("demo"));
    fs::create_dir(s.repo.join(".ssh")).unwrap();
    fs::write(s.repo.join(".ssh/info.md"), "private-value").unwrap();
    assert!(
        !s.fail("memory add note --file .ssh/info.md --yes")
            .contains("private-value")
    );
}

#[test]
fn project_destination_cannot_point_inside_provider_home() {
    let s = Sandbox::new();
    let work = s.home.join(".claude/projects/sample");
    fs::create_dir_all(&work).unwrap();
    fs::write(
        s.home.join("review.toml"),
        include_str!("../examples/reviewer.toml"),
    )
    .unwrap();
    let output = s
        .cmd("agent add ../../../review.toml --profile project --target both --yes")
        .current_dir(&work)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("protected directory"));
    assert!(!work.join(".codex").exists());
    assert!(!work.join(".claude").exists());
}

#[test]
fn markdown_requires_exact_registration_and_keeps_history() {
    let s = Sandbox::new();
    s.register();
    let base = s.home.join(".ai-memory");
    fs::create_dir_all(base.join("personal")).unwrap();
    fs::write(base.join("personal/style.md"), "shared example").unwrap();
    let config = s.home.join(".oxrelay/config.toml");
    fs::write(
        &config,
        "[memory]\nbackend='markdown'\nprofile='personal'\nroot='~/.ai-memory'\n",
    )
    .unwrap();
    let index = base.join("projects.json");
    s.fail("handoff resume");
    fs::write(&index, json!({"demo":s.repo.parent()}).to_string()).unwrap();
    s.fail("handoff resume");
    fs::write(&index, json!({"demo":s.repo,"other":s.repo}).to_string()).unwrap();
    s.fail("handoff resume");
    fs::write(&index, json!({"demo":s.repo}).to_string()).unwrap();
    assert!(s.ok("handoff resume --all").contains("shared example"));
    s.fail("project add ../.ai-memory --profile personal --yes");
    s.fail("project add ../.ai-memory --profile work --yes");
    s.ok("handoff capture --done preview --next sample --dry-run");
    let dir = base.join("projects/demo");
    assert!(!dir.exists());
    s.ok("handoff capture --done first --next sample --yes");
    s.ok("handoff capture --done second --next sample --yes");
    let latest = dir.join("HANDOFF.md");
    assert!(fs::read_to_string(&latest).unwrap().contains("second"));
    assert!(s.ok("handoff show 00000000000000000001").contains("first"));
    assert_eq!(s.ok("handoff resume").matches("second").count(), 1);
    fs::write(&latest, "manual edit").unwrap();
    s.fail("handoff capture --done third --next sample --yes");
    assert_eq!(s.ok("handoff list").lines().count(), 2);
    fs::remove_file(index).unwrap();
    s.ok("project remove --yes");
    assert!(s.fail("handoff resume").contains("unregistered"));
}
