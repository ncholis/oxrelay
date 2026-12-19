use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

struct Fixture {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().canonicalize().unwrap();
        let root = home.join("test project");
        fs::create_dir(&root).unwrap();
        let s = Self {
            _tmp: tmp,
            home,
            root,
        };
        s.git("init -q");
        s.git("config user.name Tester");
        s.git("config user.email sample@example.org");
        s.cli("setup --profile personal --yes", true);
        s.cli("repo init --yes", false);
        s.cli("project add --profile personal --yes", true);
        s
    }
    fn git(&self, args: &str) -> String {
        let o = Command::new("git")
            .current_dir(&self.root)
            .args(args.split_whitespace())
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "{args} {:?}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8(o.stdout).unwrap().trim().to_owned()
    }
    fn cmd(&self, args: &str) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_oxrelay"));
        cmd.current_dir(&self.root)
            .arg("--home")
            .arg(&self.home)
            .args(args.split_whitespace())
            .stdin(Stdio::null());
        cmd
    }
    fn cli(&self, args: &str, ok: bool) {
        let out = self.cmd(args).output().unwrap();
        assert_eq!(
            out.status.success(),
            ok,
            "{args} {:?}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn init_and_hook_do_not_clobber_files() {
    let s = Fixture::new();
    s.cli("repo init --dry-run", true);
    assert!(!s.root.join("README.md").exists());
    fs::write(s.root.join("README.md"), "existing").unwrap();
    s.cli("repo init --yes", true);
    assert_eq!(
        fs::read_to_string(s.root.join("README.md")).unwrap(),
        "existing"
    );
    s.cli("repo audit", true);
    s.cli("repo hook --dry-run", true);
    assert!(!s.root.join(".git/hooks/pre-push").exists());
    s.cli("repo hook --yes", true);
    s.cli("repo hook --yes", false);
    s.cli("project remove --yes", true);
    s.cli("repo preflight", false);
}
#[test]
fn sync_requires_same_profile_and_a_clean_replacement() {
    let s = Fixture::new();
    let src = s.home.join("templates");
    fs::create_dir_all(src.join(".github")).unwrap();
    fs::write(src.join("SECURITY.md"), "first").unwrap();
    fs::write(src.join(".github/FUNDING.yml"), "ko_fi: example").unwrap();
    s.cli("repo sync --from ../templates --yes", false);
    s.cli("project add ../templates --profile personal --yes", true);
    s.cli("repo sync --from ../templates --yes", true);
    assert!(!s.root.join(".github/FUNDING.yml").exists());
    s.git("add SECURITY.md");
    s.git("commit -qm first");
    fs::write(src.join("SECURITY.md"), "second").unwrap();
    s.cli("repo sync --from ../templates --funding --yes", true);
    assert!(s.root.join(".github/FUNDING.yml").is_file());
    let file = s.root.join("SECURITY.md");
    assert_eq!(fs::read_to_string(&file).unwrap(), "first");
    s.cli("repo sync --from ../templates --replace --yes", true);
    assert_eq!(fs::read_to_string(&file).unwrap(), "second");
    fs::write(&file, "custom").unwrap();
    s.cli("repo sync --from ../templates --replace --yes", false);
    assert_eq!(fs::read_to_string(&file).unwrap(), "custom");
    s.cli("profile create other", true);
    fs::create_dir(s.home.join("other")).unwrap();
    s.cli("project add ../other --profile other --yes", true);
    s.cli("repo sync --from ../other --yes", false);
}
#[test]
fn preflight_catches_a_deleted_secret_in_outgoing_history() {
    let s = Fixture::new();
    fs::write(s.root.join(".env"), "synthetic").unwrap();
    s.git("add -f .env");
    s.cli("repo preflight", false);
    s.git("commit -qm first");
    s.git("rm .env");
    s.git("commit -qm second");
    s.cli("repo preflight", true);
    let mut child = s
        .cmd("repo preflight --push")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        "refs/heads/main {} refs/heads/main {}",
        s.git("rev-parse HEAD"),
        "0".repeat(40)
    )
    .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("potentially private"));
}
#[test]
fn accounts_never_accept_paths_or_claude() {
    let s = Fixture::new();
    s.cli(
        "run --profile personal --target codex --account ../work -- --version",
        false,
    );
    s.cli(
        "run --profile personal --target claude --account other -- --version",
        false,
    );
    assert!(!s.home.join(".codex-personal/accounts").exists());
}
