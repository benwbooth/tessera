//! The REPL on tessh's own editor (crate::editor): what the editor asks of
//! tessh (highlighting, completion, the check, help, macros), its settings
//! (Tessera's, so it matches the user's Tessera, with tessh's own choices
//! over them), the history file, and the loop: read, run, again. A child of
//! repl (its helpers: doc_for, complete_items, the shell integration).

use super::*;
use crate::editor::core::{Hooks, Item as EdItem, Keys, MenuItem, MenuKind, Outcome};
use crate::editor::run::{BarFn, Editor};
use crate::editor::text::{Indent, IndentMode};
use crate::editor::{Line, Span, Sty};

struct TesshHooks {
    ns: Py<PyDict>,
    checked: (String, Vec<(usize, usize, String)>),
    /// Type checking as you type (the tessh_type_check setting): checks in
    /// a thread when typing pauses, their answers kept for their text.
    types: Option<std::sync::Arc<std::sync::Mutex<TypeState>>>,
}

#[derive(Default)]
struct TypeState {
    want: Option<(String, std::time::Instant)>,
    running: bool,
    done: Option<(String, Vec<(usize, usize, String)>)>,
    fresh: bool,
}

/// A (line, column in characters) → byte offset.
fn offset(text: &str, line: u32, col: u32) -> usize {
    let mut a = 0;
    for (i, l) in text.split('\n').enumerate() {
        if i + 1 == line as usize {
            return a + l.char_indices().nth(col as usize).map(|(b, _)| b).unwrap_or(l.len());
        }
        a += l.len() + 1;
    }
    text.len()
}

impl Hooks for TesshHooks {
    fn highlight(&mut self, text: &str) -> Vec<(usize, usize, &'static str)> {
        tree_sitter_tessh::highlight::spans(text)
    }
    fn complete(&mut self, text: &str, pos: usize) -> (usize, usize, Vec<EdItem>) {
        let (s, e, items) = Python::attach(|py| complete_items(py, self.ns.bind(py), text, pos));
        (s, e, items.into_iter().map(|i| EdItem { label: i.label, insert: i.insert, kind: i.kind.to_string(), detail: i.detail, doc: i.doc }).collect())
    }
    fn check(&mut self, text: &str) -> Vec<(usize, usize, String)> {
        if self.checked.0 == text {
            return self.checked.1.clone();
        }
        let out = if incomplete(text) {
            vec![]
        } else {
            Python::attach(|py| runner::check(py, text, "<input>"))
                .into_iter()
                .map(|(l, c, e, m)| {
                    let a = offset(text, l, c);
                    let b = offset(text, l, e.max(c + 1));
                    (a, b.saturating_sub(a).max(1), if text.contains('\n') { format!("line {l}: {m}") } else { m })
                })
                .collect()
        };
        self.checked = (text.to_string(), out.clone());
        // (No syntax problems: the type check's for this text, once it's
        // come; else one asked for.)
        if let (true, Some(t)) = (out.is_empty() && !incomplete(text), &self.types) {
            let mut s = t.lock().unwrap_or_else(|e| e.into_inner());
            match &s.done {
                Some((d, errs)) if d == text => return errs.clone(),
                _ => {
                    if s.want.as_ref().is_none_or(|w| w.0 != text) {
                        s.want = Some((text.to_string(), std::time::Instant::now()));
                    }
                }
            }
        }
        out
    }
    fn tick(&mut self) -> bool {
        let Some(t) = &self.types else { return false };
        let mut s = t.lock().unwrap_or_else(|e| e.into_inner());
        if s.fresh {
            s.fresh = false;
            self.checked.0.clear();
            return true;
        }
        let due = s.want.as_ref().is_some_and(|w| w.1.elapsed() >= std::time::Duration::from_millis(700));
        if due && !s.running {
            let (text, _) = s.want.take().unwrap();
            s.running = true;
            let t = t.clone();
            std::thread::spawn(move || {
                let errs = match Python::attach(|py| crate::types::prepare(py, &text, "<input>", None, false)) {
                    Ok(Ok(p)) => p
                        .run()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|d| {
                            let a = offset(&text, d.line, d.col);
                            let b = offset(&text, d.line, d.end_col.max(d.col + 1));
                            (a, b.saturating_sub(a).max(1), if text.contains('\n') { format!("line {}: {}", d.line, d.message) } else { d.message })
                        })
                        .collect(),
                    _ => vec![],
                };
                let mut s = t.lock().unwrap_or_else(|e| e.into_inner());
                s.running = false;
                s.done = Some((text, errs));
                s.fresh = true;
            });
        }
        false
    }
    fn hover(&mut self, text: &str, pos: usize) -> String {
        let w = word_at(text, pos);
        if w.is_empty() {
            return String::new();
        }
        Python::attach(|py| {
            let v = self.ns.bind(py).get_item(w).ok().flatten().or_else(|| py.import("builtins").ok().and_then(|b| b.getattr(w).ok()));
            doc_for(py, w, v.as_ref())
        })
    }
    fn macros(&mut self) -> Vec<String> {
        Python::attach(|py| runner::macro_names(self.ns.bind(py)))
    }
}

