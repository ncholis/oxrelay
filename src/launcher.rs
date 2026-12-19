use anyhow::{Context, Result, ensure};
use oxrelay::{Home, check_path, context::Store};
use std::{env, ffi::OsString, process::Command};

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Provider {
    Claude,
    Codex,
}

// Never let the OS find a same-named executable in the current project first.
fn command(
    home: &Home,
    profile: &str,
    target: Provider,
    account: Option<String>,
) -> Result<Command> {
    let [claude, mut codex] = home.roots(profile)?;
    for root in [&claude, &codex] {
        check_path(root)?;
    }
    let selected = match target {
        Provider::Claude => &claude,
        Provider::Codex => &codex,
    };
    ensure!(selected.is_dir(), "run setup for this profile first");
    if let Some(account) = account {
        ensure!(
            matches!(target, Provider::Codex),
            "--account is only available for Codex"
        );
        oxrelay::slug(&account)?;
        codex = codex.join("accounts").join(account);
        check_path(&codex)?;
        std::fs::create_dir_all(&codex)?;
    }
    let name = match target {
        Provider::Claude => "claude",
        Provider::Codex => "codex",
    };
    let file = format!("{name}{}", env::consts::EXE_SUFFIX);
    let path = env::var_os("PATH").context("PATH is missing")?;
    let program = env::split_paths(&path)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(&file))
        .find(|p| p.is_file())
        .with_context(|| format!("{file} not found on PATH"))?;
    let exe = env::current_exe()?;
    let mut managed = Vec::new();
    if profile == "personal" {
        for tool in crate::stack::ITEMS.iter().filter(|i| i.binary()) {
            if let Some(dir) = crate::tools::active(home, tool.id)? {
                managed.push(dir);
            }
        }
    }
    let mut cmd = Command::new(program);
    cmd.env("CLAUDE_CONFIG_DIR", claude)
        .env("CODEX_HOME", codex)
        .env("OXRELAY_HOME", &home.0)
        .env(
            "PATH",
            env::join_paths(
                exe.parent()
                    .into_iter()
                    .map(|p| p.to_owned())
                    .chain(managed)
                    .chain(env::split_paths(&path)),
            )?,
        );
    for key in [
        "SSH_AUTH_SOCK",
        "SSH_AGENT_PID",
        "GIT_SSH",
        "GIT_SSH_COMMAND",
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "ANTHROPIC_BASE_URL",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "OPENAI_API_KEY",
        "OPENAI_BASE_URL",
        "CODEX_API_KEY",
        "CODEX_ACCESS_TOKEN",
        "CODEX_AUTH_TOKEN",
    ] {
        cmd.env_remove(key);
    }
    Ok(cmd)
}

pub fn run(
    home: &Home,
    profile: &str,
    target: Provider,
    account: Option<String>,
    args: Vec<OsString>,
) -> Result<()> {
    let project = Store::open(home)?.project;
    ensure!(
        project.profile == profile,
        "project belongs to a different profile"
    );
    let status = command(home, profile, target, account)?
        .args(args)
        .status()?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}
