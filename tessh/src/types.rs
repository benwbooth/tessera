//! `tessh --check --types`: type checking with Python's own checkers (ty, or
//! pyright). The file is compiled to Python as it would run, written out
//! with a stub for tessh's runtime, checked, and each problem put back on
//! the tessh line and column it came from.

use crate::reader::{char_cols, read_at};
use crate::runner::{compile_module, init};
use pyo3::prelude::*;
use std::process::Command;

/// A problem the checker found, on the tessh source: line (from 1), column
/// and end column (in characters, from 0), severity and message.
#[derive(Debug, Clone)]
pub struct Diag {
    pub line: u32,
    pub col: u32,
    pub end_col: u32,
    pub severity: String,
    pub message: String,
}

/// What the compiled code uses of tessh's runtime, for the checker: what's
/// typed here is checked, anything else is Any.
const STUB: &str = r#"from typing import Any, Callable, Iterator, Mapping

def __getattr__(name: str) -> Any: ...

class Output(str):
    code: int
    err: str
    attached: bool
    @property
    def ok(self) -> bool: ...
    @property
    def lines(self) -> list[str]: ...

class Failed:
    error: BaseException
    def __bool__(self) -> bool: ...

class Thunk:
    def __init__(self, f: Callable[[], Any]) -> None: ...
    def force(self) -> Any: ...

class AttrSet(Mapping[str, Any]):
    def __getitem__(self, k: str) -> Any: ...
    def __getattr__(self, k: str) -> Any: ...
    def __iter__(self) -> Iterator[str]: ...
    def __len__(self) -> int: ...
    def __or__(self, other: Mapping[str, Any]) -> AttrSet: ...
    def __ror__(self, other: Mapping[str, Any]) -> AttrSet: ...
    def __call__(self, *a: Any, **k: Any) -> Any: ...

def cmd(ns: Any, head: Any, args: Any, redirs: Any, mode: str = ..., force: bool = ...) -> Any: ...
def lookup(ns: Any, name: str) -> Any: ...
def failed(e: BaseException) -> Failed: ...
def attrs(keys: list[str], vals: list[Any]) -> AttrSet: ...
def attr_of(s: Any, k: str) -> Any: ...
def args_set(given: Any, kw: Any, required: Any, allowed: Any, defaults: Any) -> tuple[AttrSet, AttrSet]: ...
def with_args(f: Any, args: Any) -> Any: ...
def with_lookup(scopes: Any, ns: Any, name: str) -> Any: ...
def curried(f: Any, arities: Any) -> Any: ...
def curried_by(arities: Any) -> Callable[[Any], Any]: ...
"#;

/// Which checker: "ty", "pyright", or the first found (ty on $PATH, pyright
/// on $PATH, then ty through uv).
fn checker_command(which: Option<&str>, fetch: bool) -> Result<(String, Vec<String>), String> {
    // (The ty beside tessh, in its own bin — the static file carries one —
    // then what's on PATH.)
    let on_path = |n: &str| {
        std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(n))).filter(|p| p.is_file()).map(|p| p.to_string_lossy().to_string()).or_else(|| crate::runtime::which(n))
    };
    match which {
        Some("pyright") => on_path("pyright").map(|p| ("pyright".into(), vec![p])).ok_or_else(|| "pyright isn't installed".into()),
        Some("ty") | None => {
            if let Some(p) = on_path("ty") {
                return Ok(("ty".into(), vec![p]));
            }
            if which.is_none() {
                if let Some(p) = on_path("pyright") {
                    return Ok(("pyright".into(), vec![p]));
                }
            }
            match crate::deps::uv_command() {
                Some(mut uv) => {
                    uv.extend(["tool", "run", "--quiet"].map(String::from));
                    if !fetch {
                        // (Only a ty uv already has.)
                        uv.push("--offline".into());
                    }
                    uv.push("ty".into());
                    Ok(("ty".into(), uv))
                }
                None => Err("no type checker: install ty (uv tool install ty) or pyright".into()),
            }
        }
        Some(other) => Err(format!("--types={other}: ty or pyright")),
    }
}

