use crate::providers;
use anyhow::{Result, ensure};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use oxrelay::{Home, Operation, Plan, catalog, check_path, context::Store};
use std::{
    fs,
    io::{self, IsTerminal, Write},
    path::Path,
};

const TABS: [&str; 5] = ["Skills", "Agents", "MCP", "Registry", "Memory"];
const EMBER: Color = Color::Rgb {
    r: 247,
    g: 76,
    b: 0,
};
const INK: Color = Color::Rgb {
    r: 230,
    g: 237,
    b: 243,
};
const DIM: Color = Color::Rgb {
    r: 160,
    g: 171,
    b: 186,
};

struct Terminal;
impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), ResetColor, Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}
fn rows(home: &Home, profile: &str, tab: usize) -> Result<Vec<String>> {
    match tab {
        0 => {
            let mut items = vec![];
            for (idx, root) in home.roots(profile)?.iter().enumerate() {
                let dir = root.join("skills");
                check_path(&dir)?;
                if !dir.try_exists()? {
                    continue;
                }
                for entry in fs::read_dir(dir)? {
                    let entry = entry?;
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') {
                        continue;
                    }
                    let tag = if check_path(&entry.path()).is_err() {
                        "[link skipped]"
                    } else if entry.path().is_dir() {
                        ""
                    } else {
                        continue;
                    };
                    items.push(format!("{:<9} {name} {tag}", ["Claude", "Codex"][idx]));
                }
            }
            items.sort();
            Ok(items)
        }
        1 => providers::agents(home, profile),
        2 => providers::servers(home, profile),
        3 => catalog::list(home, profile),
        _ => {
            let s = Store::open(home)?;
            ensure!(
                s.project.profile == profile,
                "This directory belongs to another profile."
            );
            let mut notes = vec![];
            for scope in s.scopes() {
                for id in s.ids(scope)? {
                    notes.push(format!("{:<9} {id}", scope.label()))
                }
            }
            for id in s.history()?.iter().rev() {
                notes.push(format!("handoff   {id}"))
            }
            Ok(notes)
        }
    }
}
fn line(out: &mut impl Write, y: u16, w: u16, color: Color, text: &str) -> Result<()> {
    let clean: String = text
        .chars()
        .filter(|c| !c.is_control())
        .take(w.saturating_sub(2) as usize)
        .collect();
    queue!(out, MoveTo(1, y), SetForegroundColor(color), Print(clean))?;
    Ok(())
}
pub fn run(home: &Home, profile: &str) -> Result<()> {
    ensure!(
        io::stdout().is_terminal() && io::stdin().is_terminal(),
        "tui requires a terminal"
    );
    ensure!(
        home.names()?.iter().any(|p| p == profile),
        "register this profile first"
    );
    terminal::enable_raw_mode()?;
    let _screen = Terminal;
    let mut out = io::stdout();
    execute!(out, EnterAlternateScreen, Hide)?;
    let (mut tab, mut cursor) = (0usize, 0usize);
    let mut message = String::new();
    let mut choose = false;
    let mut sync = false;
    let mut pending = None::<Plan>;
    let mut items = rows(home, profile, tab).unwrap_or_else(|e| vec![format!("! {e}")]);
    loop {
        let (w, h) = terminal::size()?;
        queue!(out, Clear(ClearType::All))?;
        if h < 10 || w < 42 {
            line(&mut out, 0, w, EMBER, "Resize terminal or press q")?;
        } else {
            line(
                &mut out,
                0,
                w,
                EMBER,
                &format!(
                    "oxrelay   /   {profile}   ·   v{}",
                    env!("CARGO_PKG_VERSION")
                ),
            )?;
            let tabs = TABS
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    if i == tab {
                        format!("[{t}]")
                    } else {
                        t.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("  ");
            line(&mut out, 2, w, INK, &tabs)?;
            let count = (h - 8) as usize;
            let start = cursor.saturating_sub(count - 1);
            if items.is_empty() {
                line(&mut out, 4, w, DIM, "No entries for this profile.")?;
            }
            for (n, row) in items.iter().skip(start).take(count).enumerate() {
                let selected = n + start == cursor;
                line(
                    &mut out,
                    4 + n as u16,
                    w,
                    if selected { EMBER } else { INK },
                    &format!("{} {row}", if selected { ">" } else { " " }),
                )?;
            }
            line(&mut out, h - 3, w, EMBER, &message)?;
            let help = if pending.is_some() {
                "y Apply    Esc Cancel"
            } else if choose {
                "1 Claude    2 Codex    3 Both    Esc Cancel"
            } else {
                "Tab Switch   ↑↓ Move   r Refresh   Registry: i Install / s Sync   q Quit"
            };
            line(&mut out, h - 1, w, DIM, help)?;
        }
        out.flush()?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        use KeyCode::*;
        if key.code == Char('q')
            || key.code == Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)
        {
            break;
        }
        if key.code == Esc {
            pending = None;
            choose = false;
            message.clear();
            continue;
        }
        if h < 10 || w < 42 {
            continue;
        }
        if pending.is_some() {
            if key.code == Char('y') {
                let plan = pending.take().unwrap();
                message = match plan.apply() {
                    Ok(id) => {
                        if profile == "personal"
                            && let Err(e) = crate::activation::refresh(home)
                        {
                            format!("Installed {id}. Check doctor ({e})")
                        } else {
                            format!("Installed. Rollback ID {id}")
                        }
                    }
                    Err(e) => format!("! {e}"),
                };
            }
            continue;
        }
        if choose {
            let (indices, label): (&[usize], _) = match key.code {
                Char('1') => (&[0], "Claude"),
                Char('2') => (&[1], "Codex"),
                Char('3') => (&[0, 1], "both"),
                _ => continue,
            };
            choose = false;
            let name = items[cursor].split_whitespace().next().unwrap_or_default();
            match catalog::Source::resolve(home, profile, Path::new(&format!("registry:{name}")))
                .and_then(|s| {
                    Ok(Plan::new(
                        home,
                        profile.into(),
                        indices,
                        if sync {
                            Operation::Sync(s.dir)
                        } else {
                            Operation::Add(s.dir)
                        },
                    )?
                    .with_origin(Some(s.origin)))
                }) {
                Ok(p) if !p.is_empty() => {
                    pending = Some(p);
                    let action = if sync { "Sync (replace)" } else { "Install" };
                    message = format!("{action} to {label} / {profile}  {name}?");
                }
                Ok(_) => message = "Already installed.".into(),
                Err(e) => message = format!("! {e}"),
            }
            continue;
        }
        match key.code {
            Char('i' | 's') if tab == 3 && !items.is_empty() && !items[cursor].starts_with('!') => {
                sync = key.code == Char('s');
                choose = true;
                message = "Choose destination".into();
                continue;
            }
            Tab | Right => tab = (tab + 1) % TABS.len(),
            BackTab | Left => tab = (tab + TABS.len() - 1) % TABS.len(),
            Down | Char('j') => {
                cursor = (cursor + 1).min(items.len().saturating_sub(1));
                continue;
            }
            Up | Char('k') => {
                cursor = cursor.saturating_sub(1);
                continue;
            }
            Char('r') => (),
            _ => continue,
        }
        cursor = 0;
        message.clear();
        items = rows(home, profile, tab).unwrap_or_else(|e| vec![format!("! {e}")]);
    }
    Ok(())
}

