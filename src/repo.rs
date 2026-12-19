use super::{Flags, Home};
use anyhow::{Context, Result, ensure};
use oxrelay::{
    check_path,
    context::{Store, projects},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

const DOCS: &[&str] = &[
    "CONTRIBUTING.md",
    "SECURITY.md",
    "CODE_OF_CONDUCT.md",
    "SUPPORT.md",
    ".github/PULL_REQUEST_TEMPLATE.md",
    ".github/ISSUE_TEMPLATE/bug.yml",
    ".github/ISSUE_TEMPLATE/feature.yml",
    ".github/ISSUE_TEMPLATE/config.yml",
];
const FUNDING: &str = ".github/FUNDING.yml";

#[derive(clap::Subcommand)]
pub enum Repo {
    /// Create missing README, changelog and ignore files
    Init(Flags),
    /// Report local community documents and unsafe tracked paths
    Audit,
    /// Copy selected community files from another registered root
    Sync {
        #[arg(long)]
        from: PathBuf,
        /// Also include sponsorship and support links
        #[arg(long)]
        funding: bool,
        /// Replace differing tracked files only when clean in Git
        #[arg(long)]
        replace: bool,
        #[command(flatten)]
        flags: Flags,
    },
    /// Reject sensitive tracked paths and whitespace errors
    Preflight {
        /// Check paths changed in outgoing commits from Git's pre-push input
        #[arg(long)]
        push: bool,
    },
    /// Install a local pre-push check without overwriting hooks
    Hook(Flags),
}

fn git(args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("git")
        .args(args)
        .output()
        .context("Git is required")?;
    ensure!(
        out.status.success(),
        "git {} failed, check repository state",
        args[0]
    );
    Ok(out.stdout)
}

fn sensitive(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let parts = lower.split(['/', '\\']);
    parts.clone().any(|p| {
        matches!(
            p,
            ".ssh"
                | ".oxrelay"
                | "graphify-out"
                | ".graphify"
                | "id_rsa"
                | "id_ed25519"
                | "auth.json"
                | "credentials.json"
                | ".mcp.json"
                | ".env"
        ) || (p.starts_with(".env.") && p != ".env.example")
            || [".pem", ".key", ".p12", ".pfx"]
                .iter()
                .any(|x| p.ends_with(x))
    }) || lower.ends_with(".codex/config.toml")
        || lower.ends_with(".claude/settings.local.json")
}
fn scan_paths(files: &[u8]) -> Result<()> {
    let count = files
        .split(|x| *x == 0)
        .filter(|p| sensitive(&String::from_utf8_lossy(p)))
        .count();
    ensure!(
        count == 0,
        "{count} potentially private tracked paths, review the index"
    );
    Ok(())
}

fn outgoing() -> Result<()> {
    for line in std::io::stdin().lines() {
        let line = line?;
        let fields: Vec<_> = line.split_whitespace().collect();
        ensure!(fields.len() == 4, "invalid pre-push input");
        let (local, remote) = (fields[1], fields[3]);
        for id in [local, remote] {
            ensure!(
                matches!(id.len(), 40 | 64) && id.bytes().all(|x| x.is_ascii_hexdigit()),
                "invalid object ID"
            );
        }
        if local.bytes().all(|b| b == b'0') {
            continue;
        }
        let tip = format!("{local}^{{commit}}");
        let range = if remote.bytes().all(|b| b == b'0') {
            tip
        } else {
            format!("{remote}..{tip}")
        };
        scan_paths(&git(&[
            "log",
            "-m",
            "--root",
            "--no-renames",
            "--diff-filter=ACMT",
            "--format=",
            "--name-only",
            "-z",
            &range,
            "--",
        ])?)?;
    }
    Ok(())
}

fn scan() -> Result<()> {
    scan_paths(&git(&["ls-files", "-z"])?)?;
    git(&["diff", "--cached", "--check"])?;
    git(&["diff", "--check"])?;
    println!(
        "Index paths and whitespace checked. Review outgoing history and contents separately."
    );
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>> {
    check_path(path)?;
    let meta = path.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= 256 * 1024,
        "expected a small regular file"
    );
    let bytes = fs::read(path)?;
    ensure!(!bytes.contains(&0), "binary template");
    std::str::from_utf8(&bytes)?;
    Ok(bytes)
}
fn tracked_clean(name: &str) -> Result<()> {
    git(&["ls-files", "--error-unmatch", "--", name])?;
    let committed = git(&["show", &format!("HEAD:{name}")])?;
    let data = read(Path::new(name))?;
    let normalize = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n");
    ensure!(
        normalize(&data) == normalize(&committed)
            && git(&["status", "--porcelain", "--", name])?.is_empty(),
        "local changes at {name}"
    );
    Ok(())
}

struct Change {
    name: &'static str,
    before: Option<Vec<u8>>,
    data: Vec<u8>,
}
fn apply(files: Vec<(&'static str, Vec<u8>)>, replace: bool, flags: Flags) -> Result<()> {
    let mut changes = vec![];
    for (name, data) in files {
        let p = Path::new(name);
        check_path(p)?;
        let before = if p.try_exists()? {
            let old = read(p)?;
            if old == data || !replace {
                println!("Keep {name}");
                continue;
            }
            tracked_clean(name)?;
            Some(old)
        } else {
            None
        };
        println!(
            "{} {name}  {}",
            if before.is_some() {
                "Replace"
            } else {
                "Create"
            },
            blake3::hash(&data)
        );
        changes.push(Change { name, before, data });
    }
    if changes.is_empty() || !flags.approved()? {
        return Ok(());
    }
    for Change { name, before, data } in changes {
        let p = Path::new(name);
        check_path(p)?;
        let parent = p
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let mut staged = tempfile::NamedTempFile::new_in(parent)?;
        staged.write_all(&data)?;
        staged.as_file().sync_all()?;
        if let Some(old) = before {
            tracked_clean(name)?;
            ensure!(read(p)? == old, "file changed since preview");
            staged.persist(p)?;
        } else {
            staged.persist_noclobber(p)?;
        }
        println!("Wrote {name}");
    }
    Ok(())
}
impl Repo {
    pub fn run(self, home: &Home) -> Result<()> {
        let project = Store::open(home)?.project;
        ensure!(
            git(&["rev-parse", "--show-prefix"])?
                .iter()
                .all(|c| matches!(c, b'\r' | b'\n')),
            "run at the Git root"
        );
        match self {
            Self::Audit => {
                for name in ["README.md", "LICENSE", "CHANGELOG.md", FUNDING]
                    .iter()
                    .chain(DOCS)
                {
                    let p = Path::new(name);
                    check_path(p)?;
                    println!("{} {name}", if p.is_file() { "present" } else { "missing" });
                }
                scan()
            }
            Self::Preflight { push } => {
                if push {
                    outgoing()?;
                }
                scan()
            }
            Self::Init(flags) => {
                let name = project
                    .root
                    .file_name()
                    .context("missing name")?
                    .to_string_lossy();
                ensure!(!name.chars().any(char::is_control), "invalid name");
                apply(vec![("README.md",format!("# {name}\n").into_bytes()),
                    ("CHANGELOG.md",b"# Changes\n\n## Unreleased\n".to_vec()),
                    (".gitignore",b"graphify-out/\n.graphify/\n.oxrelay/\n.mcp.json\n.codex/config.toml\n.claude/settings.local.json\n.env\n.env.*\n!.env.example\n*.pem\n*.key\n".to_vec())],false,flags)
            }
            Self::Sync {
                from,
                funding,
                replace,
                flags,
            } => {
                let from = std::path::absolute(from)?;
                check_path(&from)?;
                let root = from.canonicalize()?;
                ensure!(
                    root != project.root
                        && projects(home)?
                            .iter()
                            .any(|p| p.root == root && p.profile == project.profile),
                    "expected a separate registered source in the same profile"
                );
                println!("Templates from {}", root.display());
                let mut files = vec![];
                for &name in DOCS.iter().chain([&FUNDING]) {
                    if !funding && matches!(name, FUNDING | "SUPPORT.md") {
                        continue;
                    }
                    let path = root.join(name);
                    check_path(&path)?;
                    if path.try_exists()? {
                        let data = read(&path)?;
                        oxrelay::context::review(std::str::from_utf8(&data)?)?;
                        files.push((name, data));
                    }
                }
                ensure!(!files.is_empty(), "no supported templates");
                apply(files, replace, flags)
            }
            Self::Hook(flags) => {
                let path = Path::new(".git/hooks/pre-push");
                check_path(path)?;
                ensure!(
                    Path::new(".git").is_dir() && !path.try_exists()?,
                    "requires a standard Git directory and a missing pre-push hook"
                );
                let config = Command::new("git")
                    .args(["config", "--get", "core.hooksPath"])
                    .output()?;
                ensure!(config.status.code() == Some(1), "custom Git hooks path");
                println!("Create .git/hooks/pre-push to run oxrelay repo preflight from PATH");
                if flags.approved()? {
                    fs::create_dir_all(".git/hooks")?;
                    let mut file = tempfile::NamedTempFile::new_in(".git/hooks")?;
                    file.write_all(b"#!/bin/sh\nexec oxrelay repo preflight --push\n")?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        file.as_file()
                            .set_permissions(fs::Permissions::from_mode(0o755))?;
                    }
                    file.persist_noclobber(path)?;
                }
                Ok(())
            }
        }
    }
}