/// A node's place: (line, col, end line, end col), as Python's ast has them.
type Span = (u32, u32, u32, u32);

fn span(n: &Bound<'_, PyAny>) -> Option<Span> {
    let get = |a: &str| n.getattr(a).ok().and_then(|v| v.extract::<Option<u32>>().ok()).flatten();
    let l = get("lineno")?;
    let c = get("col_offset")?;
    Some((l, c, get("end_lineno").unwrap_or(l), get("end_col_offset").unwrap_or(c)))
}

fn contains(s: &Span, line: u32, col: u32) -> bool {
    (line, col) >= (s.0, s.1) && (line, col) <= (s.2, s.3)
}

/// The tessh place of a place in the written-out Python: the smallest node
/// there that came from the source, else the nearest one before it.
fn map_back(table: &[(Span, Span)], line: u32, col: u32) -> Option<Span> {
    let size = |s: &Span| ((s.2 - s.0) as u64) << 32 | (s.3 as u64).saturating_sub(s.1 as u64);
    table
        .iter()
        .filter(|(g, _)| contains(g, line, col))
        .min_by_key(|(g, _)| size(g))
        .or_else(|| table.iter().filter(|(g, _)| (g.0, g.1) <= (line, col)).max_by_key(|(g, _)| (g.0, g.1)))
        .map(|(_, o)| *o)
}

/// Type-check tessh source. Read and compile errors come back as problems
/// too; an Err is a checker that couldn't run.
pub fn type_check(py: Python<'_>, text: &str, filename: &str, which: Option<&str>) -> Result<Vec<Diag>, String> {
    match prepare(py, text, filename, which, true)? {
        Ok(p) => py.detach(|| p.run()),
        Err(problems) => Ok(problems),
    }
}

/// A check ready to run: the Python written out, the checker's command, and
/// the way back to tessh's lines. Running it needs no Python.
pub struct Prepared {
    text: String,
    kind: String,
    cmd: Vec<String>,
    dir: std::path::PathBuf,
    py_name: String,
    table: Vec<(Span, Span)>,
    header_lines: u32,
    indent: u32,
}

