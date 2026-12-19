use super::{Flags, Home, PathBuf, Result, Subcommand, ensure};
use clap::Args;
use oxrelay::context::{self, Scope, Store};

#[derive(Subcommand)]
pub enum Project {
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
            Self::Remove(flags) => {
                let store = Store::open(home)?;
                describe(&store.project);
                println!("Remove registration and keep stored notes.");
                if flags.approved()? {
                    store.unregister(home)?;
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
    /// Append a reviewed project summary
    Create(Source),
    /// Print the latest summary or a specific ID
    Show {
        id: Option<String>,
    },
    List,
    /// Print the latest summary and visible notes as Markdown
    Resume,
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
            Self::Resume => {
                let mut out = if s.history()?.is_empty() {
                    "No handoff yet.\n".into()
                } else {
                    format!("# Latest handoff\n\n{}\n", s.show(None)?)
                };
                for scope in s.scopes() {
                    for id in s.ids(scope)? {
                        out.push_str(&format!(
                            "\n## {}/{id}\n\n{}\n",
                            scope.label(),
                            s.read(scope, &id)?
                        ));
                    }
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
