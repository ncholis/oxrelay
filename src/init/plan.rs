use anyhow::{Context, Result, ensure};
use oxrelay::{Home, check_path};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

struct Change {
    path: PathBuf,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
    git: Option<PathBuf>,
}
#[derive(Default)]
pub(crate) struct Plan(Vec<Change>);

fn current(path: &Path) -> Result<Option<Vec<u8>>> {
    check_path(path)?;
    if !path.try_exists()? {
        return Ok(None);
    }
    ensure!(path.is_file(), "expected file {}", path.display());
    Ok(Some(fs::read(path)?))
}
fn save(path: &Path, value: &[u8], replace: bool) -> Result<()> {
    check_path(path)?;
    let parent = path.parent().context("missing parent")?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(value)?;
    tmp.as_file().sync_all()?;
    if replace {
        tmp.persist(path)?;
    } else {
        tmp.persist_noclobber(path)?;
    }
    Ok(())
}
impl Plan {
    pub(crate) fn missing(&mut self, path: PathBuf, body: impl Into<Vec<u8>>) -> Result<()> {
        check_path(&path)?;
        if path.try_exists()? {
            ensure!(path.is_file(), "expected a file {}", path.display());

            return Ok(());
        }
        if !self.0.iter().any(|c| c.path == path) {
            self.set(path, body, None)?;
        }
        Ok(())
    }
    pub(crate) fn set(
        &mut self,
        path: PathBuf,
        body: impl Into<Vec<u8>>,
        before: Option<Vec<u8>>,
    ) -> Result<()> {
        let after = body.into();
        ensure!(
            current(&path)? == before,
            "unexpected file or concurrent change at {}",
            path.display()
        );
        if before.as_ref() == Some(&after) {
            return Ok(());
        }
        if let Some(other) = self.0.iter().find(|c| c.path == path) {
            ensure!(
                other.after == after,
                "duplicate destination {}",
                path.display()
            );
            return Ok(());
        }
        self.0.push(Change {
            git: None,
            path,
            before,
            after,
        });
        Ok(())
    }
    pub(crate) fn private(&mut self, path: PathBuf, text: String, root: PathBuf) -> Result<()> {
        self.private_update(path, text, root, None)
    }
    pub(crate) fn private_update(
        &mut self,
        path: PathBuf,
        text: String,
        root: PathBuf,
        old: Option<Vec<u8>>,
    ) -> Result<()> {
        let len = self.0.len();
        self.set(path, text, old)?;
        if let Some(change) = self.0.get_mut(len) {
            change.git = Some(root);
        }
        Ok(())
    }
    pub(crate) fn preview(&self, verbose: bool) {
        let updates = self.0.iter().filter(|c| c.before.is_some()).count();
        println!(
            "{} new files, {} updates. Existing guide text outside managed sections is preserved.",
            self.0.len() - updates,
            updates
        );
        for c in &self.0 {
            if verbose || c.git.is_some() || c.before.is_some() {
                println!(
                    "  {} {}",
                    if c.before.is_some() {
                        "Update"
                    } else {
                        "Create"
                    },
                    c.path.display()
                );
            }
        }
    }
    pub(crate) fn apply(self, home: &Home) -> Result<()> {
        if self.0.is_empty() {
            println!("Already configured.");
            return Ok(());
        }
        let backups = home.state().join("backups");
        check_path(&backups)?;
        fs::create_dir_all(&backups)?;
        let backup = tempfile::Builder::new()
            .prefix("init-")
            .tempdir_in(backups)?
            .keep();
        println!("Recovery files {}", backup.display());
        let mut paths = Vec::new();
        for (i, c) in self.0.iter().enumerate() {
            if let Some(old) = &c.before {
                save(&backup.join(i.to_string()), old, false)?;
            }
            paths.push((&c.path, c.before.is_some()));
        }
        save(
            &backup.join("manifest.json"),
            &serde_json::to_vec_pretty(&paths)?,
            false,
        )?;
        let mut created = Vec::new();
        for (i, c) in self.0.iter().enumerate() {
            let result = (|| -> Result<()> {
                ensure!(current(&c.path)? == c.before, "file changed during setup");
                if let Some(root) = &c.git {
                    let status = std::process::Command::new("git")
                        .current_dir(root)
                        .args(["check-ignore", "-q", "--"])
                        .arg(c.path.strip_prefix(root)?)
                        .status()?;
                    ensure!(
                        status.success(),
                        "Git would expose local settings. Review ignore rules"
                    );
                }
                let mut missing = Vec::new();
                for parent in c.path.ancestors().skip(1) {
                    if parent.try_exists()? {
                        break;
                    }
                    missing.push(parent);
                }
                for path in missing.into_iter().rev() {
                    fs::create_dir(path)?;
                    created.push(path);
                }
                save(&c.path, &c.after, c.before.is_some())
            })();
            if let Err(err) = result {
                for prev in self.0[..i].iter().rev() {
                    let undo = (|| -> Result<()> {
                        ensure!(
                            current(&prev.path)?.as_ref() == Some(&prev.after),
                            "file changed"
                        );
                        if let Some(old) = &prev.before {
                            save(&prev.path, old, true)?;
                        } else {
                            fs::remove_file(&prev.path)?;
                        }
                        Ok(())
                    })();
                    if let Err(e) = undo {
                        eprintln!("Check {} manually ({e})", prev.path.display());
                    }
                }
                for dir in created.into_iter().rev() {
                    if check_path(dir).is_ok() {
                        let _ = fs::remove_dir(dir);
                    }
                }
                return Err(err.context(format!("setup failed at {}", c.path.display())));
            }
        }
        Ok(())
    }
}