// ---- settings ----------------------------------------------------------------------

fn config_dir() -> std::path::PathBuf {
    std::env::var("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"))
}
fn read_json(p: &std::path::Path) -> serde_json::Value {
    std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(serde_json::json!({}))
}
/// tessh's own choices (keys, indentation), kept apart from Tessera's file.
fn own_file() -> std::path::PathBuf {
    config_dir().join("tessh/editor.json")
}
fn save_own(key: &str, v: serde_json::Value) {
    let f = own_file();
    let mut j = read_json(&f);
    if v.is_null() {
        j.as_object_mut().map(|o| o.remove(key));
    } else {
        j[key] = v;
    }
    let _ = std::fs::create_dir_all(f.parent().unwrap());
    let _ = std::fs::write(&f, serde_json::to_string_pretty(&j).unwrap_or_default());
}

fn apply_settings(ed: &mut crate::editor::core::Ed) {
    let t = read_json(&config_dir().join("tessera/settings.json"));
    let own = read_json(&own_file());
    let get = |k: &str| own.get(k).filter(|v| !v.is_null()).or_else(|| t.get(k)).cloned();
    let keys = std::env::var("TESSH_KEYS").ok().or_else(|| get("editor_keys").and_then(|v| v.as_str().map(String::from))).unwrap_or_else(|| "emacs".into());
    ed.keys = Keys::parse(&keys);
    ed.line_numbers = get("editor_line_numbers").and_then(|v| v.as_bool()).unwrap_or(true);
    ed.indent_guides = get("editor_indent_guides").and_then(|v| v.as_bool()).unwrap_or(true);
    ed.detect = get("editor_detect_indent").and_then(|v| v.as_bool()).unwrap_or(true);
    let tw = get("editor_tab_width").and_then(|v| v.as_u64()).unwrap_or(4) as usize;
    crate::editor::text::TAB_WIDTH.store(tw.clamp(1, 16), std::sync::atomic::Ordering::Relaxed);
    let langs = get("editor_indent_langs").unwrap_or(serde_json::json!({}));
    let m = langs.get("tessh").cloned().unwrap_or(serde_json::json!({}));
    let mode = match m.get("mode").and_then(|v| v.as_str()) {
        Some("tabs") => IndentMode::Tabs,
        Some("mixed") => IndentMode::Mixed,
        _ => IndentMode::Spaces,
    };
    let size = m.get("size").and_then(|v| v.as_u64()).filter(|n| *n > 0).unwrap_or(2) as usize;
    ed.indent_pref = Indent { mode, size };
    ed.indent_default = Indent { mode: IndentMode::Spaces, size: 2 };
    ed.indent_own = m.get("mode").is_some() || m.get("size").is_some();
}

/// The indentation choice (the Spaces chip's menu): kept per language, as
/// Tessera keeps it.
fn set_indent_pref(key: &str, value: serde_json::Value) {
    let own = read_json(&own_file());
    let mut langs = own.get("editor_indent_langs").cloned().unwrap_or_else(|| read_json(&config_dir().join("tessera/settings.json")).get("editor_indent_langs").cloned().unwrap_or(serde_json::json!({})));
    let mut m = langs.get("tessh").cloned().unwrap_or(serde_json::json!({}));
    if value.is_null() {
        m.as_object_mut().map(|o| o.remove(key));
    } else {
        m[key] = value;
    }
    langs["tessh"] = m;
    save_own("editor_indent_langs", langs);
}

