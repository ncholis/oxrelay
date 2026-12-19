use super::{
    Flags,
    stack::{Item, item},
};
use anyhow::{Context, Result, ensure};
use oxrelay::{Home, check_path};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

fn root(h: &Home, id: &str) -> Result<PathBuf> {
    ensure!(
        item(id)?.binary(),
        "for skills use oxrelay rollback TRANSACTION"
    );
    let p = h.state().join("tools/personal").join(id);
    check_path(&p)?;
    Ok(p)
}
fn history(dir: &Path) -> Result<Vec<String>> {
    let p = dir.join("active.json");
    check_path(&p)?;
    if !p.try_exists()? {
        return Ok(vec![]);
    }
    let log: Vec<String> = serde_json::from_slice(&fs::read(p)?)?;
    for rev in &log {
        ensure!(
            rev.len() == 40 && rev.bytes().all(|b| b.is_ascii_hexdigit()),
            "invalid revision"
        )
    }
    Ok(log)
}
fn bin(dir: &Path, id: &str, rev: &str) -> Result<PathBuf> {
    let bin = dir
        .join(rev)
        .join(if id == "graphify" { "entry" } else { "bin" });
    let exe = bin.join(format!("{id}{}", std::env::consts::EXE_SUFFIX));
    check_path(&exe)?;
    ensure!(
        exe.is_file(),
        "missing managed executable {}",
        exe.display()
    );
    Ok(bin)
}
pub fn active(h: &Home, id: &str) -> Result<Option<PathBuf>> {
    let dir = root(h, id)?;
    history(&dir)?
        .last()
        .map(|rev| bin(&dir, id, rev))
        .transpose()
}
fn publish(dir: &Path, previous: &[String], next: &[String]) -> Result<()> {
    let _lock = oxrelay::transaction_lock(dir)?;
    ensure!(history(dir)? == previous, "tool state changed");
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&serde_json::to_vec(next)?)?;
    tmp.as_file().sync_all()?;
    tmp.persist(dir.join("active.json"))?;
    Ok(())
}
pub fn rollback(h: &Home, i: &Item, flags: Flags) -> Result<()> {
    let dir = root(h, i.id)?;
    let mut log = history(&dir)?;
    let prior = log.clone();
    ensure!(log.pop().is_some(), "no managed revision");
    if let Some(rev) = log.last() {
        bin(&dir, i.id, rev)?;
    }
    println!("{} personal previous revision {:?}", i.id, log.last());
    if flags.approved()? {
        publish(&dir, &prior, &log)?;
        crate::activation::after_change(h);
    }
    Ok(())
}
pub fn install(h: &Home, i: &Item, update: bool, flags: Flags) -> Result<()> {
    let dir = root(h, i.id)?;
    let log = history(&dir)?;
    let (repo, rev) = i.source.split_once('@').context("missing revision")?;
    ensure!(
        update != log.is_empty(),
        "use install for new tools and update for managed tools"
    );
    if log.last().is_some_and(|v| v == rev) {
        bin(&dir, i.id, rev)?;
        println!("Already current");
        return Ok(());
    }
    let dest = dir.join(rev);
    check_path(&dest)?;
    let program = if i.id == "graphify" { "uv" } else { "cargo" };
    let file = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    let exe = std::env::split_paths(&std::env::var_os("PATH").context("missing PATH")?)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(&file))
        .find(|p| p.is_file())
        .with_context(|| format!("install {program} first"))?;
    println!(
        "{} builds into {}. Third-party dependencies can run build code. No global PATH change.",
        exe.display(),
        dest.display()
    );
    if !flags.approved()? {
        return Ok(());
    }
    fs::create_dir_all(&dir)?;
    let _lock = oxrelay::transaction_lock(&dir.join("build"))?;
    let marker = dir.join(format!("{rev}.complete"));
    check_path(&marker)?;
    if dest.try_exists()? && !marker.try_exists()? {
        let failed = tempfile::Builder::new()
            .prefix("incomplete-")
            .tempdir_in(&dir)?
            .keep();
        fs::rename(&dest, failed.join("build"))?;
        println!("Previous incomplete build retained at {}", failed.display());
    }
    if !dest.try_exists()? {
        fs::create_dir(&dest)?;
        let run = |args: &[&str]| -> Result<()> {
            let mut cmd = Command::new(&exe);
            for key in [
                "SSH_AUTH_SOCK",
                "SSH_AGENT_PID",
                "GIT_SSH",
                "GIT_SSH_COMMAND",
                "GH_TOKEN",
                "GITHUB_TOKEN",
                "ANTHROPIC_API_KEY",
                "OPENAI_API_KEY",
                "CLAUDE_CODE_OAUTH_TOKEN",
                "CODEX_ACCESS_TOKEN",
            ] {
                cmd.env_remove(key);
            }
            let result = cmd.current_dir(&dest).args(args).status()?;
            ensure!(
                result.success(),
                "build failed. Previous selection intact. Review {}",
                dest.display()
            );
            Ok(())
        };
        if i.id == "graphify" {
            run(&["venv", "--python", "3.12", "."])?;
            run(&[
                "pip",
                "install",
                "--python",
                if cfg!(windows) {
                    "Scripts/python.exe"
                } else {
                    "bin/python"
                },
                &format!("git+https://github.com/{repo}.git@{rev}"),
            ])?;
            let name = format!("graphify{}", std::env::consts::EXE_SUFFIX);
            let src = dest
                .join(if cfg!(windows) { "Scripts" } else { "bin" })
                .join(&name);
            check_path(&src)?;
            fs::create_dir(dest.join("entry"))?;
            fs::copy(src, dest.join("entry").join(name))?;
        } else {
            run(&[
                "install",
                "--locked",
                "--git",
                &format!("https://github.com/{repo}.git"),
                "--rev",
                rev,
                "--root",
                ".",
                "--bin",
                i.id,
            ])?;
        }
        bin(&dir, i.id, rev)?;
        oxrelay::save_new(&marker, &rev)?;
    }
    ensure!(
        marker.is_file(),
        "incomplete build. Review {}",
        dest.display()
    );
    bin(&dir, i.id, rev)?;
    let mut next = log.clone();
    next.push(rev.into());
    publish(&dir, &log, &next)?;
    crate::activation::after_change(h);
    println!(
        "Active on next personal launch. Undo with oxrelay stack rollback {}",
        i.id
    );
    Ok(())
}
