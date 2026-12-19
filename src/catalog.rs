use super::*;
use std::process::{Command, Stdio};

/// Only explicitly prefixed sources can cause a network request.
pub struct Source {
    upstream: Option<String>,
    pub dir: PathBuf,
    pub origin: String,
    _temp: Option<tempfile::TempDir>,
}

#[derive(Serialize, Deserialize)]
struct Receipt {
    #[serde(default)]
    upstream: Option<String>,
    name: String,
    origin: String,
    digest: String,
}
fn catalog(home: &Home, profile: &str) -> Result<PathBuf> {
    ensure!(
        home.names()?.iter().any(|n| n == profile),
        "register a named profile first"
    );
    let dir = home.state().join("catalog").join(profile);
    check_path(&dir)?;
    Ok(dir)
}
fn receipt(dir: &Path) -> Result<Receipt> {
    let path = dir.join("source.json");
    check_path(&path)?;
    let r: Receipt = serde_json::from_slice(&fs::read(&path)?)?;
    slug(&r.name)?;
    ensure!(
        dir.file_name().is_some_and(|n| n == r.name.as_str()),
        "catalog name mismatch"
    );
    Ok(r)
}
fn entries(home: &Home, profile: &str) -> Result<Vec<(PathBuf, Receipt)>> {
    let dir = catalog(home, profile)?;
    let mut items = Vec::new();
    if dir.try_exists()? {
        for e in fs::read_dir(dir)? {
            let p = e?.path();
            if p.file_name().unwrap().to_string_lossy().starts_with('.') {
                continue;
            }
            let r = receipt(&p)?;
            items.push((p, r));
        }
    }
    items.sort_by(|a, b| a.1.name.cmp(&b.1.name));
    Ok(items)
}
pub fn names(home: &Home, profile: &str) -> Result<Vec<String>> {
    Ok(entries(home, profile)?
        .into_iter()
        .map(|(_, r)| r.name)
        .collect())
}
pub fn list(home: &Home, profile: &str) -> Result<Vec<String>> {
    let mut items = vec![];
    for (p, r) in entries(home, profile)? {
        let status = if tree(&p.join("skill"), None)? == r.digest {
            "ok"
        } else {
            "changed"
        };
        items.push(format!(
            "{}  [{}]  {}",
            r.name,
            status,
            r.origin.escape_debug()
        ));
    }
    Ok(items)
}

