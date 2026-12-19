use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub mod catalog;
pub mod context;
mod transaction;
pub use transaction::{Operation, Plan, history, rollback};
pub use transaction::{lock as transaction_lock, rollback_personal_skill};

pub fn slug(s: &str) -> Result<()> {
    ensure!(
        (1..=64).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !s.starts_with('-')
            && !s.ends_with('-')
            && !s.contains("--")
            && !matches!(s, "con" | "prn" | "aux" | "nul")
            && !(s.len() == 4
                && (s.starts_with("com") || s.starts_with("lpt"))
                && s.as_bytes()[3].is_ascii_digit()),
        "invalid name {s:?}, use lowercase letters, digits and single hyphens"
    );
    Ok(())
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

/// Refuse redirected directories, including broken Windows junctions.
pub fn check_path(path: &Path) -> Result<()> {
    for part in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        match part.symlink_metadata() {
            Ok(m) => ensure!(!linked(&m), "link or reparse point: {}", part.display()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
pub fn save_new(path: &Path, value: &impl Serialize) -> Result<()> {
    check_path(path)?;
    let parent = path.parent().context("missing parent")?;
    fs::create_dir_all(parent)?;
    let mut f = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut f, value)?;
    f.flush()?;
    f.as_file().sync_all()?;
    f.persist_noclobber(path)
        .with_context(|| format!("cannot create {}", path.display()))?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Home(pub PathBuf);
impl Home {
    /// Classify by canonical provider home, including homes not registered yet.
    /// Local paths must not bypass the profile boundary of registry:NAME.
    pub fn source_path(&self, profile: &str, input: &Path) -> Result<PathBuf> {
        check_path(&std::path::absolute(input)?)?;
        let source = input.canonicalize()?;
        let home = self.0.canonicalize()?;
        let real = std::env::home_dir().and_then(|p| p.canonicalize().ok());
        for base in std::iter::once(&home).chain(real.as_ref().filter(|p| *p != &home)) {
            let Ok(rel) = source.strip_prefix(base) else {
                continue;
            };
            let mut parts = rel.iter().map(|s| s.to_string_lossy().to_ascii_lowercase());
            let first = parts.next().unwrap_or_default();
            ensure!(
                !first.starts_with(".ai-memory-"),
                "protected source directory"
            );
            let owner = match first.as_str() {
                ".claude" | ".codex" => Some("work".to_owned()),
                ".oxrelay" if parts.next().as_deref() == Some("catalog") => parts.next(),
                ".ai-memory" | ".oxrelay" | ".ssh" | ".agents" | "" => {
                    bail!("protected source directory")
                }
                _ => first
                    .strip_prefix(".claude-")
                    .or_else(|| first.strip_prefix(".codex-"))
                    .map(str::to_owned),
            };
            if let Some(owner) = owner {
                ensure!(
                    base == &home && owner == profile && profile != "project",
                    "cross-profile source refused"
                );
            }
        }
        Ok(source)
    }
    pub fn state(&self) -> PathBuf {
        self.0.join(".oxrelay")
    }
    pub fn profiles(&self) -> PathBuf {
        self.state().join("profiles")
    }
    pub fn register(&self, name: &str) -> Result<()> {
        slug(name)?;
        ensure!(
            name != "project",
            "project is reserved for the current directory"
        );
        save_new(&self.profiles().join(format!("{name}.json")), &name)
    }
    pub fn names(&self) -> Result<Vec<String>> {
        let dir = self.profiles();
        check_path(&dir)?;
        let mut names = vec![];
        if dir.try_exists()? {
            for entry in fs::read_dir(dir)? {
                let path = entry?.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                check_path(&path)?;
                let name: String = serde_json::from_slice(&fs::read(&path)?)?;
                slug(&name)?;
                ensure!(
                    path == self.profiles().join(format!("{name}.json")),
                    "profile mismatch"
                );
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }
    pub fn roots(&self, profile: &str) -> Result<[PathBuf; 2]> {
        slug(profile)?;
        let suffix = if profile == "work" {
            String::new()
        } else {
            format!("-{profile}")
        };
        Ok(["claude", "codex"].map(|agent| self.0.join(format!(".{agent}{suffix}"))))
    }
}

#[derive(Deserialize)]
struct Metadata {
    name: String,
    description: String,
}

pub fn skill_name(dir: &Path) -> Result<String> {
    let path = dir.join("SKILL.md");
    check_path(&path)?;
    ensure!(path.is_file(), "missing SKILL.md at {}", dir.display());
    let text = fs::read_to_string(path)?.replace("\r\n", "\n");
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    ensure!(lines.next() == Some("---"), "missing YAML front matter");
    let mut header = String::new();
    for line in lines {
        if line == "---" {
            let meta: Metadata = serde_yaml_ng::from_str(&header)?;
            slug(&meta.name)?;
            ensure!(!meta.description.trim().is_empty(), "empty description");
            return Ok(meta.name);
        }
        header.push_str(line);
        header.push('\n');
    }
    bail!("unclosed YAML front matter")
}

// Hash relative paths and contents. Never traverse links or copy special files.
fn tree(root: &Path, copy: Option<&Path>) -> Result<String> {
    fn walk(dir: &Path, copy: Option<&Path>, h: &mut blake3::Hasher) -> Result<()> {
        let mut entries = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let m = p.symlink_metadata()?;
            ensure!(!linked(&m), "linked entry {}", p.display());
            let name = e.file_name();
            let s = name.to_str().context("non-UTF8 filename")?;
            ensure!(
                !matches!(
                    s.to_ascii_lowercase().as_str(),
                    ".git" | ".env" | "auth.json" | "credentials.json" | "id_rsa" | "id_ed25519"
                ) && !s.to_ascii_lowercase().starts_with(".env."),
                "excluded file {s}"
            );
            let dst = copy.map(|d| d.join(&name));
            h.update(&(s.len() as u64).to_le_bytes());
            h.update(s.as_bytes());
            if m.is_dir() {
                h.update(b"d");
                if let Some(d) = &dst {
                    fs::create_dir(d)?;
                }
                walk(&p, dst.as_deref(), h)?;
            } else {
                ensure!(m.is_file(), "special file {}", p.display());
                h.update(b"f");
                let mut file = fs::File::open(&p)?;
                let mut digest = blake3::Hasher::new();
                std::io::copy(&mut file, &mut digest)?;
                h.update(digest.finalize().as_bytes());
                if let Some(d) = dst {
                    fs::copy(p, d)?;
                }
            }
        }
        Ok(())
    }
    check_path(root)?;
    let mut h = blake3::Hasher::new();
    walk(root, copy, &mut h)?;
    Ok(h.finalize().to_hex().to_string())
}

pub fn inspect(roots: &[PathBuf], doctor: bool) -> Result<usize> {
    let mut issues = 0;
    let mut seen = BTreeMap::new();
    for root in roots {
        println!("{}", root.display());
        for kind in ["skills", "agents"] {
            let dir = root.join(kind);
            if let Err(e) = check_path(&dir) {
                println!("  ! {e}");
                issues += 1;
                continue;
            }
            if !dir.try_exists()? {
                continue;
            }
            let mut entries = fs::read_dir(&dir)?.collect::<std::io::Result<Vec<_>>>()?;
            entries.sort_by_key(|e| e.file_name());
            for e in entries {
                let p = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                if linked(&p.symlink_metadata()?) {
                    println!("  ! {kind}/{name} [link, skipped]");
                    issues += 1;
                    continue;
                }
                if kind == "agents" {
                    if p.is_file() {
                        println!("  agent  {name}");
                    }
                    continue;
                }
                if !p.is_dir() {
                    continue;
                }
                if name == "synced"
                    && root
                        .file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with(".claude"))
                    && !p.join("SKILL.md").try_exists()?
                    && fs::read_dir(&p)?
                        .flatten()
                        .any(|e| e.file_name().to_string_lossy().starts_with(".bucket-"))
                {
                    println!("  provider-managed synced directory (skipped)");
                    continue;
                }
                println!("  skill  {name}");
                if doctor {
                    match skill_name(&p).and_then(|n| {
                        ensure!(n == name, "folder and skill name differ");
                        tree(&p, None)
                    }) {
                        Err(e) => {
                            println!("    ! {e}");
                            issues += 1;
                        }
                        Ok(hash) => {
                            if let Some(prev) = seen.insert(name, hash.clone())
                                && prev != hash
                            {
                                println!("    ! conflicting copies");
                                issues += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(issues)
}