fn indent_menu(ed: &crate::editor::core::Ed) -> Vec<MenuItem> {
    let p = &ed.indent_pref;
    let it = |label: String, cmd: &str, checked: bool, enabled: bool| MenuItem { label, cmd: cmd.into(), section: false, checked, enabled, key: String::new() };
    let mut v = vec![
        it("Indent with spaces".into(), "mode=spaces", p.mode == IndentMode::Spaces, true),
        it("Indent with tabs".into(), "mode=tabs", p.mode == IndentMode::Tabs, true),
        it(format!("Mixed (a tab for every {} columns)", crate::editor::text::tab_width()), "mode=mixed", p.mode == IndentMode::Mixed, true),
        MenuItem { label: "Size of a level".into(), section: true, ..Default::default() },
    ];
    for n in [1, 2, 4, 8] {
        v.push(it(n.to_string(), &format!("size={n}"), p.size == n, true));
    }
    // (How wide a tab is drawn: every language.)
    v.push(MenuItem { label: "Tab width".into(), section: true, ..Default::default() });
    for n in [2, 4, 8] {
        v.push(it(format!("{n} columns"), &format!("tab={n}"), crate::editor::text::tab_width() == n, true));
    }
    v.push(it("Detect from the text".into(), "detect", ed.detect, true));
    v.push(it("Use tessh's default (spaces, 2)".into(), "default", false, ed.indent_own));
    v
}

// ---- history -----------------------------------------------------------------------

fn append_history(f: &std::path::Path, text: &str) {
    use std::io::Write;
    if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
        let _ = writeln!(o, "{}", text.replace('\n', "<\\n>"));
    }
}

// ---- the prompt bar ------------------------------------------------------------------

fn real_bar() -> BarFn {
    std::sync::Arc::new(|cwd: &str, status: i32, du: u64, w: u16, v: &[String], c: Option<((u8, u8, u8), (u8, u8, u8))>| {
        let b = crate::editor::promptbar::bar(&crate::editor::promptbar::BarCtx { cwd: cwd.into(), status, duration_ms: du, width: w, visited: v.to_vec(), colors: c });
        (b.left, b.right)
    })
}

fn bar_ctx(ed: &crate::editor::core::Ed) -> crate::editor::promptbar::BarCtx {
    crate::editor::promptbar::BarCtx { cwd: ed.cwd.clone(), status: ed.status, duration_ms: ed.duration_ms, width: 80, visited: ed.visited.clone(), colors: None }
}

fn menu_of(cs: Vec<crate::editor::promptbar::Choice>) -> Vec<MenuItem> {
    cs.into_iter().map(|c| MenuItem { enabled: !c.section, label: c.label, cmd: c.cmd, section: c.section, checked: c.current, key: String::new() }).collect()
}

// ---- ls: Tessera's folder view ---------------------------------------------------------

