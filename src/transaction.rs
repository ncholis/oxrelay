use super::*;

pub enum Operation {
    Sync(PathBuf),
    Add(PathBuf),
    Update(PathBuf),
    Remove(String),
}

#[derive(Serialize, Deserialize, Clone)]
struct Change {
    index: usize,
    before: Option<String>,
    after: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Journal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origin: Option<String>,
    #[serde(default)]
    agent: bool,
    profile: String,
    name: String,
    changes: Vec<Change>,
}

pub struct Plan {
    documents: Option<[String; 2]>,
    journal: Journal,
    source: Option<PathBuf>,
    roots: [PathBuf; 2],
    state: PathBuf,
}

fn snapshot(path: &Path) -> Result<Option<String>> {
    check_path(path)?;
    if path.is_file() {
        return Ok(Some(blake3::hash(&fs::read(path)?).to_hex().to_string()));
    }
    path.try_exists()?.then(|| tree(path, None)).transpose()
}

pub fn lock(state: &Path) -> Result<fs::File> {
    let path = state.join("lock");
    check_path(&path)?;
    fs::create_dir_all(state)?;
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)?;
    f.try_lock()
        .context("another oxrelay operation is running")?;
    Ok(f)
}

fn project_state(home: &Home) -> Result<PathBuf> {
    let cwd = std::env::current_dir()?.canonicalize()?;
    Ok(home.state().join("projects").join(
        blake3::hash(cwd.as_os_str().as_encoded_bytes())
            .to_hex()
            .as_str(),
    ))
}
fn destinations(home: &Home, profile: &str) -> Result<[PathBuf; 2]> {
    if profile == "project" {
        let cwd = std::env::current_dir()?;
        check_path(&cwd)?;
        crate::context::check_root(home, &cwd.canonicalize()?)?;
        Ok([cwd.join(".claude"), cwd.join(".agents")])
    } else {
        ensure!(
            home.names()?.iter().any(|n| n == profile),
            "unknown profile, run oxrelay profile create {profile}"
        );
        home.roots(profile)
    }
}
fn target(root: &Path, journal: &Journal, index: usize) -> PathBuf {
    if !journal.agent {
        return root.join("skills").join(&journal.name);
    }
    let dir = if journal.profile == "project" && index == 1 {
        root.with_file_name(".codex")
    } else {
        root.to_owned()
    };
    dir.join("agents")
        .join(format!("{}.{}", journal.name, ["md", "toml"][index]))
}

