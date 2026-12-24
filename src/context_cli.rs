use super::{Flags, Home, PathBuf, Result, Subcommand, ensure};
use anyhow::Context;
use clap::Args;
use oxrelay::context::{self, Scope, Store};

#[derive(Subcommand)]
pub enum Project {
    /// Check the open folder without reading notes or registering it
    Detect,
    /// Preview or enroll the current personal project using the saved setup
    Onboard {
        #[arg(long)]
        brand: Option<String>,
        #[command(flatten)]
        flags: Flags,
    },
    /// Disable context for this root, keeping notes on disk
    Remove(Flags),
    /// Allow one exact project root to share notes
    Add {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        profile: String,
        #[arg(long)]
        brand: Option<String>,
        #[command(flatten)]
        flags: Flags,
    },
    List,
    Status,
}

fn describe(p: &context::Project) {
    println!(
        "{}  profile={}  brand={}",
        p.root.display(),
        p.profile,
        p.brand.as_deref().unwrap_or("-")
    );
}
impl Project {
    pub fn run(self, home: &Home) -> Result<()> {
        match self {
            Self::Detect => super::init::detect_project(home)?,
            Self::Onboard { brand, flags } => super::init::onboard(home, brand, flags)?,
            Self::Remove(flags) => {
                let project = Store::current(home)?;
                describe(&project);
                println!("Remove registration and keep stored notes.");
                if flags.approved()? {
                    Store::revoke(&project, home)?;
                }
            }
            Self::Add {
                path,
                profile,
                brand,
                flags,
            } => {
                let p = context::registration(home, &path, profile, brand)?;
                describe(&p);
                if flags.approved()? {
                    context::register(home, &p)?;
                    println!("Registered.")
                }
            }
            Self::List => {
                for p in context::projects(home)? {
                    describe(&p)
                }
            }
            Self::Status => describe(&Store::open(home)?.project),
        }
        Ok(())
    }
}