impl Source {
    pub fn resolve(home: &Home, profile: &str, input: &Path) -> Result<Self> {
        let text = input.to_str().context("expected UTF-8 source")?;
        if let Some(name) = text.strip_prefix("registry:") {
            slug(name)?;
            let base = catalog(home, profile)?.join(name);
            let r = receipt(&base)?;
            let dir = base.join("skill");
            ensure!(
                tree(&dir, None)? == r.digest && skill_name(&dir)? == name,
                "modified registry entry"
            );
            return Ok(Self {
                upstream: r.upstream,
                dir,
                origin: r.origin,
                _temp: None,
            });
        }
        if let Some(repo) = text
            .strip_prefix("github:")
            .or_else(|| text.strip_prefix("https://github.com/"))
        {
            return fetch(repo);
        }
        ensure!(
            !text.contains("://"),
            "expected a local folder or github:OWNER/REPO@REF/path"
        );
        Ok(Self {
            upstream: None,
            dir: home.source_path(profile, input)?,
            origin: "local".into(),
            _temp: None,
        })
    }
    pub fn preview(&self) -> Result<(String, String)> {
        let name = skill_name(&self.dir)?;
        let hash = tree(&self.dir, None)?;
        println!("{}  {}  {}", name, self.origin.escape_debug(), hash);
        Ok((name, hash))
    }
    pub fn save(&self, home: &Home, profile: &str, name: String, digest: String) -> Result<()> {
        self.store(home, profile, name, digest, None)
    }
    fn store(
        &self,
        home: &Home,
        profile: &str,
        name: String,
        digest: String,
        previous: Option<&str>,
    ) -> Result<()> {
        slug(&name)?;
        home.source_path(profile, &self.dir)?;
        let dir = catalog(home, profile)?;
        let dest = dir.join(&name);
        check_path(&dest)?;
        let _lock = crate::transaction::lock(&home.state())?;
        ensure!(
            dest.try_exists()? == previous.is_some(),
            "registry entry exists or was removed"
        );
        ensure!(!dir.starts_with(&self.dir), "source contains registry");
        fs::create_dir_all(&dir)?;
        ensure!(
            !dir.canonicalize()?.starts_with(&self.dir),
            "source contains registry"
        );
        let temp = tempfile::Builder::new()
            .prefix(".stage-")
            .tempdir_in(&dir)?;
        let out = temp.path().join("skill");
        fs::create_dir(&out)?;
        tree(&self.dir, Some(&out))?;
        ensure!(
            tree(&out, None)? == digest && skill_name(&out)? == name,
            "source changed"
        );
        save_new(
            &temp.path().join("source.json"),
            &Receipt {
                upstream: self.upstream.clone(),
                name,
                digest,
                origin: self.origin.clone(),
            },
        )?;
        if let Some(previous) = previous {
            ensure!(
                tree(&dest, None)? == previous,
                "entry changed since preview"
            );
            let archive = tempfile::Builder::new()
                .prefix(".previous-")
                .tempdir_in(&dir)?
                .keep();
            let backup = archive.join("snapshot");
            fs::rename(&dest, &backup)?;
            if let Err(err) = fs::rename(temp.path(), &dest) {
                fs::rename(&backup, &dest)
                    .with_context(|| format!("restore backup at {}", backup.display()))?;
                return Err(err.into());
            }
            println!("Previous snapshot {}", backup.display());
        } else {
            fs::rename(temp.path(), dest)?;
        }
        Ok(())
    }
}
/// Check a reviewed entry. Only contact its recorded public upstream.
pub fn refresh(
    home: &Home,
    profile: &str,
    name: &str,
    approve: impl FnOnce() -> Result<bool>,
) -> Result<()> {
    slug(name)?;
    let dest = catalog(home, profile)?.join(name);
    let old = receipt(&dest)?;
    let previous = tree(&dest, None)?;
    ensure!(
        tree(&dest.join("skill"), None)? == old.digest,
        "locally changed registry entry"
    );
    let Some(spec) = old.upstream else {
        println!("{name}  local or pinned snapshot");
        return Ok(());
    };
    let next = fetch(&spec)?;
    let (new_name, digest) = next.preview()?;
    ensure!(new_name == name, "upstream skill renamed");
    if digest == old.digest {
        println!("{name}  up to date");
        return Ok(());
    }
    println!(
        "{profile} / {name} update available from {} to {}",
        old.origin.escape_debug(),
        next.origin
    );
    if approve()? {
        next.store(home, profile, new_name, digest, Some(&previous))?;
    }
    Ok(())
}

pub fn remove(home: &Home, profile: &str, name: &str) -> Result<PathBuf> {
    slug(name)?;
    let dir = catalog(home, profile)?;
    let src = dir.join(name);
    receipt(&src)?;
    let _lock = crate::transaction::lock(&home.state())?;
    let backup = tempfile::Builder::new()
        .prefix(".removed-")
        .tempdir_in(dir)?;
    fs::rename(src, backup.path().join(name))?;
    Ok(backup.keep())
}

fn component(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.starts_with('-')
        && !s.contains("..")
        && !s.ends_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let mut cmd = Command::new("git");
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            cmd.env_remove(key);
        }
    }
    let out = cmd
        .current_dir(dir)
        .stdin(Stdio::null())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dir.join("empty"))
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "https")
        .args([
            "-c",
            "credential.helper=",
            "-c",
            "http.followRedirects=false",
            "-c",
            "http.lowSpeedLimit=1",
            "-c",
            "http.lowSpeedTime=30",
        ])
        .args(args)
        .output()
        .context("Git is required for GitHub sources")?;
    ensure!(
        out.status.success(),
        "git {} failed, check Git, public repository and ref",
        args[0]
    );
    Ok(out.stdout)
}

