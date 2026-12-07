//! The nix-index command-not-found resolver, shared by the standalone
//! `nix-command-not-found` binary (zsh, bash) and built into tessh and
//! Tessera (`tessera command-not-found`): look a missing command up in
//! nix-index, pick a provider in a small terminal dropdown (mouse and
//! keyboard), remember the choice, and say how to run it with `nix run`.

use crossterm::{
    cursor::{Hide, MoveToColumn, MoveUp, Show},
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
        MouseButton, MouseEventKind,
    },
    execute, queue,
    style::{Color, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{self, Clear, ClearType},
};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::fd::AsRawFd,
    path::PathBuf,
    process::{self, Command, Stdio},
};
use unicode_width::UnicodeWidthChar;

/// The picks remembered per command (most recent first), and each
/// command's pick that runs without the menu (the last one chosen).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    #[serde(default)]
    picks: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    auto: BTreeMap<String, String>,
}

impl History {
    fn recent(&self, command: &str) -> Vec<String> {
        self.picks.get(command).cloned().unwrap_or_default()
    }
    /// Run this one without asking, for a command set to always.
    fn automatic(&self, command: &str) -> Option<String> {
        self.auto.get(command).cloned()
    }
}

/// What to do with a missing command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Run this argv (nix run …) instead of the missing command.
    Run(Vec<OsString>),
    /// Nothing in nix-index has it.
    NotFound,
    /// Esc/Ctrl-C in the dropdown: nothing runs, status 130.
    Cancelled,
}

fn state_path() -> io::Result<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .ok_or_else(|| io::Error::other("HOME or XDG_STATE_HOME must be set"))?;
    Ok(base.join("nix-command-not-found/history.json"))
}

fn read_history() -> io::Result<History> {
    match fs::read(state_path()?) {
        Ok(bytes) => {
            // (The first version was the picks map alone.)
            Ok(serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                let old: BTreeMap<String, Vec<String>> =
                    serde_json::from_slice(&bytes).unwrap_or_default();
                History {
                    picks: old,
                    auto: BTreeMap::new(),
                }
            }))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(History::default()),
        Err(e) => Err(e),
    }
}

