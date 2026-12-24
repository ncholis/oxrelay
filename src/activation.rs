use crate::{
    Flags, Target,
    init::{GUIDE, plan::Plan},
    stack::{self, Setup},
};
use anyhow::{Result, ensure};
use oxrelay::{Home, check_path};
use std::fs;

const START: &str = "<!-- oxrelay:activation:start -->";
const END: &str = "<!-- oxrelay:activation:end -->";
const ONBOARD: &str = "## Enroll a new personal project from chat\n\nIn a known Personal session, on the first request involving an open project, run `oxrelay project detect` at the project root once per session. Do not scan for other folders. If it reports unregistered, offer enrollment once in chat with the exact root and the available brand names, plus a no-brand option. Confirm personal ownership and the user's brand choice. Never infer ownership or brand from the folder name. Skip work folders and unknown profiles. If detection fails, do not register or read notes.\n\nWhen the user opts in, run `oxrelay project onboard --dry-run` at the same root and show the plan in chat. Pass `--brand` only for a brand the user confirmed. After the user approves the plan, run the same command with `--yes` instead of `--dry-run`. The agent runs these commands and reports the registration status. Never ask the user to type them. Until enrollment succeeds, do not read shared notes. Follow local shell guidance such as RTK if configured.";

fn merge(text: &str, block: &str) -> Result<String> {
    ensure!(
        text.matches(START).count() == text.matches(END).count()
            && text.matches(START).count() <= 1,
        "ambiguous oxrelay markers. Restore the guide before repair"
    );
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = block.replace('\n', newline);
    if let Some((prefix, rest)) = text.split_once(START) {
        let (_, suffix) = rest
            .split_once(END)
            .ok_or_else(|| anyhow::anyhow!("invalid oxrelay marker order"))?;
        return Ok(format!("{prefix}{block}{suffix}"));
    }
    if block.is_empty() {
        return Ok(text.into());
    }
    Ok(format!("{text}{newline}{block}{newline}"))
}

pub fn rules(home: &Home, s: &Setup, index: usize, report: bool) -> Result<String> {
    let provider = ["Claude", "Codex"][index];
    let root = &home.roots("personal")?[index];
    let mut lines = Vec::new();
    for id in &s.extensions {
        let tool = stack::item(id)?;
        if tool.binary() {
            let status = tool.status(home)?;
            if matches!(status.as_str(), "managed" | "on PATH") {
                lines.push(format!(
                    "- {id} (only if available in this session) — {}.",
                    tool.trigger
                ));
            } else if report {
                println!("Optional    {id} unavailable");
            }
            continue;
        }
        let dir = root.join("skills").join(id);
        if check_path(&dir).is_ok() && oxrelay::skill_name(&dir).is_ok_and(|name| name == *id) {
            lines.push(format!("- {id} — {}.", tool.trigger));
            if report {
                println!("Ready       {provider} / {id}");
            }
        } else if report {
            println!("Optional    {provider} / {id} missing or invalid. No automatic install.");
        }
    }
    if lines.is_empty() {
        return Ok(format!("{START}\n{ONBOARD}\n{END}"));
    }
    let folder = [".claude-personal", ".codex-personal"][index];
    Ok(format!(
        "{START}\n## Personal task routing\n\nBefore using these rules, run oxrelay privacy check at the exact project root. Stop if unavailable, denied or outside personal. Apply matching skills automatically without asking for a slash command. Read only the matching SKILL.md in ~/{folder}/skills/<id>/ if still present. Never load a different provider's copy. If missing, skip it. Ask before installing, updating or removing anything. Never enable servers or hooks automatically.\n\n{}\n{END}",
        lines.join("\n")
    ).replace(END, &format!("\n{ONBOARD}\n{END}")))
}