pub(crate) fn pick(title: &str, caption: &str, items: &[String]) -> Result<Option<usize>> {
    ensure!(!items.is_empty(), "empty menu");
    terminal::enable_raw_mode()?;
    let _screen = Terminal;
    let mut out = io::stdout();
    execute!(out, EnterAlternateScreen, Hide)?;
    let mut pos = 0usize;
    loop {
        let (w, h) = terminal::size()?;
        queue!(out, Clear(ClearType::All))?;
        if h < 9 || w < 35 {
            line(&mut out, 0, w, EMBER, "Resize terminal or press q")?;
        } else {
            line(
                &mut out,
                1,
                w,
                EMBER,
                &format!("  {title}    /    v{}", env!("CARGO_PKG_VERSION")),
            )?;
            line(&mut out, 2, w, DIM, &format!("  {caption}"))?;
            let count = usize::from(h - 7);
            let offset = (pos + 1).saturating_sub(count);
            for (n, item) in items.iter().enumerate().skip(offset).take(count) {
                let marker = if n == pos { ">" } else { " " };
                line(
                    &mut out,
                    4 + (n - offset) as u16,
                    w,
                    if n == pos { EMBER } else { INK },
                    &format!("  {marker}  {item}"),
                )?;
            }
            line(
                &mut out,
                h - 2,
                w,
                DIM,
                "  Up/Down   Enter open   Esc back   q close",
            )?;
        }
        out.flush()?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Ok(None);
        }
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
            KeyCode::Enter if h >= 9 && w >= 35 => return Ok(Some(pos)),
            KeyCode::Up | KeyCode::Char('k') => pos = (pos + items.len() - 1) % items.len(),
            KeyCode::Down | KeyCode::Char('j') => pos = (pos + 1) % items.len(),
            _ => (),
        }
    }
}
