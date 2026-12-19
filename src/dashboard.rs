use crate::{ask, stack, ui};
use anyhow::{Result, ensure};
use oxrelay::{Home, check_path, context::Store};
use std::{
    env,
    io::{self, IsTerminal},
    process::Command,
};

fn run(h: &Home, args: &[&str]) -> Result<()> {
    let status = Command::new(env::current_exe()?)
        .arg("--home")
        .arg(&h.0)
        .args(args)
        .status()?;
    ensure!(status.success(), "Action exited with {status}");
    Ok(())
}

fn extensions(h: &Home) -> Result<()> {
    let rows = stack::ITEMS
        .iter()
        .map(|i| {
            format!(
                "{:<23} {}",
                i.id,
                i.status(h).unwrap_or_else(|_| "check path".into())
            )
        })
        .collect::<Vec<_>>();
    let Some(n) = ui::pick(
        "Personal catalog",
        "Status in personal homes or PATH",
        &rows,
    )?
    else {
        return Ok(());
    };
    let i = &stack::ITEMS[n];
    let mut actions = vec!["Install".to_owned(), "Update".to_owned()];
    if i.binary() {
        actions.push("Roll back managed executable".into());
    }
    let Some(action) = ui::pick(i.id, i.trigger, &actions)? else {
        return Ok(());
    };
    let verb = ["install", "update", "rollback"][action];
    if i.binary() {
        return run(h, &["stack", verb, i.id]);
    }
    let Some(dest) = ui::pick(
        "Personal destination",
        i.id,
        &["Claude".into(), "Codex".into(), "Both".into()],
    )?
    else {
        return Ok(());
    };
    run(
        h,
        &[
            "stack",
            verb,
            i.id,
            "--target",
            ["claude", "codex", "both"][dest],
        ],
    )
}
fn memory(h: &Home) -> Result<()> {
    let s = Store::open(h)?;
    ensure!(
        s.project.profile == "personal",
        "Open a registered personal project first"
    );
    let tasks = [
        "continue",
        "coding",
        "brand",
        "design",
        "architecture",
        "publish",
    ];
    let mut labels = vec!["Save a handoff".to_string()];
    labels.extend(tasks.iter().map(|s| format!("Read  {s}")));
    if let Some(n) = ui::pick("Shared memory", "Only the current registered root", &labels)? {
        if n == 0 {
            let done = ask("Completed (no private data)")?;
            let next = ask("Next step")?;
            ensure!(
                !done.is_empty() && !next.is_empty(),
                "Both fields are required"
            );
            let note = format!("## Completed\n\n{done}\n\n## Next\n\n{next}\n");
            oxrelay::context::review(&note)?;
            println!("{note}");
            if ask("Save this handoff? [y/N]")?.eq_ignore_ascii_case("y") {
                let current = Store::open(h)?;
                ensure!(s.project == current.project, "registration changed");
                println!("Saved {}", current.handoff(&note)?);
            }
        } else {
            run(h, &["handoff", "resume", "--task", tasks[n - 1]])?
        }
    }
    Ok(())
}
fn backup(h: &Home) -> Result<()> {
    let options = [
        "Export preferences".into(),
        "Import preferences".into(),
        "Skill transaction history".into(),
        "Roll back a skill transaction".into(),
    ];
    match ui::pick(
        "Backup and restore",
        "Exports omit accounts and notes",
        &options,
    )? {
        Some(0) => {
            let file = ask("New output file [oxrelay.setup.toml]")?;
            run(
                h,
                &[
                    "export",
                    "--setup",
                    "--output",
                    if file.is_empty() {
                        "oxrelay.setup.toml"
                    } else {
                        &file
                    },
                ],
            )
        }
        Some(1) => {
            let file = ask("Preferences file")?;
            run(h, &["init", "--from", &file])
        }
        Some(2) => run(h, &["history"]),
        Some(3) => {
            let id = ask("Transaction ID")?;
            run(h, &["rollback", &id])
        }
        _ => Ok(()),
    }
}
pub fn open(home: &Home) -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        println!("Open oxrelay in a terminal for the dashboard. Use --help for scripting.");
        return Ok(());
    }
    loop {
        let state = stack::saved(home);
        check_path(&state)?;
        let configured = state.try_exists()?;
        let status = if configured {
            stack::read(&state)
                .map(|s| {
                    format!(
                        "{:?}   /   {:?}   /   {} selected",
                        s.preset,
                        s.target,
                        s.extensions.len()
                    )
                })
                .unwrap_or_else(|_| "Setup needs review".into())
        } else {
            "Welcome   /   Configure personal projects".into()
        };
        let items = if configured {
            vec![
                "Overview and activation rules",
                "Projects",
                "Shared memory and handoffs",
                "Skills, agents, MCP and registry",
                "Install or update tools and skills",
                "Doctor and repair",
                "Privacy audit",
                "Backup and restore",
                "Settings and setup",
                "Exit",
            ]
        } else {
            vec!["Get started", "Import setup", "Exit"]
        };
        let labels = items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let Some(n) = ui::pick("oxrelay", &status, &labels)? else {
            break;
        };
        if n == items.len() - 1 {
            break;
        }
        let result = (|| -> Result<()> {
            if !configured {
                if n == 0 {
                    return run(home, &["init"]);
                }
                let file = ask("Preferences file")?;
                return run(home, &["init", "--from", &file]);
            }
            match n {
                0 => run(home, &["stack", "list"]),
                1 => {
                    for p in oxrelay::context::projects(home)?
                        .iter()
                        .filter(|p| p.profile == "personal")
                    {
                        println!("{}", p.root.display());
                    }
                    if ask("Add projects using setup? [y/N]")?.eq_ignore_ascii_case("y") {
                        run(home, &["init"])?;
                    }
                    Ok(())
                }
                2 => memory(home),
                3 => ui::run(home, "personal"),
                4 => extensions(home),
                5 => run(home, &["doctor", "--fix"]),
                6 => run(home, &["privacy", "audit"]),
                7 => backup(home),
                _ => run(home, &["init"]),
            }
        })();
        if let Err(e) = result {
            eprintln!("{e:#}");
        }
        if n != 3 {
            ask("Enter to return")?;
        }
    }
    Ok(())
}
