use crate::{Home, check_path, save_new, slug};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    time::UNIX_EPOCH,
};

const LIMIT: u64 = 256 * 1024;

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct Project {
    pub root: PathBuf,
    pub profile: String,
    pub brand: Option<String>,
}

fn key(path: &Path) -> String {
    blake3::hash(path.as_os_str().as_encoded_bytes())
        .to_hex()
        .to_string()
}

fn registry(home: &Home) -> PathBuf {
    home.state().join("registry")
}
pub fn record(home: &Home, root: &Path) -> PathBuf {
    registry(home).join(format!("{}.json", key(root)))
}

fn validate(home: &Home, p: &Project) -> Result<()> {
    slug(&p.profile)?;
    ensure!(
        p.profile != "work" && p.profile != "project",
        "work and project profiles cannot share memory"
    );
    ensure!(
        home.names()?.contains(&p.profile),
        "register the profile first"
    );
    if let Some(b) = &p.brand {
        slug(b)?;
    }
    check_root(home, &p.root)
}

pub fn check_root(home: &Home, root: &Path) -> Result<()> {
    ensure!(
        root.is_absolute() && root.parent().is_some(),
        "invalid project root"
    );
    let user = home.0.canonicalize()?;
    let real = std::env::home_dir().and_then(|p| p.canonicalize().ok());
    for base in std::iter::once(&user).chain(real.as_ref()) {
        ensure!(!base.starts_with(root), "protected directory");
        if let Ok(relative) = root.strip_prefix(base) {
            let first = relative
                .iter()
                .next()
                .context("protected directory")?
                .to_string_lossy()
                .to_ascii_lowercase();
            ensure!(
                !matches!(
                    first.as_str(),
                    ".ai-memory" | ".oxrelay" | ".claude" | ".codex" | ".ssh" | ".agents"
                ) && !first.starts_with(".ai-memory-")
                    && !first.starts_with(".claude-")
                    && !first.starts_with(".codex-"),
                "protected directory"
            );
        }
    }
    Ok(())
}

pub fn registration(
    home: &Home,
    path: &Path,
    profile: String,
    brand: Option<String>,
) -> Result<Project> {
    let abs = std::path::absolute(path)?;
    check_path(&abs)?;
    ensure!(abs.is_dir(), "project directory missing");
    let p = Project {
        root: abs.canonicalize()?,
        profile,
        brand,
    };
    validate(home, &p)?;
    let path = record(home, &p.root);
    check_path(&path)?;
    ensure!(!path.try_exists()?, "project already registered");
    Ok(p)
}

pub fn register(home: &Home, p: &Project) -> Result<()> {
    validate(home, p)?;
    check_path(&p.root)?;
    ensure!(p.root.canonicalize()? == p.root, "project root changed");
    save_new(&record(home, &p.root), p)
}

fn read_project(home: &Home, path: &Path) -> Result<Project> {
    check_path(path)?;
    ensure!(
        path.is_file(),
        "unregistered directory, run project add from the intended project root"
    );
    let p: Project = serde_json::from_slice(&fs::read(path)?)?;
    validate(home, &p)?;
    ensure!(record(home, &p.root) == path, "project record mismatch");
    Ok(p)
}

pub fn projects(home: &Home) -> Result<Vec<Project>> {
    let dir = registry(home);
    check_path(&dir)?;
    let mut items = vec![];
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "json") {
                items.push(read_project(home, &path)?);
            }
        }
    }
    items.sort_by(|a, b| a.root.cmp(&b.root));
    Ok(items)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    memory: Memory,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Memory {
    backend: String,
    root: String,
    profile: String,
}

pub fn memory_base(home: &Home, root: &str) -> Result<PathBuf> {
    if root != "~/.ai-memory" {
        slug(
            root.strip_prefix("~/.ai-memory-")
                .context("use ~/.ai-memory or ~/.ai-memory-NAME")?,
        )?;
    }
    let base = home.0.join(&root[2..]);
    check_path(&base)?;
    Ok(base)
}

pub fn configured_root(home: &Home) -> Result<Option<String>> {
    let config = home.state().join("config.toml");
    check_path(&config)?;
    if !config.try_exists()? {
        return Ok(None);
    }
    let cfg = toml::from_str::<Config>(&fs::read_to_string(config)?)?.memory;
    ensure!(
        cfg.backend == "markdown" && cfg.profile == "personal",
        "unsupported memory configuration"
    );
    Ok(Some(cfg.root))
}
fn markdown(home: &Home, project: &Project) -> Result<Option<(PathBuf, PathBuf)>> {
    let Some(root) = configured_root(home)? else {
        return Ok(None);
    };
    if project.profile != "personal" {
        return Ok(None);
    }
    let base = memory_base(home, &root)?;
    let index = base.join("projects.json");
    check_path(&index)?;
    let paths: std::collections::BTreeMap<String, PathBuf> =
        serde_json::from_slice(&fs::read(index).context("missing memory projects.json")?)?;
    let mut matches = paths.iter().filter(|(_, path)| **path == project.root);
    let (name, _) = matches
        .next()
        .context("root missing from memory projects.json")?;
    ensure!(matches.next().is_none(), "ambiguous memory mapping");
    if name != ".github" {
        slug(name)?;
    }
    let local = base.join("projects").join(name);
    check_path(&local)?;
    Ok(Some((base, local)))
}