impl Plan {
    pub fn with_origin(mut self, origin: Option<String>) -> Self {
        self.journal.origin = origin;
        self
    }
    pub fn is_empty(&self) -> bool {
        self.journal.changes.is_empty()
    }
    pub fn agent(
        home: &Home,
        profile: String,
        indices: &[usize],
        name: String,
        documents: Option<[String; 2]>,
        update: bool,
    ) -> Result<Self> {
        slug(&name)?;
        let roots = destinations(home, &profile)?;
        ensure!(matches!(indices, [0] | [1] | [0, 1]), "invalid targets");
        let state = if profile == "project" {
            project_state(home)?
        } else {
            home.state()
        };
        let mut journal = Journal {
            origin: None,
            profile,
            name,
            agent: true,
            changes: vec![],
        };
        for &index in indices {
            let dest = target(&roots[index], &journal, index);
            let before = snapshot(&dest)?;
            ensure!(before.is_none() || dest.is_file(), "expected agent file");
            let after = documents
                .as_ref()
                .map(|d| blake3::hash(d[index].as_bytes()).to_hex().to_string());
            if update || documents.is_none() {
                ensure!(before.is_some(), "agent missing at {}", dest.display());
            } else {
                ensure!(
                    before.is_none() || before == after,
                    "agent already exists, use update"
                );
            }
            if before != after {
                journal.changes.push(Change {
                    index,
                    before,
                    after,
                });
            }
        }
        Ok(Self {
            documents,
            journal,
            source: None,
            roots,
            state,
        })
    }
    pub fn new(home: &Home, profile: String, indices: &[usize], op: Operation) -> Result<Self> {
        let roots = destinations(home, &profile)?;
        ensure!(matches!(indices, [0] | [1] | [0, 1]), "invalid destination");
        let update = matches!(op, Operation::Update(_));
        let sync = matches!(op, Operation::Sync(_));
        let (name, source, after) = match op {
            Operation::Add(p) | Operation::Update(p) | Operation::Sync(p) => {
                let p = home.source_path(&profile, &p)?;
                let name = skill_name(&p)?;
                let hash = tree(&p, None)?;
                (name, Some(p), Some(hash))
            }
            Operation::Remove(name) => {
                slug(&name)?;
                (name, None, None)
            }
        };
        let mut changes = Vec::new();
        for &index in indices {
            let dest = roots[index].join("skills").join(&name);
            let before = snapshot(&dest)?;
            if update || source.is_none() || (sync && before.is_some()) {
                ensure!(before.is_some(), "skill missing at {}", dest.display());
                ensure!(
                    skill_name(&dest)? == name,
                    "different skill at {}",
                    dest.display()
                );
            } else {
                ensure!(
                    before.is_none() || before == after,
                    "conflict at {}, use update explicitly",
                    dest.display()
                );
            }
            if before != after {
                changes.push(Change {
                    index,
                    before,
                    after: after.clone(),
                });
            }
        }
        let state = if profile == "project" {
            project_state(home)?
        } else {
            home.state()
        };
        if let Some(p) = &source {
            for dir in roots.iter().chain([&state]) {
                let mut parent = dir.as_path();
                while !parent.try_exists()? {
                    parent = parent.parent().context("invalid destination")?;
                }
                ensure!(
                    !parent.canonicalize()?.starts_with(p),
                    "source contains destination"
                );
            }
        }
        Ok(Self {
            documents: None,
            journal: Journal {
                origin: None,
                agent: false,
                profile,
                name,
                changes,
            },
            roots,
            source,
            state,
        })
    }

    pub fn preview(&self) -> bool {
        if let Some(source) = &self.source {
            println!("Source  {}", source.display());
        }
        println!("Profile {} / {}", self.journal.profile, self.journal.name);
        for c in &self.journal.changes {
            let action = if c.after.is_none() {
                "remove"
            } else if c.before.is_some() {
                "update"
            } else {
                "install"
            };
            println!(
                "  {action}  {}",
                target(&self.roots[c.index], &self.journal, c.index).display()
            );
        }
        if self.journal.changes.is_empty() {
            println!("Already up to date.");
            false
        } else {
            true
        }
    }