/// The Python side of a check (quick): Ok(Err(problems)) when the text
/// doesn't read or compile. fetch: ty may be fetched through uv (the
/// language server doesn't, so it never downloads on its own).
pub fn prepare(py: Python<'_>, text: &str, filename: &str, which: Option<&str>, fetch: bool) -> Result<Result<Prepared, Vec<Diag>>, String> {
    let problems = crate::runner::check(py, text, filename);
    if !problems.is_empty() {
        return Ok(Err(problems.into_iter().map(|(line, col, end_col, message)| Diag { line, col, end_col, severity: "error".into(), message }).collect()));
    }
    init(py).map_err(|e| e.to_string())?;
    let lines = read_at(text, 1).map_err(|e| e.msg)?;
    let m = compile_module(py, &lines).map_err(|e| e.msg)?;
    let ast = py.import("ast").map_err(|e| e.to_string())?;
    // (A Python keyword as a name — for pass in …, which runs, since the
    // tree isn't checked for them — given a _ so the text parses.)
    (|| -> PyResult<()> {
        let kw = py.import("keyword")?.getattr("iskeyword")?;
        for n in ast.getattr("walk")?.call1((&m,))?.try_iter()? {
            let n = n?;
            for a in ["id", "arg", "name"] {
                if let Ok(v) = n.getattr(a) {
                    if let Ok(s) = v.extract::<String>() {
                        if kw.call1((s.as_str(),))?.is_truthy()? && !n.get_type().name()?.to_string().starts_with("Match") {
                            n.setattr(a, format!("{s}_"))?;
                        }
                    }
                }
            }
        }
        Ok(())
    })()
    .map_err(|e| e.to_string())?;
    let body: String = ast.getattr("unparse").and_then(|u| u.call1((&m,))).and_then(|s| s.extract()).map_err(|e| e.to_string())?;
    // (The written-out Python, parsed again, beside the compiled one: the
    // same tree, so node n of one is node n of the other.)
    let table = (|| -> PyResult<Vec<(Span, Span)>> {
        let again = ast.getattr("parse")?.call1((&body,))?;
        let walk = ast.getattr("walk")?;
        let a: Vec<Bound<'_, PyAny>> = walk.call1((&m,))?.try_iter()?.collect::<Result<_, _>>()?;
        let b: Vec<Bound<'_, PyAny>> = walk.call1((&again,))?.try_iter()?.collect::<Result<_, _>>()?;
        let mut out = vec![];
        for (o, g) in a.iter().zip(b.iter()) {
            if o.get_type().name()?.to_string() != g.get_type().name()?.to_string() {
                break;
            }
            if let (Some(os), Some(gs)) = (span(o), span(g)) {
                if os.0 > 0 {
                    out.push((gs, os));
                }
            }
        }
        Ok(out)
    })()
    .map_err(|e| e.to_string())?;

    let (kind, mut cmd) = checker_command(which, fetch)?;
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("tessh-types-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stem: String = std::path::Path::new(filename).file_stem().map(|s| s.to_string_lossy().replace(|c: char| !c.is_alphanumeric() && c != '_', "_")).unwrap_or_else(|| "stdin".into());
    let py_file = dir.join(format!("{stem}.py"));
    // (The names tessh puts in every namespace — CommandFailed, the core
    // functions, lib, __tessh_forms__ — declared, as they'll be there.)
    let names: Vec<String> = (|| -> PyResult<Vec<String>> {
        let ns = crate::runner::new_namespace(py, "__main__", vec![])?;
        let builtins = py.import("builtins")?;
        let mut out = vec![];
        for k in ns.keys() {
            let k: String = k.extract()?;
            if k != "__builtins__" && k != "__name__" && k != "__tessh__" && crate::reader::is_ident(&k) && !builtins.hasattr(k.as_str())? {
                out.push(k);
            }
        }
        out.sort();
        Ok(out)
    })()
    .map_err(|e| e.to_string())?;
    let names_stub: String = std::iter::once("from typing import Any\n".to_string()).chain(names.iter().map(|n| format!("{n}: Any\n"))).collect();
    let mut header = "import __tessh__\n".to_string();
    if !names.is_empty() {
        header.push_str(&format!("from __tessh_names__ import {}\n", names.join(", ")));
    }
    // (Top-level await, which tessh allows and Python's module doesn't:
    // the module checked as the body of an async function.)
    let needs_async = py
        .import("builtins")
        .and_then(|b| b.getattr("compile")?.call1((&body, "<check>", "exec")))
        .err()
        .is_some_and(|e| e.to_string().contains("async") || e.to_string().contains("await"));
    let (body, indent) = if needs_async && !body.contains("import *") {
        header.push_str("async def __tessh_main__() -> None:\n");
        (body.lines().map(|l| format!("    {l}")).collect::<Vec<_>>().join("\n"), 4u32)
    } else {
        (body, 0)
    };
    let header_lines = header.lines().count() as u32;
    std::fs::write(&py_file, format!("{header}{body}\n")).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("__tessh__.pyi"), STUB).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("__tessh_names__.pyi"), names_stub).map_err(|e| e.to_string())?;
    // (tessh modules it imports, compiled beside it, so they're checked
    // against as they are.)
    write_tessh_imports(py, &m, filename, &dir).map_err(|e| e.to_string())?;
    // (The Python tessh runs, and its search path: what the script imports,
    // PEP 723 dependencies too, is found as it would be.)
    let mut version = String::new();
    let (prefix, paths): (String, Vec<String>) = (|| -> PyResult<(String, Vec<String>, String)> {
        let sys = py.import("sys")?;
        let prefix: String = sys.getattr("prefix")?.extract()?;
        let paths: Vec<String> = sys.getattr("path")?.extract()?;
        let v = sys.getattr("version_info")?;
        let version = format!("{}.{}", v.getattr("major")?, v.getattr("minor")?);
        Ok((prefix, paths, version))
    })()
    .map(|(p, s, v)| {
        version = v;
        (p, s)
    })
    .map_err(|e| e.to_string())?;
    let stdlib = |p: &str| {
        let last = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        (last.starts_with("python3") && !last.contains("site")) || last == "lib-dynload" || p.ends_with(".zip")
    };
    let ty_paths: Vec<String> = paths.iter().filter(|p| !p.is_empty() && std::path::Path::new(p).is_dir() && !stdlib(p)).cloned().collect();
    let extra: Vec<String> = paths.into_iter().filter(|p| !p.is_empty() && std::path::Path::new(p).is_dir() && !p.starts_with(&prefix)).collect();
    if kind == "ty" {
        cmd.extend(["check", "--output-format", "concise", "--no-progress"].map(String::from));
        // (The Python's version, and its search path but the standard
        // library, whose types ty has its own of: tessh's Python, whose
        // folders are symlinked, isn't one ty takes as --python.)
        cmd.push("--python-version".into());
        cmd.push(version.clone());
        for p in &ty_paths {
            cmd.push("--extra-search-path".into());
            cmd.push(p.clone());
        }
        cmd.push(py_file.to_string_lossy().to_string());
    } else {
        let cfg = serde_json::json!({
            "reportMissingModuleSource": false,
            // (A tessh line's value is often unused: it's shown, or it's
            // the function's value.)
            "reportUnusedExpression": false,
            "extraPaths": extra,
        });
        std::fs::write(dir.join("pyrightconfig.json"), cfg.to_string()).map_err(|e| e.to_string())?;
        cmd.extend(["--outputjson", "--pythonpath"].map(String::from));
        cmd.push(format!("{prefix}/bin/python3"));
        cmd.push(py_file.to_string_lossy().to_string());
    }
    let py_name = py_file.file_name().unwrap().to_string_lossy().to_string();
    Ok(Ok(Prepared { text: text.to_string(), kind, cmd, dir, py_name, table, header_lines, indent }))
}