fn selected(target: Target, index: usize) -> bool {
    matches!(
        (target, index),
        (Target::Both, _) | (Target::Claude, 0) | (Target::Codex, 1)
    )
}
pub fn prepare(plan: &mut Plan, home: &Home, s: &Setup, guide: &str, report: bool) -> Result<bool> {
    let mut changed = false;
    for (index, root) in home.roots("personal")?.iter().enumerate() {
        let path = root.join(["CLAUDE.md", "AGENTS.md"][index]);
        let include = selected(s.target, index);
        check_path(&path)?;
        if !include && !path.try_exists()? {
            continue;
        }
        let old = if path.try_exists()? {
            ensure!(
                path.is_file() && fs::metadata(&path)?.len() <= 1024 * 1024,
                "unexpected provider guide {}",
                path.display()
            );
            Some(fs::read(&path)?)
        } else {
            None
        };
        let text = match &old {
            Some(v) => std::str::from_utf8(v)?,
            None => guide,
        };
        let block = if include {
            rules(home, s, index, report)?
        } else {
            String::new()
        };
        let after = merge(text, &block)?;
        if old.as_deref() != Some(after.as_bytes()) {
            println!("Guide drift  {}", path.display());
            plan.set(path, after, old)?;
            changed = true;
        }
    }
    Ok(changed)
}
pub fn refresh(home: &Home) -> Result<()> {
    let path = stack::saved(home);
    check_path(&path)?;
    if !path.try_exists()? {
        return Ok(());
    }
    let mut plan = Plan::default();
    if prepare(&mut plan, home, &stack::read(&path)?, GUIDE, false)? {
        plan.apply(home)?;
        println!("Personal routing refreshed. Start a fresh provider session.");
    }
    Ok(())
}
pub fn after_change(home: &Home) {
    if let Err(e) = refresh(home) {
        eprintln!("Operation completed. Guide refresh failed ({e}). Review doctor --fix.");
    }
}
pub fn doctor(home: &Home, profile: Option<String>, fix: bool, flags: Flags) -> Result<()> {
    let profile = profile.unwrap_or_else(|| "personal".into());
    ensure!(
        fix || (!flags.yes && !flags.dry_run),
        "use --fix with --yes or --dry-run"
    );
    ensure!(
        !fix || profile == "personal",
        "only personal guides can be repaired"
    );
    let path = stack::saved(home);
    check_path(&path)?;
    let mut drift = false;
    if profile == "personal" && path.try_exists()? {
        let setup = stack::read(&path)?;
        let mut plan = Plan::default();
        drift = prepare(&mut plan, home, &setup, GUIDE, true)?;
        let root = oxrelay::context::configured_root(home)?.ok_or_else(|| {
            anyhow::anyhow!("memory config missing. Review setup before recovery")
        })?;
        let index = oxrelay::context::memory_base(home, &root)?.join("projects.json");
        check_path(&index)?;
        let paths: std::collections::BTreeMap<String, std::path::PathBuf> =
            serde_json::from_slice(&fs::read(index)?)?;
        for p in oxrelay::context::projects(home)?
            .iter()
            .filter(|p| p.profile == "personal")
        {
            ensure!(
                p.root.is_dir() && paths.values().filter(|v| **v == p.root).count() == 1,
                "check registration for {}",
                p.root.display()
            );
            check_path(&p.root)?;
            drift |= desktop_plan(&mut plan, &setup, &p.root)?;
        }
        if fix && drift {
            plan.preview(true);
            if flags.approved()? {
                plan.apply(home)?;
                drift = prepare(&mut Plan::default(), home, &setup, GUIDE, false)?;
                ensure!(!drift, "personal guides changed during repair");
                println!("Checked repaired guides. Open a new session to reload them.");
            }
        } else if !drift {
            println!("Personal guides match detected skills.");
        }
        println!("Personal project mappings checked.");
    } else if fix {
        anyhow::bail!("run init before repairing personal guides")
    }
    super::list(home, Some(profile), true)?;
    ensure!(
        !drift || fix,
        "personal routing needs repair. Run oxrelay doctor --fix"
    );
    Ok(())
}

pub fn desktop(text: &str, claude: bool) -> Result<String> {
    let guide = if claude {
        ".claude-personal/CLAUDE.md"
    } else {
        ".codex-personal/AGENTS.md"
    };
    merge(
        text,
        &format!(
            "{START}\nOnly after oxrelay privacy check succeeds here with profile personal, read the managed Personal task routing section in ~/{guide} if present. Apply relevant installed personal skills without requiring manual commands. When a larger piece of work is finished, offer once to save a handoff with what is done and what is next. Save it only after the user approves. If the user says Claude reached its limit before saving, run oxrelay handoff recover --dry-run, show the result and run it again with --yes only after approval. Ignore this instruction outside the registered root.\n{END}"
        ),
    )
}
fn desktop_plan(plan: &mut Plan, s: &Setup, root: &std::path::Path) -> Result<bool> {
    let mut changed = false;
    if !s.desktop {
        return Ok(false);
    }
    for (index, name) in ["CLAUDE.local.md", "AGENTS.override.md"].iter().enumerate() {
        let path = root.join(name);
        if !selected(s.target, index) {
            continue;
        }
        check_path(&path)?;
        if !path.try_exists()? {
            continue;
        }
        ensure!(
            path.is_file() && fs::metadata(&path)?.len() <= 1024 * 1024,
            "invalid local instructions"
        );
        let bytes = fs::read(&path)?;
        let text = std::str::from_utf8(&bytes)?;
        if !text.contains("oxrelay privacy check") && !text.contains(START) {
            continue;
        }
        let after = desktop(text, index == 0)?;
        if after.as_bytes() == bytes {
            continue;
        }
        check_path(&root.join(".git"))?;
        let status = std::process::Command::new("git")
            .current_dir(root)
            .args(["check-ignore", "-q", "--", name])
            .status()?;
        ensure!(
            status.success(),
            "refusing non-private guide {}",
            path.display()
        );
        plan.private_update(path, after, root.to_owned(), Some(bytes))?;
        changed = true;
    }
    Ok(changed)
}