/// An ls the listing shows (editor/ls.rs): one run here, not a name the
/// session has given something else, naming what's there (else the real ls
/// says what's wrong).
fn ls_plan(py: Python<'_>, ns: &Bound<'_, PyDict>, text: &str, cwd: &str) -> Option<crate::editor::ls::Plan> {
    if std::env::var("TESSH_LS").is_ok_and(|v| v == "0") {
        return None;
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let plan = crate::editor::ls::command(text, cwd, &home)?;
    let first = crate::editor::ls::shell_words(text).first()?.text.clone();
    if ns.contains(first.as_str()).unwrap_or(false) {
        return None;
    }
    let _ = py;
    let p = std::path::Path::new;
    if !plan.single.is_empty() && !p(&plan.single).is_dir() {
        return None;
    }
    for g in &plan.groups {
        if g.names.iter().any(|n| std::fs::symlink_metadata(p(&g.dir).join(n)).is_err()) {
            return None;
        }
    }
    Some(plan)
}

/// A file as a card under the listing (View in a card): its lines numbered.
fn print_file_card(path: &str) {
    let name = path.rsplit('/').next().unwrap_or(path);
    let text = match std::fs::read(path) {
        Ok(b) => String::from_utf8_lossy(&b[..b.len().min(3_000_000)]).to_string(),
        Err(e) => {
            println!("tessh: {path}: {e}");
            return;
        }
    };
    let lines: Vec<&str> = text.lines().collect();
    let shown = lines.len().min(2000);
    let w = shown.to_string().len();
    println!("\x1b[1m{name}\x1b[0m \x1b[2m{} lines\x1b[0m", lines.len());
    for (i, l) in lines.iter().take(shown).enumerate() {
        println!("\x1b[2m{:>w$} │\x1b[0m {}", i + 1, l.replace('\t', "    "));
    }
    if lines.len() > shown {
        println!("\x1b[2m… {} more lines (the viewer has them all)\x1b[0m", lines.len() - shown);
    }
}

/// A file in tessh's full-screen viewer (media and office files: the
/// desktop's app for them, when there's a desktop).
fn view_file(path: &str) {
    crate::viewer::open_path(std::path::Path::new(path));
}

// ---- the loop ------------------------------------------------------------------------

fn run_line(py: Python<'_>, ns: &Bound<'_, PyDict>, text: &str) -> Option<i32> {
    runtime::begin_line();
    let r = runner::run_source(py, text, ns, "<stdin>", true);
    let flush = || {
        if let Ok(sys) = py.import("sys") {
            let _ = sys.getattr("stdout").and_then(|o| o.call_method0("flush"));
            let _ = sys.getattr("stderr").and_then(|o| o.call_method0("flush"));
        }
    };
    match r {
        Ok(()) => runtime::end_line(),
        Err(TesshError::Py(e)) if e.is_instance_of::<pyo3::exceptions::PySystemExit>(py) => {
            flush();
            let c = e.value(py).getattr("code").ok().map(|c| if c.is_none() { 0 } else { c.extract::<i32>().unwrap_or(1) }).unwrap_or(0);
            return Some(c);
        }
        Err(TesshError::Py(e)) if e.is_instance_of::<pyo3::exceptions::PyKeyboardInterrupt>(py) => {
            eprintln!("^C");
            runtime::STATUS.store(130, Ordering::SeqCst);
        }
        Err(e) => {
            runner::report(py, e, "<stdin>");
            runtime::STATUS.store(1, Ordering::SeqCst);
        }
    }
    flush();
    None
}

pub fn run_term(ns: Py<PyDict>, hist: std::path::PathBuf, bar: Option<BarFn>) -> i32 {
    let mut editor = Editor::new(bar.unwrap_or_else(real_bar));
    apply_settings(&mut editor.ed);
    editor.ed.history = crate::editor::promptbar::shared_history();
    {
        let ai = editor.ed.ai.clone();
        std::thread::spawn(move || {
            let inline = crate::ai::ready("inline");
            let command = crate::ai::ready("command");
            let mut a = ai.lock().unwrap();
            a.inline_ready = inline;
            a.command_ready = command;
        });
    }
    // (tessh_type_check: tessh's own editor.json, else Tessera's settings.)
    let types_on = {
        let own = read_json(&own_file());
        let t = read_json(&config_dir().join("tessera/settings.json"));
        own.get("tessh_type_check").or_else(|| t.get("tessh_type_check")).and_then(|v| v.as_bool()).unwrap_or(false)
    };
    let mut hooks = TesshHooks {
        ns: Python::attach(|py| ns.clone_ref(py)),
        checked: Default::default(),
        types: types_on.then(|| std::sync::Arc::new(std::sync::Mutex::new(TypeState::default()))),
    };
    let host = hostname();
    let mut code = 0;
    let mut last_cmd = String::new();
    let mut started = Instant::now();
    let mut fresh = true;
    loop {
        if fresh {
            Python::attach(|py| {
                apply_handover(py);
                // (prompt_hooks, direnv's among them: before the environment's written out.)
                runtime::run_prompt_hooks(py);
            });
            write_env();
            let cwd = std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            osc(&format!("7;file://{host}{cwd}"));
            osc("133;A;redraw=1");
            editor.ed.status = runtime::STATUS.load(Ordering::SeqCst);
            if editor.ed.visited.first() != Some(&cwd) {
                editor.ed.visited.retain(|p| *p != cwd);
                editor.ed.visited.insert(0, cwd.clone());
                editor.ed.visited.truncate(30);
            }
            editor.ed.cwd = cwd;
            fresh = false;
            // (Other windows' and sessions' commands since: read in the background.)
            let slot = editor.ed.history_in.clone();
            std::thread::spawn(move || {
                let h = crate::editor::promptbar::shared_history();
                *slot.lock().unwrap() = Some(h);
            });
        }
        let out = editor.read(&mut hooks);
        let mut run: Option<(String, bool, bool)> = None;
        match out {
            // (Ctrl+D with jobs left: a word first, as exit gives; again, it ends.)
            Outcome::Eof => {
                // ($IGNOREEOF, set -o ignoreeof: that many Ctrl+Ds first.)
                if Python::attach(|py| crate::shell::ignore_eof(py, ns.bind(py))) {
                    eprintln!("Use \"exit\" to leave the shell.");
                    fresh = true;
                    continue;
                }
                if Python::attach(|py| crate::jobs::exit_check(py).unwrap_or(true)) {
                    break;
                }
                fresh = true;
                continue;
            }
            Outcome::Interrupt => {
                fresh = true;
                continue;
            }
            Outcome::Submit { text, background } => {
                crate::shell::eof_reset();
                run = Some((text, background, true))
            }
            Outcome::Host(c) => {
                let (what, arg) = c.split_once(':').unwrap_or((c.as_str(), ""));
                match what {
                    "guide" => crate::editor::pager::show_guides(arg, 0),
                    "lsview" => view_file(arg),
                    "lscard" => {
                        editor.freeze_ls();
                        print_file_card(arg);
                    }
                    "help" => match crate::help::lookup(arg) {
                        Some(md) => print_md(&md),
                        None => println!("tessh: no help for {arg}"),
                    },
                    "jobs" => run = Some(("jobs".into(), false, false)),
                    "clear" => {
                        editor.ed.ls = None;
                        editor.ed.ls_focus = false;
                        print!("\x1b[H\x1b[2J");
                        let _ = std::io::stdout().flush();
                    }
                    "keys" => save_own("editor_keys", serde_json::json!(arg)),
                    "run" => run = Some((arg.to_string(), false, false)),
                    // (cd from the listing: the shell's folder changes, the
                    // listing stays as it is, live.)
                    "lscd" => {
                        let cmd = format!("cd {}", quote_path(arg));
                        Python::attach(|py| run_line(py, ns.bind(py), &cmd));
                        fresh = true;
                    }
                    "indent" => {
                        match arg.split_once('=') {
                            Some(("mode", m)) => set_indent_pref("mode", serde_json::json!(m)),
                            Some(("size", n)) => set_indent_pref("size", serde_json::json!(n.parse::<u64>().unwrap_or(2))),
                            _ if arg == "detect" => save_own("editor_detect_indent", serde_json::json!(!editor.ed.detect)),
                            Some(("tab", n)) => save_own("editor_tab_width", serde_json::json!(n.parse::<u64>().unwrap_or(4))),
                            _ if arg == "default" => {
                                set_indent_pref("mode", serde_json::Value::Null);
                                set_indent_pref("size", serde_json::Value::Null);
                            }
                            _ => {}
                        }
                        editor.ed.indent_picked = true;
                        apply_settings(&mut editor.ed);
                    }
                    "chip" => match arg {
                        "history" => editor.ed.open_history(),
                        "keys" => {
                            editor.ed.keys = editor.ed.keys.next();
                            save_own("editor_keys", serde_json::json!(editor.ed.keys.name()));
                        }
                        // (Picked in the options menu.)
                        k if k.starts_with("keys=") => {
                            editor.ed.keys = crate::editor::core::Keys::parse(&k[5..]);
                            save_own("editor_keys", serde_json::json!(editor.ed.keys.name()));
                        }
                        "indent" => {
                            let items = indent_menu(&editor.ed);
                            editor.ed.open_menu(MenuKind::Indent, items);
                        }
                        "guide" => {
                            let w = editor.ed.guide_word();
                            crate::editor::pager::show_guides(&w, 0);
                        }
                        "jobs" => run = Some(("jobs".into(), false, false)),
                        "fix" => {
                            let what = format!("{last_cmd} (exit status {})", editor.ed.status);
                            editor.ed.ask_command(what, "fix");
                        }
                        "folders" => {
                            let items = menu_of(crate::editor::promptbar::cd_history(&bar_ctx(&editor.ed)));
                            editor.ed.open_menu(MenuKind::Choices("dir".into()), items);
                        }
                        // (The + at the bar's right: Tessera's widgets, then Starship's modules.)
                        "addwidget" => {
                            let items = crate::editor::promptbar::add_choices()
                                .into_iter()
                                .map(|(n, l, d, on)| {
                                    if n.is_empty() {
                                        MenuItem { label: l, section: true, ..Default::default() }
                                    } else {
                                        let label = if d.is_empty() { l } else { format!("{l} — {d}") };
                                        MenuItem { label, cmd: n, checked: on, enabled: !on, ..Default::default() }
                                    }
                                })
                                .collect();
                            editor.ed.menu_x = Some(usize::MAX / 2);
                            editor.ed.open_menu(MenuKind::AddWidget, items);
                        }
                        _ => {}
                    },
                    "addwidget" => {
                        if let Err(e) = crate::editor::promptbar::add_widget(arg) {
                            eprintln!("tessh: couldn't add {arg} to the prompt: {e}");
                        }
                    }
                    "widgets" => {
                        // (The prompt bar's widgets that offer choices: Ctrl+Alt+P.)
                        let set = crate::editor::promptbar::settings();
                        let mut names: Vec<String> = crate::editor::promptbar::layout(&set).into_iter().filter(|n| n != "|" && !n.starts_with("starship")).collect();
                        if crate::editor::promptbar::layout(&set).iter().any(|n| n.starts_with("starship")) {
                            for n in ["dir", "git", "kube", "aws", "gcloud", "venv", "nix"] {
                                if !names.iter().any(|x| x == n) {
                                    names.push(n.into());
                                }
                            }
                        }
                        let ctx = bar_ctx(&editor.ed);
                        let mut items = vec![];
                        if editor.ed.status != 0 {
                            items.push(MenuItem { label: "Exit status: ask the AI to fix the command".into(), cmd: "status".into(), enabled: true, ..Default::default() });
                        }
                        for n in names {
                            if n != "status" && !crate::editor::promptbar::choices(&n, &ctx).is_empty() {
                                items.push(MenuItem { label: crate::editor::promptbar::widget_name(&n), cmd: n, enabled: true, ..Default::default() });
                            }
                        }
                        if !items.is_empty() {
                            editor.ed.open_menu(MenuKind::Widgets, items);
                        }
                    }
                    "widget" if arg == "status" => {
                        let what = format!("{last_cmd} (exit status {})", editor.ed.status);
                        editor.ed.ask_command(what, "fix");
                    }
                    "widget" => {
                        let items = menu_of(crate::editor::promptbar::choices(arg, &bar_ctx(&editor.ed)));
                        if !items.is_empty() {
                            editor.ed.open_menu(MenuKind::Choices(arg.to_string()), items);
                        }
                    }
                    _ => {}
                }
            }
        }
        let Some((text, background, from_editor)) = run else { continue };
        // (Something's printed from here: the listing goes to the scrollback first.)
        editor.freeze_ls();
        let text = if background && !text.trim_end().ends_with('&') { format!("{} &", text.trim_end()) } else { text.trim_end().to_string() };
        if text.trim().is_empty() {
            fresh = true;
            continue;
        }
        // (!!, !$, !n, !prefix: bash's history expansion, said as it runs.)
        let text = if from_editor && (text.contains('!') || (text.starts_with('^') && text[1..].contains('^'))) {
            match crate::shell::expand_history(&text, &hist) {
                // (:p: shown, and kept in history, not run.)
                Ok(Some((t, true))) => {
                    println!("{t}");
                    if from_editor {
                        editor.ed.t.reset();
                        editor.ed.hist_index = None;
                        editor.ed.history.retain(|h| *h != t);
                        editor.ed.history.push(t.clone());
                        append_history(&hist, &t);
                    }
                    fresh = true;
                    continue;
                }
                Ok(Some((t, false))) => {
                    println!("{t}");
                    t
                }
                Ok(None) => text,
                Err(e) => {
                    // (The line goes, as bash drops it: the next starts empty.)
                    eprintln!("tessh: {e}");
                    if from_editor {
                        editor.ed.t.reset();
                        editor.ed.hist_index = None;
                    }
                    fresh = true;
                    continue;
                }
            }
        } else {
            text
        };
        if from_editor {
            editor.ed.t.reset();
            editor.ed.hist_index = None;
            // ($HISTCONTROL, $HISTIGNORE, $HISTSIZE, $HISTFILESIZE, as bash's.)
            let policy = Python::attach(|py| crate::shell::history_policy(py, ns.bind(py), &text, &hist));
            if policy.keep {
                editor.ed.history.retain(|h| *h != text);
                editor.ed.history.push(text.clone());
                append_history(&hist, &text);
                crate::shell::history_trim(&hist, &policy);
                crate::editor::promptbar::record_history(&text, &std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default());
            }
            if let Some(n) = policy.size {
                let len = editor.ed.history.len();
                if len > n {
                    editor.ed.history.drain(..len - n);
                }
            }
            last_cmd = text.clone();
        }
        use base64::Engine;
        let b64 = base64::engine::general_purpose::STANDARD;
        let exec = format!("{}\0{}\0{}", crate::runtime::user_name(), text, crate::runtime::env_list().join("\0"));
        osc(&format!("1337;TesseraExec={}", b64.encode(&exec)));
        osc(&format!("1337;TesseraCommand={}", b64.encode(&text)));
        osc("133;C");
        started = Instant::now();
        // ls: Tessera's folder view, above the next prompt.
        let cwd = std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        if !background {
            if let Some(plan) = Python::attach(|py| ls_plan(py, ns.bind(py), &text, &cwd)) {
                editor.ed.show_ls(crate::editor::ls::Ls::new(plan, &cwd));
                runtime::STATUS.store(0, Ordering::SeqCst);
                editor.ed.duration_ms = started.elapsed().as_millis() as u64;
                osc("133;D;0");
                fresh = true;
                continue;
            }
        }
        let exit = Python::attach(|py| run_line(py, ns.bind(py), &text));
        editor.ed.duration_ms = started.elapsed().as_millis() as u64;
        if let Some(c) = exit {
            osc(&format!("133;D;{c}"));
            code = c;
            break;
        }
        osc(&format!("133;D;{}", runtime::STATUS.load(Ordering::SeqCst)));
        fresh = true;
    }
    let _ = started;
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With type checking on, a check asks for one, the editor's tick runs
    /// it in the background, and the next check has its problem at the
    /// right place. (Skipped without ty or pyright.)
    #[test]
    fn editor_types_come_in() {
        if ["ty", "pyright"].into_iter().all(|c| crate::runtime::which(c).is_none()) {
            return;
        }
        let _g = crate::runner::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ns = Python::attach(|py| crate::runner::new_namespace(py, "__main__", vec![]).unwrap().unbind());
        let mut h = TesshHooks { ns, checked: Default::default(), types: Some(std::sync::Arc::new(std::sync::Mutex::new(TypeState::default()))) };
        let text = "y: str = (len \"abc\")";
        assert!(h.check(text).is_empty(), "nothing until the check comes back");
        let mut back = false;
        for _ in 0..300 {
            if h.tick() {
                back = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(back, "the type check never came back");
        let errs = h.check(text);
        assert_eq!(errs.len(), 1, "{errs:?}");
        assert!(errs[0].2.contains("assignable"), "{errs:?}");
        // (ty marks the call from its parenthesis, pyright from its name.)
        assert!([9, 10].contains(&errs[0].0), "{errs:?}");
    }
}
