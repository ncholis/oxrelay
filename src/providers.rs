use super::{Flags, Home, Options, PathBuf, Result, Subcommand, Target, choose, execute};
use anyhow::{Context, ensure};
use oxrelay::{
    Plan, check_path,
    context::{self, Store},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;

#[derive(Subcommand)]
pub enum Agent {
    /// List native agent definitions without reading their instructions
    List {
        #[arg(long)]
        profile: String,
    },
    /// Generate native definitions from a portable TOML role
    Add {
        source: PathBuf,
        #[command(flatten)]
        options: Options,
    },
    Update {
        source: PathBuf,
        #[command(flatten)]
        options: Options,
    },
    Remove {
        name: String,
        #[command(flatten)]
        options: Options,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Role {
    name: String,
    description: String,
    instructions: String,
}
#[derive(Serialize)]
struct Codex<'a> {
    name: &'a str,
    description: &'a str,
    developer_instructions: &'a str,
}

fn roots(home: &Home, profile: &str) -> Result<[PathBuf; 2]> {
    if profile == "project" {
        let cwd = std::env::current_dir()?;
        return Ok([cwd.join(".claude"), cwd.join(".codex")]);
    }
    home.roots(profile)
}
pub fn agents(home: &Home, profile: &str) -> Result<Vec<String>> {
    let mut rows = vec![];
    for (i, root) in roots(home, profile)?.iter().enumerate() {
        let dir = root.join("agents");
        check_path(&dir)?;
        if !dir.try_exists()? {
            continue;
        }
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            check_path(&path)?;
            if path.is_file() && path.extension().is_some_and(|s| s == ["md", "toml"][i]) {
                rows.push(format!(
                    "{:<8} {}",
                    ["Claude", "Codex"][i],
                    path.file_name().unwrap().to_string_lossy().escape_debug()
                ));
            }
        }
    }
    rows.sort();
    Ok(rows)
}
impl Agent {
    pub fn run(self, home: &Home) -> Result<()> {
        let update = matches!(self, Self::Update { .. });
        let (options, name, source) = match self {
            Self::List { profile } => {
                for row in agents(home, &profile)? {
                    println!("{row}")
                }
                return Ok(());
            }
            Self::Remove { name, options } => (options, name, None),
            Self::Add { source, options } | Self::Update { source, options } => {
                (options, String::new(), Some(source))
            }
        };
        let (profile, indices) = choose(home, &options)?;
        let (name, docs) = if let Some(source) = source {
            let source = home.source_path(&profile, &source)?;
            ensure!(
                source.is_file() && source.metadata()?.len() <= 262144,
                "expected a role file up to 256 KiB"
            );
            let raw = fs::read_to_string(source)?;
            context::review(&raw)?;
            let Role {
                name,
                description,
                instructions,
            } = toml::from_str(&raw)
                .ok()
                .context("invalid role TOML, expected name, description and instructions")?;
            oxrelay::slug(&name)?;
            context::review(&description)?;
            context::review(&instructions)?;
            let claude = format!(
                "---\nname: {name}\ndescription: {}\n---\n\n{}\n",
                serde_json::to_string(&description)?,
                instructions.trim()
            );
            let codex = toml::to_string(&Codex {
                name: &name,
                description: &description,
                developer_instructions: &instructions,
            })?;
            (name, Some([claude, codex]))
        } else {
            (name, None)
        };
        let project = profile == "project";
        let plan = Plan::agent(home, profile, indices, name, docs, update)?;
        execute(plan, project, &options.flags).map(|_| ())
    }
}

#[derive(Subcommand)]
pub enum Mcp {
    /// Print server names and transport types without commands or secret values
    List {
        #[arg(long)]
        profile: String,
    },
    /// Print a project-bound config snippet for one provider
    Config {
        #[arg(long, value_enum)]
        target: Target,
    },
    /// Run a read-only JSON-RPC server on stdin and stdout
    Serve {
        #[arg(long)]
        project: Option<PathBuf>,
    },
    /// Create project configuration only if the target file does not exist
    Connect {
        #[arg(long, value_enum)]
        target: Target,
        #[command(flatten)]
        flags: Flags,
    },
    /// Remove only unchanged oxrelay-only project configuration
    Disconnect {
        #[arg(long, value_enum)]
        target: Target,
        #[command(flatten)]
        flags: Flags,
    },
}
pub fn servers(home: &Home, profile: &str) -> Result<Vec<String>> {
    let [claude, codex] = roots(home, profile)?;
    let config = match profile {
        "project" => std::env::current_dir()?.join(".mcp.json"),
        "work" => home.0.join(".claude.json"),
        _ => claude.join(".claude.json"),
    };
    let mut rows = vec![];
    for (i, path) in [config, codex.join("config.toml")].iter().enumerate() {
        check_path(path)?;
        if !path.try_exists()? {
            continue;
        }
        ensure!(
            path.is_file() && path.metadata()?.len() <= 8 * 1024 * 1024,
            "invalid provider config"
        );
        let raw = fs::read_to_string(path)?;
        let data: serde_json::Value = if i == 0 {
            serde_json::from_str(&raw)
                .ok()
                .context("invalid Claude config")?
        } else {
            let t = toml::from_str::<toml::Table>(&raw)
                .ok()
                .context("invalid Codex config")?;
            serde_json::to_value(t)
                .ok()
                .context("invalid Codex table")?
        };
        if let Some(table) = data.get(["mcpServers", "mcp_servers"][i]) {
            for (name, server) in table.as_object().context("invalid server map")? {
                let kind = if server.get("command").is_some() {
                    "stdio"
                } else if server.get("url").is_some() {
                    "remote"
                } else {
                    "other"
                };
                rows.push(format!(
                    "{:<8} {:<8} {}",
                    ["Claude", "Codex"][i],
                    kind,
                    name.escape_debug()
                ));
            }
        }
    }
    Ok(rows)
}
fn config(home: &Home, target: Target) -> Result<(PathBuf, String)> {
    let exe = std::env::current_exe()?;
    let root = std::env::current_dir()?;
    project_config(home, target, &root, &exe)
}
pub(super) fn project_config(
    home: &Home,
    target: Target,
    root: &std::path::Path,
    exe: &std::path::Path,
) -> Result<(PathBuf, String)> {
    let args = json!(["--home", home.0, "mcp", "serve", "--project", root]);
    let entry = json!({"command":exe,"args":args});
    match target {
        Target::Claude => Ok((
            root.join(".mcp.json"),
            serde_json::to_string_pretty(&json!({"mcpServers":{"oxrelay":entry}}))?,
        )),
        Target::Codex => Ok((
            root.join(".codex/config.toml"),
            toml::to_string(&json!({"mcp_servers":{"oxrelay":entry}}))?,
        )),
        Target::Both => anyhow::bail!("choose claude or codex separately for MCP config"),
    }
}
impl Mcp {
    pub fn run(self, home: &Home) -> Result<()> {
        let remove = matches!(self, Self::Disconnect { .. });
        match self {
            Self::List { profile } => {
                for row in servers(home, &profile)? {
                    println!("{row}")
                }
            }
            Self::Serve { project } => {
                if let Some(p) = project {
                    check_path(&p)?;
                    std::env::set_current_dir(p)?;
                }
                super::server::serve(home)?;
            }
            Self::Config { target } => {
                Store::open(home)?;
                println!("{}", config(home, target)?.1)
            }
            Self::Connect { target, flags } | Self::Disconnect { target, flags } => {
                if !remove {
                    Store::open(home)?;
                }
                let (path, body) = config(home, target)?;
                check_path(&path)?;
                if remove {
                    ensure!(
                        fs::read_to_string(&path)? == body,
                        "configuration differs, refusing removal"
                    );
                } else {
                    ensure!(
                        !path.try_exists()?,
                        "file exists, use mcp config and merge manually"
                    );
                }
                println!(
                    "{} {}\n{body}",
                    if remove { "Remove" } else { "Create" },
                    path.display()
                );
                if flags.approved()? {
                    check_path(&path)?;
                    if remove {
                        ensure!(fs::read_to_string(&path)? == body, "configuration changed");
                        fs::remove_file(path)?;
                    } else {
                        Store::open(home)?;
                        use std::io::Write;
                        let dir = path.parent().unwrap();
                        fs::create_dir_all(dir)?;
                        let mut file = tempfile::NamedTempFile::new_in(dir)?;
                        file.write_all(body.as_bytes())?;
                        file.persist_noclobber(path)?;
                    }
                }
            }
        }
        Ok(())
    }
}