impl Prepared {
    /// Run the checker (slow: no Python needed) and bring its problems back
    /// to the tessh text.
    pub fn run(self) -> Result<Vec<Diag>, String> {
        let r = self.run_in();
        let _ = std::fs::remove_dir_all(&self.dir);
        r
    }

    fn run_in(&self) -> Result<Vec<Diag>, String> {
    let (kind, table, header_lines, indent, text) = (&self.kind, &self.table, self.header_lines, self.indent, self.text.as_str());
    let out = run(&self.cmd, &self.dir)?;
    let mut found: Vec<(u32, u32, String, String)> = vec![];
    if kind == "ty" {
        // (path:line:col: severity[rule] message)
        let name = &self.py_name;
        for l in out.lines() {
            let Some(i) = l.find(&format!("{name}:")) else { continue };
            let rest = &l[i + name.len() + 1..];
            let mut it = rest.splitn(3, ':');
            let (Some(line), Some(col), Some(msg)) = (it.next(), it.next(), it.next()) else { continue };
            let (Ok(line), Ok(col)) = (line.parse::<u32>(), col.parse::<u32>()) else { continue };
            let msg = msg.trim();
            let (sev, msg) = msg.split_once('[').map(|(s, r)| (s.trim().to_string(), r.to_string())).unwrap_or(("error".into(), msg.to_string()));
            // ("rule] message" → "message [rule]")
            let msg = match msg.split_once("] ") {
                Some((rule, m)) => format!("{m} [{rule}]"),
                None => msg,
            };
            found.push((line, col.saturating_sub(1), sev, msg));
        }
    } else {
        let v: serde_json::Value = serde_json::from_str(&out).map_err(|e| format!("pyright: {e}"))?;
        for d in v["generalDiagnostics"].as_array().into_iter().flatten() {
            let line = d["range"]["start"]["line"].as_u64().unwrap_or(0) as u32 + 1;
            let col = d["range"]["start"]["character"].as_u64().unwrap_or(0) as u32;
            let mut msg = d["message"].as_str().unwrap_or("").lines().next().unwrap_or("").to_string();
            if let Some(r) = d["rule"].as_str() {
                msg = format!("{msg} [{r}]");
            }
            found.push((line, col, d["severity"].as_str().unwrap_or("error").to_string(), msg));
        }
    }
    let mut diags = vec![];
    for (line, col, severity, message) in found {
        if line <= header_lines {
            continue;
        }
        let Some(o) = map_back(table, line - header_lines, col.saturating_sub(indent)) else { continue };
        let c = char_cols(text, o.0, o.1);
        let e = if o.2 == o.0 { char_cols(text, o.0, o.3) } else { c + 1 };
        diags.push(Diag { line: o.0, col: c, end_col: e.max(c + 1), severity, message });
    }
    diags.sort_by_key(|d| (d.line, d.col));
    diags.dedup_by(|a, b| a.line == b.line && a.col == b.col && a.message == b.message);
    Ok(diags)
    }
}

