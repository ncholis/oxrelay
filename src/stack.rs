use super::{Flags, Target, ask};
use anyhow::{Context, Result, ensure};
use oxrelay::{Home, check_path};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, clap::ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Lite,
    #[default]
    Standard,
    Advanced,
    Custom,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub format: u8,
    pub preset: Preset,
    pub target: Target,
    pub focus: Vec<String>,
    pub extensions: Vec<String>,
    pub skip_extensions: bool,
    pub desktop: bool,
    pub mcp: bool,
}
pub struct Item {
    pub id: &'static str,
    pub source: &'static str,
    pub trigger: &'static str,
}
pub const ITEMS: &[Item] = &[
    Item {
        id: "rtk",
        source: "rtk-ai/rtk@a73d9bb7546d175c1fcf2cf3bc9a0dd3e1bd6caa",
        trigger: "Compress verbose terminal output",
    },
    Item {
        id: "ponytail",
        source: "SuperCodeAgents/ponytail-skill@09c434ab73ca43761c5d8b0c5d341926c2fba710/skills/ponytail",
        trigger: "Prefer simple implementations when coding",
    },
    Item {
        id: "caveman",
        source: "JuliusBrussee/caveman@c5fea1e0b4f1a619f1c92f0ca5faa78d746bff97/skills/caveman",
        trigger: "Only on explicit request for terse answers",
    },
    Item {
        id: "find-skills",
        source: "vercel-labs/skills@97dc068369c333513f644050f39315cb745d73d4/skills/find-skills",
        trigger: "Discover skills on request",
    },
    Item {
        id: "graphify",
        source: "Graphify-Labs/graphify@05849b4d4fca94a4cba8b70501346720246106ed",
        trigger: "Cross-module architecture or impact analysis only. Ask before indexing. Keep graphs local",
    },
    Item {
        id: "oxmap-mcp",
        source: "oxcorp-id/oxmap-mcp@75c344bc003470737b70262e48ad698d6b6a6d3d",
        trigger: "Focused symbol lookup if separately connected",
    },
    Item {
        id: "rust-best-practices",
        source: "massimodeluisa/rust-best-practices-skill@0061c338c48baec1d08c8a5541f0b2698324cb86/skills/rust-best-practices",
        trigger: "Rust implementation and review",
    },
    Item {
        id: "rust-patterns",
        source: "affaan-m/ECC@794513ac4b188d2bca645a9e44e258c89c8ba92e/skills/rust-patterns",
        trigger: "Rust design decisions",
    },
    Item {
        id: "impeccable",
        source: "pbakaus/impeccable@46fe6de8d5e75961bf8c950f2b6126ca9044c7a6/.agents/skills/impeccable",
        trigger: "Visual polish and UI review",
    },
    Item {
        id: "frontend-design",
        source: "anthropics/skills@c82f95bc9d46711013adb11f692bcd915f559ce0/skills/frontend-design",
        trigger: "Build frontend interfaces",
    },
    Item {
        id: "interface-design",
        source: "Dammyjay93/interface-design@2f9be3206855bcb2d1d0af262c8bae25cba6658d/.claude/skills/interface-design",
        trigger: "Dashboard and application UI",
    },
    Item {
        id: "web-design-guidelines",
        source: "vercel-labs/agent-skills@18e8440f8e9eebe072fe1617bf19af957e942a97/skills/web-design-guidelines",
        trigger: "Web accessibility and interface audits",
    },
    Item {
        id: "skill-creator",
        source: "anthropics/skills@c82f95bc9d46711013adb11f692bcd915f559ce0/skills/skill-creator",
        trigger: "Create a new skill on request",
    },
];
impl Item {
    pub fn binary(&self) -> bool {
        matches!(self.id, "rtk" | "graphify" | "oxmap-mcp")
    }
    pub(crate) fn status(&self, h: &Home) -> Result<String> {
        if self.binary() {
            if super::tools::active(h, self.id)?.is_some() {
                return Ok("managed".into());
            }
            let found = std::env::var_os("PATH").is_some_and(|paths| {
                std::env::split_paths(&paths)
                    .filter(|p| p.is_absolute())
                    .any(|p| {
                        p.join(format!("{}{}", self.id, std::env::consts::EXE_SUFFIX))
                            .is_file()
                    })
            });
            return Ok(if found { "on PATH" } else { "available" }.into());
        }
        let mut found = vec![];
        for (p, provider) in h.roots("personal")?.iter().zip(["claude", "codex"]) {
            let dir = p.join("skills").join(self.id);
            if check_path(&dir).is_err() {
                return Ok("review linked path".into());
            }
            if dir.try_exists()? {
                found.push(if oxrelay::skill_name(&dir).is_ok_and(|n| n == self.id) {
                    provider
                } else {
                    "check existing skill"
                })
            }
        }
        Ok(if found.is_empty() {
            "absent in personal".into()
        } else {
            found.join("+")
        })
    }
}
pub fn item(id: &str) -> Result<&'static Item> {
    ITEMS
        .iter()
        .find(|i| i.id == id)
        .context("unknown extension. Run oxrelay stack list")
}
pub fn parse(input: &str) -> Vec<String> {
    input
        .split([',', ' '])
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}
pub fn read(p: &Path) -> Result<Setup> {
    check_path(p)?;
    ensure!(
        p.is_file() && fs::metadata(p)?.len() <= 16384,
        "expected setup TOML up to 16 KiB"
    );
    let s: Setup = toml::from_str(&fs::read_to_string(p)?)
        .map_err(|_| anyhow::anyhow!("invalid portable setup"))?;
    s.validate()?;
    Ok(s)
}
pub fn saved(home: &Home) -> PathBuf {
    home.state().join("setup.toml")
}
impl Setup {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.format == 1, "unsupported setup version");
        for f in &self.focus {
            ensure!(
                matches!(
                    f.as_str(),
                    "rust"
                        | "frontend"
                        | "backend"
                        | "cli"
                        | "oss"
                        | "devops"
                        | "python"
                        | "typescript"
                        | "javascript"
                        | "go"
                        | "mobile"
                        | "data"
                        | "game"
                        | "php"
                ),
                "unknown focus"
            )
        }
        for (index, id) in self.extensions.iter().enumerate() {
            ensure!(
                !self.extensions[..index].contains(id),
                "duplicate extension"
            );
            item(id)?;
        }
        ensure!(
            self.preset != Preset::Lite
                || (self.extensions.is_empty() && !self.mcp && self.skip_extensions),
            "Lite uses no extensions or MCP"
        );
        ensure!(
            !self.skip_extensions || self.extensions.is_empty(),
            "extensions disabled"
        );
        Ok(())
    }
    pub fn recommend(&mut self) {
        self.extensions.clear();
        if self.skip_extensions || matches!(self.preset, Preset::Lite | Preset::Custom) {
            return;
        }
        for i in ITEMS {
            let include = match i.id {
                "graphify" | "oxmap-mcp" | "skill-creator" => self.preset == Preset::Advanced,
                "rust-best-practices" | "rust-patterns" => self.focus.iter().any(|f| f == "rust"),
                "frontend-design" | "interface-design" | "impeccable" | "web-design-guidelines" => {
                    self.focus
                        .iter()
                        .any(|f| matches!(f.as_str(), "frontend" | "typescript" | "javascript"))
                }
                _ => true,
            };
            if include {
                self.extensions.push(i.id.into())
            }
        }
    }
    pub fn show(&self, h: &Home, all: bool) -> Result<()> {
        let mut out = Vec::new();
        writeln!(out, "Preset {:?}   Recommendations only", self.preset)?;
        if all || !self.extensions.is_empty() {
            writeln!(
                out,
                "Skills checked in personal homes only. Executables checked in managed tools and PATH."
            )?;
        }
        for i in ITEMS {
            let selected = self.extensions.iter().any(|n| n == i.id);
            if all || selected {
                writeln!(
                    out,
                    "{} {:22} {:18} {}",
                    if selected { "+" } else { " " },
                    i.id,
                    i.status(h)?,
                    i.trigger
                )?;
            }
        }
        send(&out)
    }
}
fn send(output: &[u8]) -> Result<()> {
    match std::io::stdout().lock().write_all(output) {
        Err(e)
            if e.kind() == std::io::ErrorKind::BrokenPipe
                || (cfg!(windows) && e.raw_os_error() == Some(232)) =>
        {
            Ok(())
        }
        result => Ok(result?),
    }
}
pub fn export(h: &Home, path: &Path) -> Result<()> {
    let s = read(&saved(h))?;
    let path = std::path::absolute(path)?;
    check_path(&path)?;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("missing parent")?)?;
    tmp.write_all(toml::to_string_pretty(&s)?.as_bytes())?;
    tmp.persist_noclobber(&path)?;
    println!("Saved preferences only to {}", path.display());
    Ok(())
}
#[derive(clap::Subcommand)]
pub enum Command {
    List,
    Rules,
    Install(Install),
    Update(Install),
    /// Switch a managed executable back to its previous revision
    Rollback {
        id: String,
        #[command(flatten)]
        flags: Flags,
    },
}
#[derive(clap::Args)]
pub struct Install {
    /// Restrict the skill to the current registered personal project
    #[arg(long, conflicts_with = "personal")]
    project: bool,
    id: String,
    #[arg(long, value_enum)]
    target: Option<Target>,
    /// Approve the isolated personal tool directory as destination
    #[arg(long)]
    personal: bool,
    #[command(flatten)]
    flags: Flags,
}
impl Command {
    pub fn run(self, h: &Home) -> Result<()> {
        let update = matches!(self, Self::Update(_));
        match self {
            Self::List | Self::Rules => {
                let path = saved(h);
                check_path(&path)?;
                if !path.try_exists()? && matches!(self, Self::List) {
                    let mut out = Vec::new();
                    for i in ITEMS {
                        writeln!(out, "{}  {}  {}", i.id, i.status(h)?, i.trigger)?;
                    }
                    return send(&out);
                }
                let s = read(&path)?;
                if matches!(self, Self::Rules) {
                    let store = oxrelay::context::Store::open(h)?;
                    ensure!(store.project.profile == "personal", "personal only");
                }
                s.show(h, matches!(self, Self::List))
            }
            Self::Rollback { id, flags } => super::tools::rollback(h, item(&id)?, flags),
            Self::Install(mut o) | Self::Update(mut o) => {
                let i = item(&o.id)?;
                println!(
                    "{}  https://github.com/{}",
                    i.id,
                    i.source.replace('@', "/tree/")
                );
                if i.binary() {
                    ensure!(
                        o.target.is_none() && !o.project,
                        "executables use --personal"
                    );
                    ensure!(
                        o.personal
                            || (!o.flags.yes
                                && !o.flags.dry_run
                                && matches!(
                                    ask("Install executable under personal oxrelay tools? [y/N]")?
                                        .as_str(),
                                    "y" | "yes"
                                )),
                        "choose --personal"
                    );
                    return super::tools::install(h, i, update, o.flags);
                }
                ensure!(!o.personal, "choose --target for skills");
                if o.target.is_none() {
                    ensure!(
                        !o.flags.yes && !o.flags.dry_run,
                        "choose --target claude, codex or both"
                    );
                    o.target = Some(
                        match ask("Personal destination [claude/codex/both]")?.as_str() {
                            "claude" => Target::Claude,
                            "codex" => Target::Codex,
                            "both" => Target::Both,
                            _ => anyhow::bail!("invalid destination"),
                        },
                    );
                }
                let profile = if o.project {
                    ensure!(
                        oxrelay::context::Store::open(h)?.project.profile == "personal",
                        "personal project required"
                    );
                    "project"
                } else {
                    "personal"
                };
                let source = oxrelay::catalog::Source::resolve(
                    h,
                    "personal",
                    Path::new(&format!("github:{}", i.source)),
                )?;
                ensure!(
                    oxrelay::skill_name(&source.dir)? == i.id,
                    "unexpected skill name"
                );
                let indices: &[usize] = match o.target {
                    Some(Target::Claude) => &[0],
                    Some(Target::Codex) => &[1],
                    _ => &[0, 1],
                };
                let op = if update {
                    oxrelay::Operation::Update(source.dir.clone())
                } else {
                    oxrelay::Operation::Add(source.dir.clone())
                };
                let plan = oxrelay::Plan::new(h, profile.into(), indices, op)?
                    .with_origin(Some(source.origin.clone()));
                super::execute_skill(h, plan, o.project, !o.project, &o.flags)
            }
        }
    }
}
pub fn offer(home: &Home, setup: &Setup) -> Result<()> {
    println!("Optional installs. Each item requires a separate destination and confirmation.");
    let selected = parse(&ask("IDs to install now [Enter to skip]")?);
    for id in selected {
        if !setup.extensions.contains(&id) {
            println!("Skipped unselected item");
            continue;
        }
        let i = item(&id)?;
        let status = i.status(home)?;
        if !matches!(status.as_str(), "absent in personal" | "available") {
            println!(
                "{} already detected ({status}). Use stack install or update separately.",
                i.id
            );
            continue;
        }
        let cmd = Command::Install(Install {
            id,
            target: None,
            personal: false,
            project: false,
            flags: Flags {
                yes: false,
                dry_run: false,
            },
        });
        if let Err(e) = cmd.run(home) {
            eprintln!("Extension skipped. {e:#}");
        }
    }
    Ok(())
}
