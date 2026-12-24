use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};
fn cli(home: &Path, args: &str, ok: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_oxrelay"))
        .current_dir(home.join("demo"))
        .arg("--home")
        .arg(home.canonicalize().unwrap())
        .args(args.split_whitespace())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let msg = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.success(), ok, "{args} {msg}");
    msg
}
fn sandbox() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    for dir in ["demo", "other/demo", ".claude", ".codex", ".ssh"] {
        fs::create_dir_all(h.join(dir)).unwrap();
    }
    fs::write(h.join(".claude/CLAUDE.md"), "work").unwrap();
    t
}
#[test]
fn init_preserves_work_and_keeps_same_named_projects_separate() {
    let t = sandbox();
    let h = t.path();
    cli(h, "init --project . --dry-run", true);
    assert!(!h.join(".oxrelay").exists());
    cli(
        h,
        "init --project . --project ../other/demo --brand sample --yes",
        true,
    );
    assert!(h.join(".ai-memory/projects/demo-2/context.md").is_file());
    assert!(h.join(".ai-memory/brands/sample/identity.md").is_file());
    assert_eq!(
        fs::read_to_string(h.join(".claude/CLAUDE.md")).unwrap(),
        "work"
    );
    assert!(!h.join("demo/.mcp.json").exists());
    assert!(cli(h, "init --project . --yes", true).contains("Already configured"));
    cli(h, "privacy audit", true);
    cli(h, "project remove --yes", true);
    cli(h, "handoff resume", false);
}
#[test]
fn init_limits_imports_and_respects_provider_choice() {
    let t = sandbox();
    let h = t.path();
    cli(h, "init --project ../.claude --yes", false);
    cli(
        h,
        "init --project . --import ../.claude/CLAUDE.md --yes",
        false,
    );
    fs::write(h.join("demo/guide.md"), "password=example").unwrap();
    cli(h, "init --project . --import guide.md --yes", false);
    assert!(!h.join(".oxrelay").exists());
    fs::write(h.join("demo/guide.md"), "test note").unwrap();
    cli(
        h,
        "init --project . --memory-name mine --target codex --import guide.md --yes",
        true,
    );
    assert!(!h.join(".claude-personal").exists());
    assert!(h.join(".codex-personal/AGENTS.md").is_file());
    assert!(cli(h, "handoff resume --all", true).contains("test note"));
    cli(h, "init --project ../.ai-memory-mine --yes", false);
}
#[test]
fn legacy_requires_opt_in_and_keeps_numbered_history() {
    let t = sandbox();
    let h = t.path();
    cli(h, "setup --profile personal --yes", true);
    cli(h, "project add --profile personal --yes", true);
    cli(
        h,
        "handoff capture --done original --next check --yes",
        true,
    );
    cli(h, "init --project . --yes", false);
    cli(h, "init --project . --migrate --yes", true);
    assert!(cli(h, "handoff show", true).contains("original"));
    assert!(h.join(".ai-memory/projects/demo/HANDOFF.md").is_file());
    cli(
        h,
        "handoff capture --done migrated --next check --yes",
        true,
    );
    assert!(cli(h, "handoff show 00000000000000000001", true).contains("original"));
}
#[test]
fn desktop_and_mcp_are_private_and_roll_back_on_conflict() {
    let t = sandbox();
    let h = t.path();
    let repo = h.join("demo");
    assert!(
        Command::new("git")
            .arg("init")
            .arg("-q")
            .current_dir(&repo)
            .status()
            .unwrap()
            .success()
    );
    let ignore = repo.join(".git/info/exclude");
    fs::write(&ignore, "# keep\n").unwrap();
    fs::write(repo.join(".gitignore"), "!AGENTS.override.md\n").unwrap();
    cli(h, "init --project . --desktop --mcp --yes", false);
    assert_eq!(fs::read_to_string(&ignore).unwrap(), "# keep\n");
    assert!(!repo.join(".mcp.json").exists());
    assert!(!h.join(".oxrelay/config.toml").exists());
    fs::write(repo.join(".gitignore"), "").unwrap();
    fs::write(repo.join(".mcp.json"), "existing").unwrap();
    cli(h, "init --project . --desktop --mcp --yes", true);
    assert_eq!(
        fs::read_to_string(repo.join(".mcp.json")).unwrap(),
        "existing"
    );
    for guide in ["AGENTS.override.md", "CLAUDE.local.md"] {
        let text = fs::read_to_string(repo.join(guide)).unwrap();
        assert!(text.contains("offer once to save a handoff"));
    }
    for path in [
        "AGENTS.override.md",
        "CLAUDE.local.md",
        ".codex/config.toml",
    ] {
        assert!(repo.join(path).is_file());
        assert!(
            Command::new("git")
                .args(["check-ignore", "-q", path])
                .current_dir(&repo)
                .status()
                .unwrap()
                .success()
        );
    }
}
#[test]
fn portable_choices_do_not_copy_paths_or_privileges() {
    let a = sandbox();
    let h = a.path();
    cli(
        h,
        "init --project . --preset advanced --focus rust,frontend --yes",
        true,
    );
    let rules = cli(h, "stack rules", true);
    for name in ["rtk", "rust-best-practices", "graphify", "impeccable"] {
        assert!(rules.contains(name));
    }
    cli(h, "export --setup", true);
    cli(h, "export --setup", false);
    let p = h.join("demo/oxrelay.setup.toml");
    let text = fs::read_to_string(&p).unwrap();
    assert!(!text.contains("demo") && !text.contains("work") && !text.contains("://"));
    let b = sandbox();
    let home = b.path();
    let target = home.join("demo/setup.toml");
    fs::write(
        &target,
        text.replace("mcp = false", "mcp = true")
            .replace("desktop = false", "desktop = true"),
    )
    .unwrap();
    cli(home, "init --from setup.toml --project . --yes", true);
    assert!(!home.join("demo/.mcp.json").exists());
    assert!(!home.join("demo/AGENTS.override.md").exists());
    assert!(cli(home, "stack rules", true).contains("rust-patterns"));
    fs::write(&target, format!("{text}\ncommand = 'unsupported'\n")).unwrap();
    cli(home, "init --from setup.toml --project . --yes", false);
    fs::write(&target, text.replace("graphify", "untrusted")).unwrap();
    cli(home, "init --from setup.toml --project . --yes", false);
    cli(home, "project remove --yes", true);
    cli(home, "stack rules", false);
}
#[test]
fn lite_custom_and_restricted_destinations() {
    let t = sandbox();
    let h = t.path();
    cli(h, "init --project . --preset lite --mcp --yes", false);
    cli(h, "init --project . --preset lite --yes", true);
    assert!(!cli(h, "stack rules", true).contains("rtk"));
    cli(
        h,
        "init --project . --preset custom --extensions caveman --yes",
        true,
    );
    let rules = cli(h, "stack rules", true);
    assert!(rules.contains("caveman") && !rules.contains("rtk"));
    cli(
        h,
        "init --project . --extensions caveman,caveman --yes",
        false,
    );
    cli(h, "stack install ponytail --yes", false);
    cli(h, "stack install graphify --yes", false);
    cli(h, "stack install rtk --target both --yes", false);
    cli(h, "stack install unknown --personal --yes", false);
}
#[test]
fn selective_context_is_bounded_and_task_specific() {
    let t = sandbox();
    let h = t.path();
    cli(h, "init --project . --brand example --yes", true);
    fs::write(
        h.join(".ai-memory/brands/example/design.md"),
        "design-marker",
    )
    .unwrap();
    fs::write(
        h.join(".ai-memory/personal/coding-style.md"),
        "é".repeat(300),
    )
    .unwrap();
    cli(
        h,
        "handoff capture --done checkpoint --next test --yes",
        true,
    );
    let out = cli(h, "handoff resume", true);
    assert!(out.contains("checkpoint") && !out.contains("design-marker"));
    let out = cli(h, "handoff resume --task design", true);
    assert!(out.contains("design-marker") && !out.contains("checkpoint"));
    let out = cli(h, "handoff resume --task coding --max-chars 128", true);
    assert!(
        out.contains("shortened")
            && out.matches('é').count() < 128
            && !out.contains("design-marker")
    );
    assert!(cli(h, "handoff resume --all", true).contains("design-marker"));
}
#[test]
fn managed_tool_rollback_preserves_binaries() {
    let t = sandbox();
    let h = t.path();
    let root = h.join(".oxrelay/tools/personal/rtk");
    let a = "a".repeat(40);
    let b = "b".repeat(40);
    let exe = root
        .join(&a)
        .join("bin")
        .join(format!("rtk{}", std::env::consts::EXE_SUFFIX));
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::write(&exe, "fixture").unwrap();
    let p = root.join("active.json");
    fs::write(&p, serde_json::to_vec(&[&a, &b]).unwrap()).unwrap();
    cli(h, "stack rollback rtk --dry-run", true);
    assert!(fs::read_to_string(&p).unwrap().contains(&b));
    cli(h, "stack rollback rtk --yes", true);
    assert!(!fs::read_to_string(&p).unwrap().contains(&b));
    cli(h, "stack rollback rtk --yes", true);
    assert!(exe.is_file());
    assert_eq!(fs::read_to_string(p).unwrap(), "[]");
}
#[test]
fn activation_tracks_selected_installed_skills_per_provider() {
    let t = sandbox();
    let h = t.path();
    let guide = h.join(".claude-personal/CLAUDE.md");
    fs::create_dir_all(guide.parent().unwrap()).unwrap();
    fs::write(&guide, "My instructions\r\n").unwrap();
    cli(
        h,
        "init --project . --preset custom --extensions ponytail,caveman --yes",
        true,
    );
    let text = fs::read_to_string(&guide).unwrap();
    assert!(text.starts_with("My instructions\r\n") && text.contains("project detect"));
    assert!(!text.contains("- ponytail"));
    let src = h.join("demo/sample");
    fs::create_dir(&src).unwrap();
    fs::write(
        src.join("SKILL.md"),
        "---\nname: ponytail\ndescription: Local example\n---\n",
    )
    .unwrap();
    let msg = cli(
        h,
        "skill add sample --profile personal --target claude --yes",
        true,
    );
    let tx = msg
        .split_whitespace()
        .find(|s| s.starts_with("tx-"))
        .unwrap();
    let text = fs::read_to_string(&guide).unwrap();
    assert!(
        text.starts_with("My instructions\r\n")
            && text.contains("- ponytail")
            && !text.contains("- caveman")
    );
    assert!(
        !fs::read_to_string(h.join(".codex-personal/AGENTS.md"))
            .unwrap()
            .contains("ponytail")
    );
    cli(h, "doctor", true);
    cli(h, &format!("rollback {tx} --yes"), true);
    assert!(!fs::read_to_string(&guide).unwrap().contains("- ponytail"));
}
#[test]
fn repair_is_scoped_and_preserves_text() {
    let t = sandbox();
    let h = t.path();
    cli(
        h,
        "init --project . --preset custom --extensions caveman --yes",
        true,
    );
    let dir = h.join(".codex-personal/skills/caveman");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        "---\nname: caveman\ndescription: example\n---\n",
    )
    .unwrap();
    let guide = h.join(".codex-personal/AGENTS.md");
    fs::write(&guide, "Keep this\n").unwrap();
    cli(h, "doctor", false);
    cli(h, "doctor --fix --profile work --yes", false);
    cli(h, "doctor --fix --dry-run", true);
    assert_eq!(fs::read_to_string(&guide).unwrap(), "Keep this\n");
    cli(h, "doctor --fix --yes", true);
    let first = fs::read_to_string(&guide).unwrap();
    assert!(first.starts_with("Keep this") && first.contains("- caveman"));
    cli(h, "doctor --fix --yes", true);
    assert_eq!(first, fs::read_to_string(&guide).unwrap());
    assert_eq!(
        fs::read_to_string(h.join(".claude/CLAUDE.md")).unwrap(),
        "work"
    );
    fs::write(&guide, "Keep\n<!-- oxrelay:activation:start -->").unwrap();
    cli(h, "doctor --fix --yes", false);
    assert_eq!(
        fs::read_to_string(&guide).unwrap(),
        "Keep\n<!-- oxrelay:activation:start -->"
    );
}
#[test]
fn dashboard_handles_noninteractive_input_without_writes() {
    let t = sandbox();
    assert!(cli(t.path(), "", true).contains("dashboard"));
    assert!(!t.path().join(".oxrelay").exists());
}
#[test]
fn chat_onboarding_detects_and_enrolls_only_after_approval() {
    let t = sandbox();
    let h = t.path();
    cli(h, "project detect", false);
    cli(h, "init --project ../other/demo --brand sample --yes", true);
    let out = cli(h, "project detect", true);
    assert!(out.contains("unregistered") && out.contains("Existing brands sample"));
    cli(h, "handoff resume", false);
    cli(h, "project onboard", false);
    cli(h, "project onboard --brand sample --dry-run", true);
    assert!(cli(h, "project detect", true).contains("unregistered"));
    cli(h, "project onboard --brand sample --yes", true);
    assert!(cli(h, "project detect", true).contains("registered profile=personal brand=sample"));
    cli(h, "handoff resume", true);
    assert_eq!(
        fs::read_to_string(h.join(".claude/CLAUDE.md")).unwrap(),
        "work"
    );
}
#[test]
fn resume_reports_handoff_age_and_newer_commits() {
    let t = sandbox();
    let h = t.path();
    cli(h, "init --project . --yes", true);
    cli(h, "handoff capture --done first --next check --yes", true);
    let out = cli(h, "handoff resume", true);
    assert!(out.contains("Saved less than a day ago.") && !out.contains("commit"));

    let git = |args: &[&str], date: &str| {
        let status = Command::new("git")
            .current_dir(h.join("demo"))
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(args)
            .env("GIT_COMMITTER_DATE", date)
            .status()
            .unwrap();
        assert!(status.success());
    };
    let commit = |name: &str, date: &str| {
        fs::write(h.join("demo").join(name), name).unwrap();
        git(&["add", name], date);
        git(&["commit", "-q", "--no-verify", "-m", name], date);
    };
    let now = std::time::SystemTime::now();
    let unix = |days: u64| {
        let time = now - std::time::Duration::from_secs(days * 86_400);
        let secs = time.duration_since(std::time::UNIX_EPOCH).unwrap();
        format!("@{} +0000", secs.as_secs())
    };
    git(&["init", "-q"], &unix(0));
    commit("before", &unix(5));
    let snapshot = h.join(".ai-memory/projects/demo/handoffs/00000000000000000001.md");
    fs::File::options()
        .write(true)
        .open(snapshot)
        .unwrap()
        .set_modified(now - std::time::Duration::from_secs(3 * 86_400 + 60))
        .unwrap();
    assert!(cli(h, "handoff resume", true).contains("Saved 3 days ago.\n"));
    commit("after", &unix(1));
    let out = cli(h, "handoff resume", true);
    assert!(out.contains("Saved 3 days ago. 1 commit since then, verify it before relying on it."));
    commit("later", &unix(0));
    assert!(cli(h, "handoff resume", true).contains("2 commits since then"));
}