fn change_history(change: impl FnOnce(&mut History)) -> io::Result<()> {
    let path = state_path()?;
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("history.lock"))?;
    lock.lock()?;
    let mut history = read_history()?;
    change(&mut history);
    let tmp = dir.join(format!("history.{}.tmp", process::id()));
    let result = (|| {
        let mut file = File::create(&tmp)?;
        serde_json::to_writer(&mut file, &history)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        fs::rename(&tmp, &path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

fn providers(text: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        // Parenthesized entries only identify a reverse dependency, not a provider.
        if line.starts_with('(') {
            continue;
        }
        let Some((attr, output)) = line.rsplit_once('.') else {
            continue;
        };
        if attr.is_empty() || attr.chars().any(|c| c.is_control() || c.is_whitespace()) {
            continue;
        }
        // Keep the actual matching output: secondary executables can live
        // in .bin rather than the package's primary output. Prefer .bin,
        // then .out, then anything else; otherwise keep the first seen.
        let rank = |o: &str| match o {
            "bin" => 0,
            "out" => 1,
            _ => 2,
        };
        match found.get(attr) {
            None => {
                found.insert(attr.to_owned(), output.to_owned());
            }
            Some(existing) if rank(output) < rank(existing) => {
                found.insert(attr.to_owned(), output.to_owned());
            }
            _ => {}
        }
    }
    found
}

fn candidates(text: &str, recent: &[String]) -> Vec<String> {
    let mut packages: Vec<_> = providers(text).into_keys().collect();
    packages.sort_by_key(|p| recent.iter().position(|r| r == p).unwrap_or(usize::MAX));
    packages
}

fn nix_string(s: &str) -> String {
    serde_json::to_string(s).unwrap().replace("${", "\\${")
}

fn attribute_parts(attr: &str) -> io::Result<Vec<String>> {
    let mut parts = Vec::new();
    let (mut start, mut quoted, mut escaped) = (0, false, false);
    for (i, c) in attr.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '.' if !quoted => {
                parts.push(&attr[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if quoted {
        return Err(io::Error::other("invalid quoted nix-index attribute"));
    }
    parts.push(&attr[start..]);
    parts
        .into_iter()
        .map(|p| {
            if p.starts_with('"') {
                serde_json::from_str(&p.replace("\\${", "${")).map_err(io::Error::other)
            } else if p.is_empty() {
                Err(io::Error::other("empty nix-index attribute component"))
            } else {
                Ok(p.to_owned())
            }
        })
        .collect()
}

fn run_expression(package: &str, output: &str, command: &str) -> io::Result<String> {
    let path = attribute_parts(package)?
        .iter()
        .map(|p| nix_string(p))
        .collect::<Vec<_>>()
        .join(" ");
    Ok(format!(
        r#"{{ selected = let
      pkgs = (builtins.getFlake "nixpkgs").legacyPackages.${{builtins.currentSystem}};
      package = builtins.foldl' (p: n: builtins.getAttr n p) pkgs [ {path} ];
      output = builtins.getAttr {} package;
    in output // {{ meta = (package.meta or {{}}) // {{ mainProgram = {}; }}; }}; }}"#,
        nix_string(output),
        nix_string(command)
    ))
}

fn clipped(s: &str, width: usize) -> String {
    let mut used = 0;
    s.chars()
        .filter(|c| !c.is_control())
        .take_while(|c| {
            used += c.width().unwrap_or(0);
            used <= width
        })
        .collect()
}

// MS-DOS Editor's menu: black on light gray, the highlighted item white
// on black, a dark shadow beside and under the box.
const MENU_FG: Color = Color::Rgb { r: 0, g: 0, b: 0 };
const MENU_BG: Color = Color::Rgb { r: 170, g: 170, b: 170 };
const BAR_FG: Color = Color::Rgb { r: 255, g: 255, b: 255 };
const BAR_BG: Color = Color::Rgb { r: 0, g: 0, b: 0 };
const SHADOW: Color = Color::Rgb { r: 40, g: 40, b: 40 };

struct Dropdown {
    tty: File,
    rows: u16,
    /// Absolute terminal row of the title line, for mouse clicks.
    /// None when the cursor could not be queried (e.g. no reply):
    /// clicks are then ignored, scrolling and keyboard still work.
    title_row: Option<u16>,
}
impl Drop for Dropdown {
    fn drop(&mut self) {
        let _ = execute!(
            self.tty,
            DisableMouseCapture,
            ResetColor,
            MoveToColumn(0),
            Clear(ClearType::FromCursorDown),
            Show
        );
        let _ = terminal::disable_raw_mode();
    }
}

/// The cursor's row (for mouse clicks), asked through crossterm: keys typed
/// meanwhile stay queued in its reader and reach the filter as typed. (A
/// hand-decoded read of the tty turned kitty-protocol keys and focus reports
/// into junk.) Typing already waiting: not asked, so it isn't held up.
fn query_row(_tty: &mut File) -> Option<u16> {
    if event::poll(std::time::Duration::from_millis(0)).unwrap_or(false) {
        return None;
    }
    crossterm::cursor::position().ok().map(|(_, r)| r)
}

fn select(
    packages: &[String],
    command: &str,
    recent: &[String],
) -> io::Result<Option<(String, bool)>> {
    let mut packages = packages.to_vec();
    let mut recent = recent.to_vec();
    let tty = OpenOptions::new().read(true).write(true).open("/dev/tty")?;
    // Never stop a background process group trying to read the terminal.
    if unsafe { libc::tcgetpgrp(tty.as_raw_fd()) != libc::getpgrp() } {
        return Err(io::Error::other("selection requires a foreground terminal"));
    }
    let (width0, height) = terminal::size()?;
    if height < 7 {
        return Err(io::Error::other("terminal is too short for selection"));
    }
    terminal::enable_raw_mode()?;
    // The most room the menu may take; it is drawn only as tall as its
    // items (as MS-DOS Editor's menus are).
    let mut max_rows = height.min(13) - 1;
    let mut ui = Dropdown {
        tty,
        rows: max_rows,
        title_row: None,
    };
    execute!(ui.tty, Hide, EnableMouseCapture)?;
    // Cursor row for click mapping (before reserving space, so early
    // typing is preserved as initial filter text).
    let base = query_row(&mut ui.tty);
    // Reserve space below the prompt, then return to its first row.
    for _ in 0..max_rows {
        write!(ui.tty, "\r\n")?;
    }
    execute!(ui.tty, MoveUp(max_rows))?;
    // Title ends up here (scrolling when near the bottom pushes it up).
    ui.title_row = base.map(|b| {
        let max_title = height.saturating_sub(max_rows).saturating_sub(1);
        b.min(max_title)
    });
    // Keep the terminal size current across resizes.
    let mut term_width = width0;
    let mut query = String::new();
    let mut selected = 0usize;
    loop {
        let matches: Vec<_> = packages
            .iter()
            .filter(|p| p.to_lowercase().contains(&query.to_lowercase()))
            .collect();
        selected = selected.min(matches.len().saturating_sub(1));
        // As tall as the items, in a box (top and bottom borders, one row
        // for "no matches"), a shadow row under it; as wide as it needs.
        let rows = ((matches.len() as u16).saturating_add(2)).clamp(3, max_rows.saturating_sub(1).max(3));
        let visible = (rows - 2) as usize;
        let start = selected.saturating_sub(visible.saturating_sub(1));
        let default = recent.first().cloned();
        let up = if start > 0 { "▲" } else { "" };
        let down = if start + visible < matches.len() { "▼" } else { "" };
        // MS-DOS Editor's menu: the title in the top border, items below,
        // the keys in the bottom border.
        let title = if query.is_empty() { format!(" {command}: which package? ") } else { format!(" {command}: {query} ") };
        let hint = " Enter run · Esc cancel ";
        let longest = matches.iter().map(|p| text_width(p)).max().unwrap_or(0).max(text_width("No matching packages"));
        let want = (longest + 7).max(text_width(&title) + 4).max(text_width(hint) + 4).max(30);
        let width = want.min(term_width.saturating_sub(3) as usize).max(12);
        let inner = width - 2;
        let top = spread(&format!("┌─{title}"), &format!("{up}┐"), width, '─');
        let bottom = spread(&format!("└─{hint}"), &format!("{down}┘"), width, '─');
        // (Each line cleared in the terminal's own colors first, then the
        // box drawn on it; a 2-cell shadow right of every row but the first.)
        let shadow = |tty: &mut File| -> io::Result<()> {
            queue!(tty, ResetColor, SetBackgroundColor(SHADOW))?;
            write!(tty, "  ")?;
            queue!(tty, ResetColor)
        };
        queue!(ui.tty, ResetColor, MoveToColumn(0), Clear(ClearType::CurrentLine))?;
        queue!(ui.tty, SetForegroundColor(MENU_FG), SetBackgroundColor(MENU_BG))?;
        write!(ui.tty, "{top}")?;
        queue!(ui.tty, ResetColor)?;
        for row in 0..visible {
            write!(ui.tty, "\r\n")?;
            queue!(ui.tty, ResetColor, MoveToColumn(0), Clear(ClearType::CurrentLine))?;
            let at = start + row;
            let mut content = String::new();
            if let Some(package) = matches.get(at) {
                let tag = if default.as_deref() == Some(package.as_str()) { "  ★ last" } else { "" };
                content = format!(" {package}{tag}");
            } else if matches.is_empty() && row == 0 {
                content = " No matching packages".into();
            }
            queue!(ui.tty, SetForegroundColor(MENU_FG), SetBackgroundColor(MENU_BG))?;
            write!(ui.tty, "│")?;
            if at == selected && at < matches.len() {
                queue!(ui.tty, SetForegroundColor(BAR_FG), SetBackgroundColor(BAR_BG))?;
            }
            write!(ui.tty, "{}", pad(&content, inner))?;
            queue!(ui.tty, SetForegroundColor(MENU_FG), SetBackgroundColor(MENU_BG))?;
            write!(ui.tty, "│")?;
            shadow(&mut ui.tty)?;
        }
        write!(ui.tty, "\r\n")?;
        queue!(ui.tty, ResetColor, MoveToColumn(0), Clear(ClearType::CurrentLine))?;
        queue!(ui.tty, SetForegroundColor(MENU_FG), SetBackgroundColor(MENU_BG))?;
        write!(ui.tty, "{bottom}")?;
        shadow(&mut ui.tty)?;
        write!(ui.tty, "\r\n")?;
        queue!(ui.tty, ResetColor, MoveToColumn(0), Clear(ClearType::CurrentLine), MoveToColumn(2), SetBackgroundColor(SHADOW))?;
        write!(ui.tty, "{}", " ".repeat(width))?;
        queue!(ui.tty, ResetColor)?;
        // (The box grew or shrank: nothing below it but reserved blank rows.)
        // (The reserved rows below the prompt leave room for one more.)
        write!(ui.tty, "\r\n")?;
        queue!(ui.tty, MoveToColumn(0), Clear(ClearType::FromCursorDown), MoveUp(rows + 1), MoveToColumn(0))?;
        ui.tty.flush()?;
        match event::read()? {
            Event::Key(key) => {
                if key.kind == KeyEventKind::Release {
                    continue;
                }
                match (key.code, key.modifiers) {
                    (KeyCode::Esc, _) | (KeyCode::Char('c' | 'd' | 'g'), KeyModifiers::CONTROL) => {
                        return Ok(None)
                    }
                    (KeyCode::Char('s'), KeyModifiers::CONTROL) => {
                        // (Always this one for this command: no picker next time.)
                        return Ok(matches.get(selected).map(|p| ((*p).clone(), true)));
                    }
                    (KeyCode::Char('r'), KeyModifiers::CONTROL) => {
                        change_history(|h| {
                            h.picks.remove(command);
                            h.auto.remove(command);
                        })?;
                        packages.sort();
                        recent.clear();
                        selected = 0;
                        query.clear();
                    }
                    (KeyCode::Enter, _) => {
                        return Ok(matches.get(selected).map(|p| ((*p).clone(), true)))
                    }
                    (KeyCode::Down | KeyCode::Tab, _)
                    | (KeyCode::Char('n'), KeyModifiers::CONTROL)
                        if !matches.is_empty() =>
                    {
                        selected = (selected + 1) % matches.len()
                    }
                    (KeyCode::Up | KeyCode::BackTab, _)
                    | (KeyCode::Char('p'), KeyModifiers::CONTROL)
                        if !matches.is_empty() =>
                    {
                        selected = (selected + matches.len() - 1) % matches.len()
                    }
                    (KeyCode::PageDown, _) if !matches.is_empty() => {
                        selected = (selected + visible).min(matches.len() - 1)
                    }
                    (KeyCode::PageUp, _) if !matches.is_empty() => {
                        selected = selected.saturating_sub(visible)
                    }
                    (KeyCode::Home, _) if !matches.is_empty() => selected = 0,
                    (KeyCode::End, _) if !matches.is_empty() => selected = matches.len() - 1,
                    (KeyCode::Backspace, _) => {
                        query.pop();
                        selected = 0;
                    }
                    (KeyCode::Delete, _) => {
                        query.clear();
                        selected = 0;
                    }
                    (KeyCode::Char('u'), KeyModifiers::CONTROL) => {
                        query.clear();
                        selected = 0;
                    }
                    (KeyCode::Char('w'), KeyModifiers::CONTROL) => {
                        while query.pop().is_some_and(|c| c == ' ') {}
                        while query.pop().is_some_and(|c| c != ' ') {}
                        selected = 0;
                    }
                    (KeyCode::Char(c), m)
                        if !m.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        query.push(c);
                        selected = 0;
                    }
                    _ => {}
                }
            }
            Event::Mouse(me) => match me.kind {
                MouseEventKind::ScrollUp if !matches.is_empty() => {
                    selected = (selected + matches.len() - 1) % matches.len()
                }
                MouseEventKind::ScrollDown if !matches.is_empty() => {
                    selected = (selected + 1) % matches.len()
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    if let Some(title) = ui.title_row {
                        // (The box's top border, then the items.)
                        let r = me.row as usize;
                        let first = title as usize + 1;
                        let last = first + visible;
                        if r >= first && r < last {
                            let idx = start + (r - first);
                            if let Some(&pkg) = matches.get(idx) {
                                if selected == idx {
                                    return Ok(Some((pkg.clone(), true)));
                                }
                                selected = idx;
                            }
                        }
                    }
                }
                _ => {}
            },
            Event::Resize(w, h) => {
                term_width = w;
                if h < 7 {
                    return Err(io::Error::other("terminal is too short for selection"));
                }
                max_rows = h.min(13) - 1;
                ui.rows = max_rows;
                ui.title_row = ui
                    .title_row
                    .map(|t| t.min(h.saturating_sub(max_rows).saturating_sub(1)));
            }
            _ => {}
        }
    }
}

/// A string's width on screen (wide characters count two).
fn text_width(s: &str) -> usize {
    s.chars().map(|c| c.width().unwrap_or(0)).sum()
}

/// `s` cut to `width` columns, then spaces out to it.
fn pad(s: &str, width: usize) -> String {
    let cut = clipped(s, width);
    let used = text_width(&cut);
    format!("{cut}{}", " ".repeat(width.saturating_sub(used)))
}

/// `left` then `fill` out to just before `right`, the two ending exactly
/// `width` columns wide (a box's border).
fn spread(left: &str, right: &str, width: usize, fill: char) -> String {
    let l = clipped(left, width);
    let lw = text_width(&l);
    let r = clipped(right, width.saturating_sub(lw));
    let rw = text_width(&r);
    let f = width.saturating_sub(lw + rw);
    format!("{l}{}{r}", fill.to_string().repeat(f))
}

/// The nix run argv for `command` from `package`'s `output`.
pub fn run_argv(
    package: &str,
    output: &str,
    command: &str,
    args: &[OsString],
) -> io::Result<Vec<OsString>> {
    let expression = run_expression(package, output, command)?;
    let mut argv: Vec<OsString> = [
        "nix".to_string(),
        "run".to_string(),
        "--impure".to_string(),
        "--expr".to_string(),
        expression,
        "selected".to_string(),
        "--".to_string(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    argv.extend(args.iter().cloned());
    Ok(argv)
}

/// Look up a missing `command` and let the user pick a provider.
///
/// The dropdown draws on the controlling terminal, so it works with the
/// command's own stdin/stdout redirected. Returns the argv to run instead,
/// or why there is none. An error means the index/history couldn't be
/// used (the caller then reports the command as not found, as usual).
pub fn resolve(command: &str, args: &[OsString]) -> io::Result<Outcome> {
    resolve_with(command, args, false)
}

/// `nixpick COMMAND [ARG …]` (tessh's builtin, bash's and zsh's function in
/// Tessera): the menu again for COMMAND, the new pick remembered and run;
/// `nixpick --forget COMMAND` forgets its pick. The exit status.
pub fn nixpick(words: &[String]) -> i32 {
    match words.first().map(String::as_str) {
        None | Some("-h" | "--help") => {
            println!("{NIXPICK_HELP}");
            if words.is_empty() { 2 } else { 0 }
        }
        Some("--forget") => match words.get(1) {
            None => {
                println!("{NIXPICK_HELP}");
                2
            }
            Some(c) => match reset(Some(c)) {
                Ok(()) => {
                    note(&format!("{c}: pick forgotten; the menu shows next time"));
                    0
                }
                Err(e) => {
                    eprintln!("nixpick: {e}");
                    1
                }
            },
        },
        Some(c) => {
            let args: Vec<OsString> = words[1..].iter().map(OsString::from).collect();
            match resolve_with(c, &args, true) {
                Ok(Outcome::Run(argv)) => match Command::new(&argv[0]).args(&argv[1..]).status() {
                    Ok(st) => st.code().unwrap_or(1),
                    Err(e) => {
                        eprintln!("nixpick: {e}");
                        127
                    }
                },
                Ok(Outcome::NotFound) => {
                    eprintln!("nixpick: no package in nix-index has {c}");
                    127
                }
                Ok(Outcome::Cancelled) => 130,
                Err(e) => {
                    eprintln!("nixpick: {e}");
                    127
                }
            }
        }
    }
}

pub const NIXPICK_HELP: &str = "nixpick COMMAND [ARG …]\nnixpick --forget COMMAND\n\nA command that isn't installed runs from the package you picked for it, without asking. nixpick opens the package menu for it again (the new pick is remembered and runs); --forget forgets the pick, so the menu shows the next time.";

fn resolve_with(command: &str, args: &[OsString], menu: bool) -> io::Result<Outcome> {
    let Some(name) = Some(command)
        .filter(|s| !s.is_empty() && !s.contains('/') && !s.chars().any(char::is_control))
    else {
        return Ok(Outcome::NotFound);
    };
    let output = Command::new("nix-locate")
        .args([
            "--minimal",
            "--no-group",
            "--type",
            "x",
            "--type",
            "s",
            "--whole-name",
            "--at-root",
            "--color",
            "never",
            "--",
            &format!("/bin/{name}"),
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| io::Error::other(format!("nix-locate: {e}")))?;
    if !output.status.success() {
        io::stderr().write_all(&output.stderr)?;
        return Err(io::Error::other(
            "nix-locate failed; install nix-index and populate its database",
        ));
    }
    let history = read_history().unwrap_or_else(|e| {
        eprintln!("nix-command-not-found: history: {e}");
        History::default()
    });
    let recent = history.recent(name);
    let found = providers(&String::from_utf8_lossy(&output.stdout));
    let packages = candidates(&String::from_utf8_lossy(&output.stdout), &recent);
    if packages.is_empty() {
        return Ok(Outcome::NotFound);
    }
    // (Picked before: run it without asking, while it's still a provider in
    // the index; a line says which, and how to choose another.
    // NIX_CNF_PICK=1 shows the menu instead.)
    let pick_again = menu || env::var_os("NIX_CNF_PICK").is_some_and(|v| !v.is_empty() && v != "0");
    if let Some(package) = history.automatic(name).filter(|_| !pick_again) {
        if found.contains_key(&package) {
            note(&format!("{name} \u{2190} nixpkgs#{package}  (remembered; nixpick {name} to choose another, nixpick --forget {name} to forget)"));
            let output_name = found.get(&package).cloned().unwrap_or_else(|| "out".into());
            return Ok(Outcome::Run(run_argv(&package, &output_name, name, args)?));
        }
    }
    // (Asking needs a controlling terminal; with nothing set to always,
    // without one there's nothing to show.)
    let Ok(tty) = OpenOptions::new().read(true).write(true).open("/dev/tty") else {
        return Ok(Outcome::NotFound);
    };
    if unsafe { libc::tcgetpgrp(tty.as_raw_fd()) != libc::getpgrp() } {
        return Ok(Outcome::NotFound);
    }
    drop(tty);
    let Some((package, always)) = select(&packages, name, &recent)? else {
        return Ok(Outcome::Cancelled);
    };
    if let Err(e) = change_history(|h| {
        let used = h.picks.entry(name.to_owned()).or_default();
        used.retain(|p| p != &package);
        used.insert(0, package.clone());
        used.truncate(100);
        if always {
            h.auto.insert(name.to_owned(), package.clone());
        }
    }) {
        eprintln!("nix-command-not-found: cannot save selection: {e}");
    }
    let output_name = found.get(&package).cloned().unwrap_or_else(|| "out".into());
    Ok(Outcome::Run(run_argv(&package, &output_name, name, args)?))
}

/// A dim line on the terminal (stderr when it is one; else nothing).
fn note(text: &str) {
    if unsafe { libc::isatty(2) == 1 } {
        eprintln!("\x1b[2m{text}\x1b[22m");
    }
}

/// Forget one command's picks, or all of them.
pub fn reset(command: Option<&str>) -> io::Result<()> {
    change_history(|h| match command {
        Some(c) => {
            h.picks.remove(c);
            h.auto.remove(c);
        }
        None => {
            h.picks.clear();
            h.auto.clear();
        }
    })
}

/// Use `command`'s remembered default every time (no picker).
pub fn always(command: &str) -> io::Result<Option<String>> {
    let h = read_history()?;
    let Some(package) = h.recent(command).first().cloned() else {
        return Ok(None);
    };
    change_history(|h| {
        h.auto.insert(command.to_owned(), package.clone());
    })?;
    Ok(Some(package))
}

/// Ask again for `command`: its remembered default stays, the picker returns.
pub fn ask(command: &str) -> io::Result<()> {
    change_history(|h| {
        h.auto.remove(command);
    })
}

pub const HELP: &str = "nix-command-not-found -- COMMAND [ARG ...]\nnix-command-not-found --list [COMMAND]\nnix-command-not-found --pick COMMAND [ARG ...]\nnix-command-not-found --forget COMMAND\nnix-command-not-found --always COMMAND\nnix-command-not-found --ask COMMAND\nnix-command-not-found --reset [COMMAND]\n\nSearch nix-index, select a package, then use nix run to execute its exact COMMAND.\nThe choice is remembered per command: next time it runs without the menu, and a line says\nwhich package (--pick COMMAND [ARG ...] shows the menu again and runs the new pick; --forget COMMAND forgets it).\nMouse: click a row to highlight, click again to run; scroll moves. Keyboard: type to filter, Up/Down Tab PgUp/PgDn Home/End, Enter runs, Esc cancels, Ctrl-R resets, Ctrl-U/W clears the filter.\nIn Tessera: built in, for its shells (Ctrl+Alt+P is the notebook's kernel picker).\nElsewhere: source shell/bash.sh or shell/zsh.zsh in your interactive shell config, or put this program on PATH (tessh's is built in).";

/// The command line shared by the standalone binary and
/// `tessera command-not-found`: (exit status).
pub fn cli(mut args: impl Iterator<Item = OsString>) -> i32 {
    let Some(first) = args.next() else {
        println!("{HELP}");
        return 2;
    };
    if first == "--help" || first == "-h" {
        println!("{HELP}");
        return 0;
    }
    if first == "--pick" || first == "--forget" {
        let mut w = vec![];
        if first == "--forget" {
            w.push("--forget".to_string());
        }
        w.extend(args.map(|a| a.to_string_lossy().into_owned()));
        return nixpick(&w);
    }
    if first == "--reset" {
        let command = args.next();
        if args.next().is_some() {
            println!("{HELP}");
            return 2;
        }
        return match reset(command.as_ref().and_then(|c| c.to_str())) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("nix-command-not-found: {e}");
                1
            }
        };
    }
    if first == "--always" || first == "--ask" {
        let Some(command) = args.next().map(|c| c.to_string_lossy().into_owned()) else {
            println!("{HELP}");
            return 2;
        };
        if args.next().is_some() {
            println!("{HELP}");
            return 2;
        }
        let r = if first == "--always" {
            match always(&command) {
                Ok(Some(_)) => Ok(()),
                Ok(None) => {
                    eprintln!("nix-command-not-found: no remembered pick for {command}; run it once and choose one first");
                    return 1;
                }
                Err(e) => Err(e),
            }
        } else {
            ask(&command)
        };
        return match r {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("nix-command-not-found: {e}");
                1
            }
        };
    }
    if first == "--list" {
        let command = args.next().map(|c| c.to_string_lossy().into_owned());
        if args.next().is_some() {
            println!("{HELP}");
            return 2;
        }
        return match read_history() {
            Ok(h) => {
                let mut any = false;
                for (cmd, picks) in h.picks.iter() {
                    if command.as_ref().is_some_and(|c| c != cmd) {
                        continue;
                    }
                    let auto = h
                        .auto
                        .get(cmd)
                        .map(|p| format!(" (always {p})"))
                        .unwrap_or_default();
                    if command.is_some() {
                        for p in picks {
                            println!("{cmd}\t{p}");
                            any = true;
                        }
                    } else if let Some(p) = picks.first() {
                        println!("{cmd}\t{p}{auto}");
                        any = true;
                    }
                }
                if any {
                    0
                } else {
                    1
                }
            }
            Err(e) => {
                eprintln!("nix-command-not-found: {e}");
                1
            }
        };
    }
    let command = if first == "--" {
        args.next()
    } else {
        Some(first)
    };
    let Some(command) = command else {
        println!("{HELP}");
        return 2;
    };
    let rest: Vec<OsString> = args.collect();
    match resolve(&command.to_string_lossy(), &rest) {
        Ok(Outcome::Run(argv)) => {
            use std::os::unix::process::CommandExt;
            let err = Command::new(&argv[0]).args(&argv[1..]).exec();
            eprintln!("nix-command-not-found: {err}");
            127
        }
        Ok(Outcome::NotFound) => {
            eprintln!(
                "{}: command not found in nix-index",
                command.to_string_lossy()
            );
            127
        }
        Ok(Outcome::Cancelled) => 130,
        Err(e) => {
            eprintln!("nix-command-not-found: {e}");
            127
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn providers_are_deduplicated_and_sorted_by_recency() {
        let text = "zlib.out\nhello.out\nhello.bin\n(foo.out)\nnested.foo.out\nbad\n";
        assert_eq!(
            candidates(text, &["nested.foo".into(), "zlib".into()]),
            ["nested.foo", "zlib", "hello"]
        );
        assert_eq!(candidates(text, &[]), ["hello", "nested.foo", "zlib"]);
        // Secondary executables live in .bin: prefer it over .out.
        assert_eq!(
            providers(text).get("hello").map(String::as_str),
            Some("bin")
        );
        assert_eq!(
            providers("a.out\na.bin\n").get("a").map(String::as_str),
            Some("bin")
        );
        assert_eq!(
            providers("a.bin\na.out\n").get("a").map(String::as_str),
            Some("bin")
        );
        assert_eq!(
            providers("a.out\n").get("a").map(String::as_str),
            Some("out")
        );
    }
    #[test]
    fn attribute_paths_split_on_unquoted_dots() {
        assert_eq!(
            attribute_parts("haskellPackages.hello").unwrap(),
            ["haskellPackages", "hello"]
        );
        assert_eq!(
            attribute_parts("\"foo.bar\".baz").unwrap(),
            ["foo.bar", "baz"]
        );
        assert!(attribute_parts("\"unterminated.bar").is_err());
    }
    #[test]
    fn run_expression_selects_output_and_overrides_main_program() {
        let expr = run_expression("xz", "bin", "xzcat").unwrap();
        assert!(expr.contains(r#""xz""#), "{expr}");
        assert!(expr.contains(r#""bin""#), "{expr}");
        assert!(expr.contains(r#""xzcat""#), "{expr}");
        assert!(expr.contains("mainProgram"), "{expr}");
        assert!(expr.contains("foldl'"), "{expr}");
        let expr = run_expression("haskellPackages.hello", "out", "hello").unwrap();
        assert!(expr.contains(r#""haskellPackages" "hello""#), "{expr}");
    }
    #[test]
    fn terminal_text_never_contains_escapes_or_wraps_wide_characters() {
        assert_eq!(clipped("a\x1b\n界b", 3), "a界");
    }
    #[test]
    fn run_argv_keeps_arguments_exactly() {
        let args = vec![OsString::from("two words"), OsString::from("")];
        let argv = run_argv("xz", "bin", "xzcat", &args).unwrap();
        assert_eq!(argv[0], "nix");
        assert_eq!(
            argv[argv.len() - 3..],
            [OsString::from("--"), "two words".into(), "".into()]
        );
    }
}