#[derive(Args)]
pub struct Note {
    name: String,
    #[arg(long, value_enum, default_value = "project")]
    scope: Scope,
}
#[derive(Args)]
pub struct Source {
    /// Reviewed Markdown inside the registered project
    #[arg(long)]
    file: PathBuf,
    #[command(flatten)]
    flags: Flags,
}
impl Source {
    fn preview(&self, s: &Store, label: &str) -> Result<Option<String>> {
        let text = s.input(&self.file)?;
        describe(&s.project);
        println!(
            "Destination {label} / {} bytes\n---\n{text}\n---",
            text.len()
        );
        Ok(self.flags.approved()?.then_some(text))
    }
}
#[derive(Subcommand)]
pub enum Memory {
    /// Save a reviewed file as a new note
    Add {
        #[command(flatten)]
        note: Note,
        #[command(flatten)]
        source: Source,
    },
    /// Import one curated Claude Markdown file, without scanning provider homes
    Import {
        #[arg(value_parser=["claude"])]
        provider: String,
        #[command(flatten)]
        note: Note,
        #[command(flatten)]
        source: Source,
    },
    List,
    Search {
        query: String,
    },
    /// Write one note to stdout for review or redirection
    Export(Note),
}
impl Memory {
    pub fn run(self, home: &Home) -> Result<()> {
        let s = Store::open(home)?;
        match self {
            Self::Add { note, source } | Self::Import { note, source, .. } => {
                oxrelay::slug(&note.name)?;
                ensure!(
                    !s.ids(note.scope)?.contains(&note.name),
                    "note already exists"
                );
                if let Some(text) =
                    source.preview(&s, &format!("{}/{}", note.scope.label(), note.name))?
                {
                    s.add(note.scope, &note.name, &text)?;
                    println!("Saved.");
                }
            }
            Self::Export(note) => print!("{}", s.read(note.scope, &note.name)?),
            Self::List | Self::Search { .. } => {
                let query = if let Self::Search { query } = self {
                    Some(query.to_lowercase())
                } else {
                    None
                };
                for scope in s.scopes() {
                    for id in s.ids(scope)? {
                        if let Some(q) = &query
                            && !id.contains(q)
                            && !s.read(scope, &id)?.to_lowercase().contains(q)
                        {
                            continue;
                        }
                        println!("{}/{}", scope.label(), id);
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Subcommand)]
pub enum Handoff {
    /// Record a short reviewed checkpoint without a Markdown file
    Capture {
        #[arg(long)]
        done: String,
        #[arg(long)]
        next: String,
        #[command(flatten)]
        flags: Flags,
    },
    /// Build a handoff from the end of a Claude Code session, for example after its limit ran out
    Recover {
        /// Use this session instead of the most recent one
        #[arg(long)]
        session: Option<String>,
        #[command(flatten)]
        flags: Flags,
    },
    /// Append a reviewed project summary
    Create(Source),
    /// Print the latest summary or a specific ID
    Show {
        id: Option<String>,
    },
    List,
    /// Load only relevant notes. Use --all for the previous full view
    Resume {
        #[arg(long, value_enum, conflicts_with = "all")]
        task: Option<Task>,
        #[arg(long)]
        all: bool,
        #[arg(long,default_value_t=4000,value_parser=clap::value_parser!(u32).range(128..=262144))]
        max_chars: u32,
    },
}
#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Task {
    Continue,
    Coding,
    Brand,
    Publish,
    Design,
    Architecture,
}
impl Task {
    fn relevant(self, scope: Scope, id: &str) -> bool {
        match self {
            Self::Continue => {
                matches!(scope, Scope::Project) && matches!(id, "progress" | "context")
            }
            Self::Coding => matches!(scope, Scope::Global) && id == "coding-style",
            Self::Brand => {
                matches!(scope, Scope::Brand)
                    && matches!(id, "identity" | "ox-brand" | "brand-guide")
            }
            Self::Publish => {
                matches!(scope, Scope::Brand)
                    && matches!(id, "github" | "publishing" | "repositories")
            }
            Self::Design => {
                matches!(scope, Scope::Brand) && matches!(id, "identity" | "design" | "ox-brand")
            }
            Self::Architecture => {
                matches!(scope, Scope::Project)
                    && matches!(id, "context" | "architecture" | "decisions")
            }
        }
    }
}
impl Handoff {
    pub fn run(self, home: &Home) -> Result<()> {
        let s = Store::open(home)?;
        match self {
            Self::Capture { done, next, flags } => {
                ensure!(
                    !done.trim().is_empty() && !next.trim().is_empty(),
                    "describe completed and remaining work"
                );
                let text = format!("## Completed\n\n{done}\n\n## Next\n\n{next}\n");
                context::review(&text)?;
                describe(&s.project);
                println!("{text}");
                if flags.approved()? {
                    println!("Saved handoff {}", s.handoff(&text)?);
                }
            }
            Self::Recover { session, flags } => {
                let sessions = super::recover::sessions(home, &s.project, session.as_deref())?;
                let (chosen, others) = sessions.split_first().context("no session")?;
                let text = super::recover::note(chosen, &s.project.root);
                context::review(&text)?;
                describe(&s.project);
                println!("{text}");
                for (i, x) in others.iter().enumerate() {
                    if i == 0 {
                        println!("Other sessions, select one with --session ID");
                    }
                    println!("  {}  {} UTC  {}", x.id, x.last, x.title());
                }
                if flags.approved()? {
                    println!("Saved handoff {}", s.handoff(&text)?);
                }
            }
            Self::Create(source) => {
                if let Some(text) = source.preview(&s, "project handoff")? {
                    println!("Saved handoff {}", s.handoff(&text)?)
                }
            }
            Self::Show { id } => print!("{}", s.show(id)?),
            Self::List => {
                for id in s.history()? {
                    println!("{id}")
                }
            }
            Self::Resume {
                task,
                all,
                max_chars,
            } => {
                let task = task.unwrap_or(Task::Continue);
                let mut out = if !all && !matches!(task, Task::Continue) {
                    String::new()
                } else if s.history()?.is_empty() {
                    "No handoff yet.\n".into()
                } else {
                    format!(
                        "# Latest handoff\n\n{}\n\n{}\n",
                        s.freshness()?,
                        s.show(None)?
                    )
                };
                for scope in s.scopes() {
                    for id in s.ids(scope)? {
                        if !all
                            && (!task.relevant(scope, &id)
                                || out.chars().count() >= max_chars as usize)
                        {
                            continue;
                        }
                        out.push_str(&format!(
                            "\n## {}/{id}\n\n{}\n",
                            scope.label(),
                            s.read(scope, &id)?
                        ));
                    }
                }
                if !all && let Some((idx, _)) = out.char_indices().nth(max_chars as usize) {
                    out.truncate(idx);
                    eprintln!("Context shortened. Use --all or memory export for details.");
                }
                print!("{out}");
            }
        }
        Ok(())
    }
}
#[derive(Subcommand)]
pub enum Privacy {
    /// Verify that the current root is registered
    Check,
    /// Inspect visible notes and all handoffs for risky content
    Audit,
}
impl Privacy {
    pub fn run(self, home: &Home) -> Result<()> {
        let s = Store::open(home)?;
        describe(&s.project);
        if matches!(self, Self::Audit) {
            let mut count = 0;
            let mut issues = 0;
            for scope in s.scopes() {
                for id in s.ids(scope)? {
                    count += 1;
                    if let Err(e) = s.read(scope, &id) {
                        println!("! {}/{id} {e}", scope.label());
                        issues += 1
                    }
                }
            }
            for id in s.history()? {
                count += 1;
                if let Err(e) = s.show(Some(id.clone())) {
                    println!("! handoff/{id} {e}");
                    issues += 1
                }
            }
            let noun = if count == 1 { "document" } else { "documents" };
            println!("Checked {count} {noun}.");
            ensure!(issues == 0, "{issues} privacy finding(s)");
        }
        Ok(())
    }
}