pub struct Store {
    markdown_dir: Option<PathBuf>,
    pub project: Project,
    base: PathBuf,
}
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum Scope {
    Project,
    Brand,
    Global,
}
impl Scope {
    pub fn label(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Brand => "brand",
            Self::Global => "global",
        }
    }
}

pub fn review(text: &str) -> Result<()> {
    ensure!(
        !text.trim().is_empty() && text.len() <= LIMIT as usize,
        "expected nonempty Markdown up to 256 KiB"
    );
    ensure!(
        !text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r')),
        "control character in note"
    );
    let lower = text.to_ascii_lowercase();
    ensure!(
        !text.as_bytes().windows(20).any(|w| w.starts_with(b"AKIA")
            && w[4..]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())),
        "possible access key, review the source"
    );
    ensure!(
        ![
            "private key-----",
            "ssh-rsa ",
            "ssh-ed25519 ",
            "authorization: bearer ",
            "ghp_",
            "github_pat_",
            "sk-proj-",
            "sk-ant-",
            "/.ssh/",
            "\\.ssh\\"
        ]
        .iter()
        .any(|s| lower.contains(s)),
        "possible credential or SSH material, review the source"
    );
    for line in lower.lines() {
        if let Some((name, value)) = line.split_once(['=', ':']) {
            let n = name.trim_end_matches([' ', '"', '\'']);
            ensure!(
                value.trim().is_empty()
                    || ![
                        "token",
                        "secret",
                        "password",
                        "passwd",
                        "api_key",
                        "api-key",
                        "apikey",
                        "access_key"
                    ]
                    .iter()
                    .any(|s| n.ends_with(s)),
                "possible credential assignment, review the source"
            );
        }
    }
    Ok(())
}

fn read_note(path: &Path) -> Result<String> {
    check_path(path)?;
    ensure!(path.is_file(), "missing Markdown file");
    let mut text = String::new();
    fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_string(&mut text)?;
    review(&text)?;
    Ok(text)
}

fn write_note(path: &Path, text: &str) -> Result<()> {
    review(text)?;
    check_path(path)?;
    let dir = path.parent().context("missing parent")?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(text.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path)
        .context("cannot write note, existing files are never replaced")?;
    Ok(())
}

fn entries(dir: &Path, skip_latest: bool) -> Result<Vec<String>> {
    check_path(dir)?;
    let mut ids = vec![];
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            check_path(&path)?;
            if path.extension().is_some_and(|e| e == "md") {
                let id = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .context("invalid filename")?;
                if skip_latest && id == "HANDOFF" {
                    continue;
                }
                slug(id)?;
                ids.push(id.to_owned());
            }
        }
    }
    ids.sort();
    Ok(ids)
}