/// The .tsh modules m imports (and they import), found as tessh's import
/// finds them, compiled to .py in dir.
fn write_tessh_imports(py: Python<'_>, m: &Bound<'_, PyAny>, filename: &str, dir: &std::path::Path) -> PyResult<()> {
    let mut search: Vec<std::path::PathBuf> = vec![];
    if let Some(p) = std::path::Path::new(filename).parent() {
        search.push(if p.as_os_str().is_empty() { std::path::PathBuf::from(".") } else { p.to_path_buf() });
    }
    search.push(std::path::PathBuf::from("."));
    let paths: Vec<String> = py.import("sys")?.getattr("path")?.extract()?;
    search.extend(paths.into_iter().filter(|p| !p.is_empty()).map(std::path::PathBuf::from));
    let mut seen = std::collections::HashSet::new();
    let mut todo = vec![m.clone()];
    let ast = py.import("ast")?;
    while let Some(m) = todo.pop() {
        for n in ast.getattr("walk")?.call1((&m,))?.try_iter()? {
            let n = n?;
            let ty = n.get_type().name()?.to_string();
            let mods: Vec<String> = match ty.as_str() {
                "Import" => n.getattr("names")?.try_iter()?.map(|a| a?.getattr("name")?.extract::<String>()).collect::<PyResult<_>>()?,
                "ImportFrom" if n.getattr("level")?.extract::<u32>()? == 0 => n.getattr("module")?.extract::<Option<String>>()?.into_iter().collect(),
                _ => continue,
            };
            for name in mods {
                let top = name.split('.').next().unwrap_or("").to_string();
                if !seen.insert(top.clone()) {
                    continue;
                }
                for d in &search {
                    let (src, out) = if d.join(format!("{top}.tsh")).is_file() {
                        (d.join(format!("{top}.tsh")), dir.join(format!("{top}.py")))
                    } else if d.join(&top).join("__init__.tsh").is_file() {
                        let _ = std::fs::create_dir_all(dir.join(&top));
                        (d.join(&top).join("__init__.tsh"), dir.join(&top).join("__init__.py"))
                    } else if d.join(format!("{top}.py")).is_file() || d.join(&top).is_dir() {
                        break;
                    } else {
                        continue;
                    };
                    if let Ok(text) = std::fs::read_to_string(&src) {
                        if let Ok(lines) = read_at(&text, 1) {
                            if let Ok(mm) = compile_module(py, &lines) {
                                if let Ok(code) = ast.getattr("unparse")?.call1((&mm,))?.extract::<String>() {
                                    let _ = std::fs::write(&out, format!("import __tessh__\nfrom __tessh_names__ import *\n{code}\n"));
                                }
                                todo.push(mm);
                            }
                        }
                    }
                    break;
                }
            }
        }
    }
    Ok(())
}

fn run(cmd: &[String], dir: &std::path::Path) -> Result<String, String> {
    let o = Command::new(&cmd[0]).args(&cmd[1..]).current_dir(dir).output().map_err(|e| format!("{}: {e}", cmd[0]))?;
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    if out.trim().is_empty() && !o.status.success() {
        return Err(format!("{}: {}", cmd[0], String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(out)
}
