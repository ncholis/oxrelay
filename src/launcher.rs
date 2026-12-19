use anyhow::{Context, Result, ensure};
use oxrelay::{Home, check_path, context::Store};
use std::{env, ffi::OsString, process::Command};

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Provider {
    Claude,
    Codex,
}

// Never let the OS find a same-named executable in the current project first.
fn command(home: &Home, profile: &str, target: Provider) -> Result<Command> {
    let [claude, codex] = home.roots(profile)?;
    for root in [&claude, &codex] {
        check_path(root)?;
        ensure!(root.is_dir(), "run setup for this profile first");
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
    ] {
        cmd.env_remove(key);
    }
    Ok(cmd)
}

pub fn run(home: &Home, profile: &str, target: Provider, args: Vec<OsString>) -> Result<()> {
    let project = Store::open(home)?.project;
    ensure!(
        project.profile == profile,
        "project belongs to a different profile"
    );
    let status = command(home, profile, target)?.args(args).status()?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}