fn fetch(spec: &str) -> Result<Source> {
    let mut parts = spec.splitn(3, '/');
    let owner = parts.next().unwrap_or_default();
    let repo = parts
        .next()
        .context("expected github:OWNER/REPO@REF/path")?;
    let (repo, rev) = repo.split_once('@').unwrap_or((repo, "HEAD"));
    let sub = parts.next().unwrap_or("");
    ensure!(
        component(owner)
            && component(repo)
            && component(rev)
            && (sub.is_empty() || sub.split('/').all(component)),
        "invalid GitHub source"
    );
    let tmp = tempfile::tempdir()?;
    let db = tmp.path().join("bare");
    fs::create_dir(&db)?;
    git(&db, &["init", "--bare", "--template="])?;
    let url = format!("https://github.com/{owner}/{repo}.git");
    git(&db, &["fetch", "--no-tags", "--depth=1", &url, rev])?;
    let commit = String::from_utf8(git(&db, &["rev-parse", "FETCH_HEAD^{commit}"])?)?;
    let commit = commit.trim();
    let treeish = format!("{commit}:{sub}");
    let out = tmp.path().join("skill");
    fs::create_dir(&out)?;
    extract(&db, &treeish, &out)?;
    let dir = out.canonicalize()?;
    skill_name(&dir).context("select a directory containing SKILL.md")?;
    Ok(Source {
        upstream: if rev.len() == 40 && rev.bytes().all(|b| b.is_ascii_hexdigit()) {
            None
        } else {
            Some(spec.to_owned())
        },
        dir,
        origin: format!("github:{owner}/{repo}@{commit}/{sub}"),
        _temp: Some(tmp),
    })
}

// Read Git blobs directly. No checkout, attributes, hooks, symlinks or submodules.
fn extract(db: &Path, treeish: &str, out: &Path) -> Result<()> {
    let listing = String::from_utf8(git(db, &["ls-tree", "-r", "-z", "-l", treeish])?)?;
    let mut remaining = 32 * 1024 * 1024usize;
    for (i, entry) in listing.split_terminator('\0').enumerate() {
        let (meta, path) = entry.split_once('\t').context("invalid tree")?;
        let fields: Vec<_> = meta.split_whitespace().collect();
        ensure!(
            fields.len() == 4 && matches!(fields[0], "100644" | "100755") && fields[1] == "blob",
            "only regular files allowed"
        );
        ensure!(
            i < 512
                && path.split('/').all(|s| !s.is_empty()
                    && !s.ends_with(['.', ' '])
                    && !s.eq_ignore_ascii_case(".git")
                    && !s.contains(['\\', ':'])
                    && !s.chars().any(char::is_control)
                    && !matches!(
                        s.split('.').next().unwrap().to_ascii_lowercase().as_str(),
                        "con" | "nul" | "aux" | "prn"
                    )
                    && !["com", "lpt"]
                        .iter()
                        .any(|x| s.to_ascii_lowercase().starts_with(x)
                            && s.as_bytes().get(3).is_some_and(u8::is_ascii_digit))),
            "unsafe path or too many files"
        );
        let size = fields[3].parse::<usize>()?;
        remaining = remaining
            .checked_sub(size)
            .context("skill exceeds 32 MiB")?;
        let dest = out.join(path);
        fs::create_dir_all(dest.parent().unwrap())?;
        let mut file = fs::File::create_new(dest)?;
        let bytes = git(db, &["cat-file", "blob", fields[2]])?;
        ensure!(bytes.len() == size, "incomplete Git blob");
        file.write_all(&bytes)?;
        #[cfg(unix)]
        if fields[0] == "100755" {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn git_blobs_preserve_bytes_and_reject_links() -> Result<()> {
        let repo = tempfile::tempdir()?;
        let db = repo.path();
        git(db, &["init", "--template="])?;
        fs::write(db.join("SKILL.md"), b"test\n")?;
        git(db, &["add", "SKILL.md"])?;
        let tree = String::from_utf8(git(db, &["write-tree"])?)?;
        let out = tempfile::tempdir()?;
        extract(db, tree.trim(), out.path())?;
        assert_eq!(fs::read(out.path().join("SKILL.md"))?, b"test\n");
        let blob = String::from_utf8(git(db, &["rev-parse", ":SKILL.md"])?)?;
        git(
            db,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("120000,{},link", blob.trim()),
            ],
        )?;
        let tree = String::from_utf8(git(db, &["write-tree"])?)?;
        let other = tempfile::tempdir()?;
        assert!(extract(db, tree.trim(), other.path()).is_err());
        Ok(())
    }
}