impl Store {
    /// Revoke this root without destroying any saved notes.
    pub fn unregister(self, home: &Home) -> Result<()> {
        Self::revoke(&self.project, home)
    }
    pub fn revoke(project: &Project, home: &Home) -> Result<()> {
        let path = record(home, &project.root);
        ensure!(
            read_project(home, &path)? == *project,
            "registration changed"
        );
        fs::remove_file(path)?;
        Ok(())
    }
    pub fn current(home: &Home) -> Result<Project> {
        let cwd = std::env::current_dir()?;
        check_path(&cwd)?;
        let root = cwd.canonicalize()?;
        let project = read_project(home, &record(home, &root))?;
        ensure!(project.root == root, "project mismatch");
        Ok(project)
    }
    pub fn legacy(home: &Home, project: Project) -> Result<Self> {
        ensure!(
            read_project(home, &record(home, &project.root))? == project,
            "registration changed"
        );
        let base = home.state().join("context").join(&project.profile);
        check_path(&base)?;
        Ok(Self {
            project,
            base,
            markdown_dir: None,
        })
    }
    pub fn open(home: &Home) -> Result<Self> {
        let project = Self::current(home)?;
        if let Some((base, local)) = markdown(home, &project)? {
            return Ok(Self {
                project,
                base,
                markdown_dir: Some(local),
            });
        }
        let base = home.state().join("context").join(&project.profile);
        check_path(&base)?;
        Ok(Self {
            project,
            base,
            markdown_dir: None,
        })
    }
    fn local(&self) -> PathBuf {
        self.markdown_dir
            .clone()
            .unwrap_or_else(|| self.base.join("projects").join(key(&self.project.root)))
    }
    fn dir(&self, scope: Scope) -> Result<PathBuf> {
        Ok(match scope {
            Scope::Project if self.markdown_dir.is_some() => self.local(),
            Scope::Global if self.markdown_dir.is_some() => self.base.join("personal"),
            Scope::Project => self.local().join("notes"),
            Scope::Global => self.base.join("global"),
            Scope::Brand => self.base.join("brands").join(
                self.project
                    .brand
                    .as_ref()
                    .context("project has no registered brand")?,
            ),
        })
    }
    pub fn scopes(&self) -> Vec<Scope> {
        let mut scopes = vec![Scope::Project, Scope::Global];
        if self.project.brand.is_some() {
            scopes.push(Scope::Brand)
        }
        scopes
    }
    pub fn ids(&self, scope: Scope) -> Result<Vec<String>> {
        entries(
            &self.dir(scope)?,
            self.markdown_dir.is_some() && matches!(scope, Scope::Project),
        )
    }
    fn note(&self, scope: Scope, name: &str) -> Result<PathBuf> {
        slug(name)?;
        ensure!(
            self.markdown_dir.is_none() || !matches!(scope, Scope::Project) || name != "handoff",
            "reserved handoff name"
        );
        Ok(self.dir(scope)?.join(format!("{name}.md")))
    }
    pub fn read(&self, scope: Scope, name: &str) -> Result<String> {
        read_note(&self.note(scope, name)?)
    }
    pub fn add(&self, scope: Scope, name: &str, text: &str) -> Result<()> {
        write_note(&self.note(scope, name)?, text)
    }
    pub fn input(&self, path: &Path) -> Result<String> {
        Self::review_input(&self.project, path)
    }
    pub fn review_input(project: &Project, path: &Path) -> Result<String> {
        ensure!(
            path.extension().is_some_and(|e| e == "md"),
            "select one Markdown file"
        );
        let abs = std::path::absolute(path)?;
        check_path(&abs)?;
        let resolved = abs.canonicalize()?;
        ensure!(
            resolved.starts_with(&project.root),
            "only reviewed Markdown inside this project can be imported"
        );
        for part in resolved.strip_prefix(&project.root)?.iter() {
            let name = part.to_string_lossy().to_ascii_lowercase();
            ensure!(
                !matches!(
                    name.as_str(),
                    ".git" | ".ssh" | ".agents" | ".claude" | ".codex" | ".oxrelay" | ".ai-memory"
                ),
                "protected project path"
            );
        }
        read_note(&resolved)
    }
    fn handoffs(&self) -> PathBuf {
        self.local().join("handoffs")
    }
    pub fn history(&self) -> Result<Vec<String>> {
        entries(&self.handoffs(), false)
    }
    pub fn handoff(&self, text: &str) -> Result<String> {
        let _guard = self
            .markdown_dir
            .as_ref()
            .map(|dir| crate::transaction::lock(dir))
            .transpose()?;
        let last = self
            .history()?
            .pop()
            .map(|s| s.parse::<u64>())
            .transpose()?
            .unwrap_or(0);
        let id = format!("{:020}", last.checked_add(1).context("handoff overflow")?);
        let snapshot = self.handoffs().join(format!("{id}.md"));
        if let Some(dir) = &self.markdown_dir {
            review(text)?;
            let latest = dir.join("HANDOFF.md");
            check_path(&latest)?;
            ensure!(
                !latest.try_exists()? || self.show(None)? == read_note(&latest)?,
                "HANDOFF.md differs from latest snapshot, review it before saving"
            );
            let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
            tmp.write_all(text.as_bytes())?;
            tmp.as_file().sync_all()?;
            write_note(&snapshot, text)?;
            if let Err(err) = tmp.persist(latest) {
                fs::remove_file(snapshot)
                    .context("latest view failed, snapshot rollback failed")?;
                return Err(err.into());
            }
        } else {
            write_note(&snapshot, text)?;
        }
        Ok(id)
    }
    /// Say how old the latest handoff is and how many commits came after it.
    // shortcut: age is the snapshot's modified time, store it in the note if copies reset it.
    pub fn freshness(&self) -> Result<String> {
        let id = self.history()?.pop().context("no handoff yet")?;
        let saved = fs::metadata(self.handoffs().join(format!("{id}.md")))?.modified()?;
        let mut out = match saved.elapsed().unwrap_or_default().as_secs() / 86_400 {
            0 => "Saved less than a day ago.".to_string(),
            1 => "Saved 1 day ago.".into(),
            days => format!("Saved {days} days ago."),
        };
        let after = saved.duration_since(UNIX_EPOCH)?.as_secs() + 1;
        // Outside Git, or before the first commit, only the age is known.
        let commits = Command::new("git")
            .current_dir(&self.project.root)
            .args(["rev-list", "--count", &format!("--max-age={after}")])
            .args(["HEAD", "--", "."])
            .output()
            .ok()
            .filter(|git| git.status.success())
            .and_then(|git| String::from_utf8(git.stdout).ok())
            .and_then(|count| count.trim().parse::<u64>().ok())
            .unwrap_or(0);
        if commits > 0 {
            let noun = if commits == 1 { "commit" } else { "commits" };
            out.push_str(&format!(
                " {commits} {noun} since then, verify it before relying on it."
            ));
        }
        Ok(out)
    }
    pub fn show(&self, id: Option<String>) -> Result<String> {
        let id = match id {
            Some(s) => s,
            None => self.history()?.pop().context("no handoff yet")?,
        };
        slug(&id)?;
        read_note(&self.handoffs().join(format!("{id}.md")))
    }
}