    pub fn apply(self) -> Result<String> {
        let _lock = lock(&self.state)?;
        ensure!(!self.journal.changes.is_empty(), "nothing to change");
        let history = self.state.join("history");
        check_path(&history)?;
        fs::create_dir_all(&history)?;
        let tx = tempfile::Builder::new().prefix("tx-").tempdir_in(history)?;
        for c in &self.journal.changes {
            let dest = target(&self.roots[c.index], &self.journal, c.index);
            ensure!(
                snapshot(&dest)? == c.before,
                "destination changed since preview"
            );
            if let Some(docs) = &self.documents {
                fs::write(tx.path().join(format!("new-{}", c.index)), &docs[c.index])?;
            } else if let Some(src) = &self.source {
                let stage = tx.path().join(format!("new-{}", c.index));
                fs::create_dir(&stage)?;
                tree(src, Some(&stage))?;
                ensure!(snapshot(&stage)? == c.after, "source changed since preview");
            }
        }
        save_new(&tx.path().join("plan.json"), &self.journal)?;
        let dir = tx.keep();
        let id = dir.file_name().unwrap().to_string_lossy().to_string();
        let result = (|| -> Result<()> {
            for c in &self.journal.changes {
                let dest = target(&self.roots[c.index], &self.journal, c.index);
                ensure!(snapshot(&dest)? == c.before, "destination changed");
                fs::create_dir_all(dest.parent().unwrap())?;
                if c.before.is_some() {
                    fs::rename(&dest, dir.join(format!("old-{}", c.index)))?;
                }
                if c.after.is_some() {
                    fs::rename(dir.join(format!("new-{}", c.index)), dest)?;
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            restore(&dir, &self.journal, &self.roots, true)
                .with_context(|| format!("{e}, recovery needed: {id}"))?;
            bail!("{e}, changes rolled back")
        }
        Ok(id)
    }
}

// Keep both versions. Recovery can resume between either of the two renames.
fn restore(dir: &Path, journal: &Journal, roots: &[PathBuf; 2], apply: bool) -> Result<()> {
    let mut moves = vec![];
    for c in &journal.changes {
        let dest = target(&roots[c.index], journal, c.index);
        let old = dir.join(format!("old-{}", c.index));
        let saved = dir.join(format!("undone-{}", c.index));
        let current = snapshot(&dest)?;
        let backup = snapshot(&old)?;
        if current == c.before && backup.is_none() {
            continue;
        }
        ensure!(
            backup == c.before,
            "missing or changed backup for {}",
            dest.display()
        );
        if current.is_some() {
            ensure!(
                current == c.after && snapshot(&saved)?.is_none(),
                "local edits at {}, rollback refused",
                dest.display()
            );
            moves.push((dest.clone(), saved));
        } else if c.after.is_some() {
            ensure!(
                snapshot(&saved)? == c.after
                    || snapshot(&dir.join(format!("new-{}", c.index)))? == c.after,
                "skill removed outside oxrelay, rollback refused"
            );
        }
        if backup.is_some() {
            moves.push((old, dest));
        }
    }
    if !apply {
        return Ok(());
    }
    for (from, to) in moves {
        fs::rename(from, to)?;
    }
    save_new(&dir.join("rolled-back"), &true)
}

pub fn history(home: &Home, project: bool) -> Result<()> {
    let dir = if project {
        project_state(home)?
    } else {
        home.state()
    }
    .join("history");
    check_path(&dir)?;
    if !dir.try_exists()? {
        return Ok(());
    }
    let mut rows = vec![];
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path().join("plan.json");
        check_path(&path)?;
        if !path.try_exists()? {
            continue;
        }
        let j: Journal = serde_json::from_slice(&fs::read(&path)?)?;
        let status = if entry.path().join("rolled-back").try_exists()? {
            "rolled back"
        } else {
            "recorded"
        };
        rows.push((
            path.metadata()?.modified()?,
            format!(
                "{}  {}  {}  {}  {status}  {}",
                entry.file_name().to_string_lossy(),
                j.profile,
                if j.agent { "agent" } else { "skill" },
                j.name,
                j.origin.as_deref().unwrap_or_default().escape_debug()
            ),
        ));
    }
    rows.sort();
    for (_, row) in rows.into_iter().rev() {
        println!("{row}")
    }
    Ok(())
}

pub fn rollback(home: &Home, id: &str, project: bool, apply: bool) -> Result<()> {
    rollback_personal_skill(home, id, project, apply).map(|_| ())
}
pub fn rollback_personal_skill(home: &Home, id: &str, project: bool, apply: bool) -> Result<bool> {
    ensure!(
        id.starts_with("tx-") && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        "invalid transaction id"
    );
    let state = if project {
        project_state(home)?
    } else {
        home.state()
    };
    let _lock = if apply { Some(lock(&state)?) } else { None };
    let dir = state.join("history").join(id);
    let path = dir.join("plan.json");
    check_path(&path)?;
    ensure!(
        !dir.join("rolled-back").try_exists()?,
        "already rolled back"
    );
    let journal: Journal = serde_json::from_slice(&fs::read(path)?)?;
    slug(&journal.name)?;
    ensure!(project == (journal.profile == "project"), "wrong scope");
    let roots = destinations(home, &journal.profile)?;
    let indices: Vec<_> = journal.changes.iter().map(|c| c.index).collect();
    ensure!(
        matches!(indices.as_slice(), [0] | [1] | [0, 1]),
        "invalid manifest"
    );
    if !apply {
        for c in &journal.changes {
            println!(
                "  restore {}  {}",
                journal.profile,
                target(&roots[c.index], &journal, c.index).display()
            );
        }
    }
    restore(&dir, &journal, &roots, apply)?;
    Ok(journal.profile == "personal" && !journal.agent)
}
