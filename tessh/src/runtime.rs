//! What compiled tessh calls at run time, as the `__tessh__` module: running
//! programs (pipes, redirections, job control), words (globs, ~), the
//! environment, and the shell builtins (cd, export, …).

use pyo3::exceptions::{PyIndexError, PyNameError, PyOSError, PySystemExit, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString, PyTuple};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Mutex;

pub static STATUS: AtomicI32 = AtomicI32::new(0);
/// Whether anything set the status since `begin_line` (a command, `!`, an
/// exit): a prompt line that set none ends with 0, as its statements succeeded.
pub static STATUS_SET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The status, and that it was set.
pub fn set_status(code: i32) {
    STATUS.store(code, Ordering::SeqCst);
    STATUS_SET.store(true, Ordering::SeqCst);
}

/// A prompt line starts: nothing has set the status yet ($? still the last one).
pub fn begin_line() {
    STATUS_SET.store(false, Ordering::SeqCst);
}

/// A prompt line ran without an error: if no command set the status, it
/// succeeded (0), so a failure before it doesn't linger.
pub fn end_line() {
    if !STATUS_SET.load(Ordering::SeqCst) {
        STATUS.store(0, Ordering::SeqCst);
    }
}
pub static INTERACTIVE: AtomicBool = AtomicBool::new(false);
/// Run attached programs with their output captured and passed on through
/// Python's sys.stdout (the kernel: the notebook shows it).
pub static PASS_THROUGH: AtomicBool = AtomicBool::new(false);
/// Where programs run when tessh has no terminal (the kernel: in the
/// notebook's pane terminal, so a terminal app gets one). Given the shell
/// command and the folder, it gives the exit status, or None to run it here.
pub static TTY_HOOK: std::sync::OnceLock<fn(Python<'_>, &str, &str) -> PyResult<Option<i32>>> = std::sync::OnceLock::new();
/// Told of each program (or pipeline) run, before it runs: {command, argv,
/// cwd, user, env} (the kernel: the notebook's card shows what it ran with).
pub static EXEC_HOOK: std::sync::OnceLock<fn(serde_json::Value)> = std::sync::OnceLock::new();

/// The user tessh runs as.
pub fn user_name() -> String {
    let uid = unsafe { libc::getuid() };
    let pw = unsafe { libc::getpwuid(uid) };
    if pw.is_null() {
        return std::env::var("USER").unwrap_or_else(|_| uid.to_string());
    }
    unsafe { std::ffi::CStr::from_ptr((*pw).pw_name) }.to_string_lossy().to_string()
}

/// The environment programs get, NAME=value, sorted.
pub fn env_list() -> Vec<String> {
    let mut env: Vec<String> = std::env::vars_os().map(|(k, v)| format!("{}={}", k.to_string_lossy(), v.to_string_lossy())).collect();
    env.sort();
    env
}

/// What a pipeline runs with, for EXEC_HOOK.
fn exec_record(cmds: &[Stage]) -> serde_json::Value {
    let line = cmds
        .iter()
        .map(|c| {
            let mut w: Vec<String> = c.words.iter().map(|w| sh_quote(w)).collect();
            for (op, t) in &c.redirs {
                w.push(match t {
                    Some(t) => format!("{op} {}", sh_quote(t)),
                    None => op.clone(),
                });
            }
            w.join(" ")
        })
        .collect::<Vec<_>>()
        .join(" | ");
    let cwd = std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    serde_json::json!({"command": line, "argv": cmds.iter().map(|c| c.words.clone()).collect::<Vec<_>>(),
                       "cwd": cwd, "user": user_name(), "env": env_list()})
}

/// The environment when the hook was set: what differs is passed along.
pub static HOOK_ENV: std::sync::OnceLock<std::collections::HashMap<String, String>> = std::sync::OnceLock::new();
static OLDPWD: Mutex<Option<String>> = Mutex::new(None);
static DIRSTACK: Mutex<Vec<String>> = Mutex::new(Vec::new());

const PRELUDE: &str = r#"
class Output(str):
    """A program's standard output (minus the last newline), with its exit
    status. True when the program succeeded."""
    def __new__(cls, text="", code=0, err="", attached=False):
        o = str.__new__(cls, text)
        o.code = code
        o.err = err
        o.attached = attached
        return o
    ok = property(lambda s: s.code == 0)
    lines = property(lambda s: s.splitlines())
    def __bool__(self):
        return self.code == 0
    def __repr__(self):
        if self.attached and not str(self):
            return f"<exit {self.code}>"
        r = str.__repr__(self)
        return r if self.code == 0 else f"Output({r}, code={self.code})"

class Failed:
    """What (expr)? gives when expr raised: false, with the exception as
    .error. `(int $s)? || 0` falls back; `raise $r.error` raises it again."""
    __slots__ = ("error",)
    def __init__(self, error):
        self.error = error
    def __bool__(self):
        return False
    ok = property(lambda s: False)
    def __str__(self):
        return str(self.error)
    def __repr__(self):
        return f"Failed({self.error!r})"

# ---- before each prompt -----------------------------------------------------

def direnv_hook():
    """direnv, as `eval "$(direnv hook bash)"` has it, when you want it:
    `prompt_hooks.append $direnv_hook` (in ~/.config/tessh/rc.tsh). Then
    before each prompt (and notebook cell), the environment of the folder's
    .envrc, or what it set taken back on leaving. Nothing when direnv isn't
    installed; TESSH_DIRENV=0 turns it off."""
    import __tessh__
    __tessh__.direnv_export()

# The functions run before each prompt (and each notebook cell), in order:
# bash's PROMPT_COMMAND. @before_prompt adds one; none to start with
# (direnv's is there to add).
prompt_hooks = []

def before_prompt(f):
    """@before_prompt on a def: run it before each prompt (and each notebook
    cell), as bash's PROMPT_COMMAND. Gives back the function."""
    prompt_hooks.append(f)
    return f

def run_prompt_hooks():
    import sys
    for f in list(prompt_hooks):
        try:
            f()
        except KeyboardInterrupt:
            raise
        except BaseException as e:
            print(f"tessh: before_prompt {getattr(f, '__name__', f)}: {e}", file=sys.stderr)

_runner = None

def run_top(coro):
    """A script's, prompt line's or cell's top-level await: run on one event
    loop for the session, so a task or client made on one line is there on
    the next. Ctrl-C cancels what's awaited."""
    import asyncio, atexit
    global _runner
    try:
        asyncio.get_running_loop()
    except RuntimeError:
        pass
    else:
        coro.close()
        raise RuntimeError("a top-level await in code run from inside a running event loop (source, or an import, from async code): put it in an async def and await that")
    if _runner is None:
        _runner = asyncio.Runner()
        atexit.register(_runner.close)
    # (The current loop again, before and after: an asyncio.run in between
    # leaves none, and ensure_future on a later line should find this one.)
    asyncio.set_event_loop(_runner.get_loop())
    try:
        return _runner.run(coro)
    finally:
        asyncio.set_event_loop(_runner.get_loop())

class CommandFailed(Exception):
    """What (cmd)! raises when cmd fails, and what a failing program on a
    line of its own raises in strict mode: .status, .stderr (what it said,
    when that was kept) and .command (its line)."""
    def __init__(self, status=1, stderr="", command=""):
        super().__init__(status, stderr, command)
        self.status = status
        self.stderr = stderr
        self.command = command
    def __str__(self):
        s = f"{self.command} failed" if self.command else "command failed"
        s += f" (status {self.status})"
        err = (self.stderr or "").strip()
        return f"{s}: {err}" if err else s
    def __repr__(self):
        return f"CommandFailed({self.status!r}, {self.stderr!r}, {self.command!r})"

# ---- pretty printing ------------------------------------------------------

_notebook = False   # (the kernel sets it: cards show color)

def _wants_color(f=None):
    import os, sys
    if os.environ.get("NO_COLOR") or os.environ.get("TERM") == "dumb":
        return False
    if _notebook:
        return True
    f = f if f is not None else sys.stdout
    try:
        return f.isatty()
    except Exception:
        return False

def _width():
    import os, shutil
    if _notebook:
        return 80   # (a card is narrower than the terminal $COLUMNS speaks for)
    try:
        return int(os.environ["COLUMNS"])
    except (KeyError, ValueError):
        pass
    return shutil.get_terminal_size((100, 24)).columns

_COLORS = {"str": "32", "num": "33", "key": "36", "const": "35", "punct": "90", "name": "34"}

def _shown_len(s):
    import re
    return len(re.sub("\x1b\\[[0-9;]*m", "", s))

def _kind(x):
    import dataclasses, os, pathlib, collections
    t = type(x)
    if t in (list, tuple, set, frozenset, dict):
        return t.__name__
    if isinstance(x, tuple) and hasattr(t, "_fields"):
        return "record"
    if dataclasses.is_dataclass(x) and not isinstance(x, type) and t.__dataclass_params__.repr:
        return "record"
    # (The environment: its variables, as a dict.)
    if t.__name__ == "Env" and t.__module__ == "__tessh__" or x is os.environ:
        return "env"
    if t in (collections.Counter, collections.OrderedDict, collections.defaultdict, collections.deque, range) or isinstance(x, pathlib.PurePath):
        return "call"
    return None

class _Name(str):
    """A function's name, shown as its variable: (defaultdict $list {…})."""

def _bare_path(t):
    """Whether t, written bare, reads back as this path."""
    import re
    return bool(re.fullmatch(r"(/|\./|\.\./|~/)[A-Za-z0-9_./+@%=,:~-]*|/|\.|\.\.", t))

def _regex_lit(p):
    """A compiled regex as tessh writes it: re'…' with its flags after it
    (re'abc'i), as it reads back."""
    import re
    flags = "".join(ch for ch, f in (("a", re.ASCII), ("i", re.IGNORECASE), ("m", re.MULTILINE), ("s", re.DOTALL), ("x", re.VERBOSE)) if p.flags & f)
    body = p.pattern
    m = re.match(r"\(\?([aimsx]+)\)", body)
    if m and set(m.group(1)) <= set(flags):
        body = body[m.end():]
    q = "'" if "'" not in body else '"""' if '"""' not in body and not body.endswith('"') else None
    if q is None or ("\n" in body and q == "'"):
        return repr(p)
    return "re" + q + body + q + flags

def _bare_glob(t):
    """Whether t, written bare, reads back as this glob."""
    import re
    return bool(re.fullmatch(r"[A-Za-z0-9_./+@%=,:~*?\[\]!-]+", t)) and any(c in t for c in "*?[")

def _str_lit(x):
    """A str as tessh reads it back: 'raw' when it can be, else "escaped"."""
    if "'" not in x and x.isprintable():
        return "'" + x + "'"
    out = []
    for ch in x:
        if ch in '\\"$':
            out.append("\\" + ch)
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\t":
            out.append("\\t")
        elif ch == "\r":
            out.append("\\r")
        elif not ch.isprintable():
            o = ord(ch)
            out.append(f"\\x{o:02x}" if o < 0x100 else f"\\u{o:04x}" if o < 0x10000 else f"\\U{o:08x}")
        else:
            out.append(ch)
    return '"' + "".join(out) + '"'

def _bytes_lit(x):
    out = []
    for b in x:
        ch = chr(b)
        if ch in '\\"':
            out.append("\\" + ch)
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\t":
            out.append("\\t")
        elif 32 <= b < 127:
            out.append(ch)
        else:
            out.append(f"\\x{b:02x}")
    return 'b"' + "".join(out) + '"'

def pretty(x, color=None, width=None, indent=0, _tree_of=None):
    """x as tessh code that reads back as an equal value: [1 2], {a: 1},
    {1 2}, (1, 2), 'text', (Point x=1 y=2) for a record (a dataclass or
    namedtuple).  What has no such form (a function, a file) is shown as
    Python shows it.  Lists, dicts, sets, tuples and records that don't fit
    in width are laid out over indented lines, colored by type when color is
    true (None, the default: when the output is a terminal or a notebook).
    print uses it for these.  pretty {a: [1 2]} -> "{a: [1 2]}" """
    import math
    if color is None:
        color = _wants_color()
    if width is None:
        width = _width()
    def c(kind, t):
        return f"\x1b[{_COLORS[kind]}m{t}\x1b[0m" if color else t
    def parts(x):
        """(open, [(key or None, value)], close, tuple-like) for a container."""
        k = _kind(x)
        if k == "list":
            return c("punct", "["), [(None, v) for v in x], c("punct", "]"), False
        if k == "tuple":
            return c("punct", "("), [(None, v) for v in x], c("punct", ")"), True
        if k in ("set", "frozenset"):
            try:
                items = sorted(x)
            except TypeError:
                items = list(x)
            if not x:
                return c("punct", "(") + c("name", k), [], c("punct", ")"), False
            if k == "set":
                return c("punct", "{"), [(None, v) for v in items], c("punct", "}"), False
            return c("punct", "(") + c("name", "frozenset") + " " + c("punct", "{"), [(None, v) for v in items], c("punct", "})"), False
        if k == "dict":
            return c("punct", "{"), [(("key", kk), v) for kk, v in x.items()], c("punct", "}"), False
        if k == "env":
            return c("punct", "{"), [(("key", kk), v) for kk, v in sorted(x.items())], c("punct", "}"), False
        if k == "call":
            import collections, pathlib
            t = type(x)
            if isinstance(x, pathlib.PurePath):
                if _bare_path(str(x)):
                    return None
                name, args = "Path", [str(x)]
            elif t is range:
                name, args = "range", ([x.start] if x.start else []) + [x.stop] + ([x.step] if x.step != 1 else [])
                if x.step != 1 and not x.start:
                    args = [0] + args
            elif t is collections.deque:
                name, args = "deque", [list(x)] + ([x.maxlen] if x.maxlen is not None else [])
            elif t is collections.defaultdict:
                f = x.default_factory
                fname = getattr(f, "__name__", None) if f is not None else "None"
                if f is not None and (fname is None or fname == "<lambda>"):
                    return None
                name, args = "defaultdict", [_Name(fname), dict(x)]
            else:
                name, args = t.__name__, [dict(x)]
            return c("punct", "(") + c("name", name), [(None, v) for v in args], c("punct", ")"), "record"
        if k == "record":
            import dataclasses
            if dataclasses.is_dataclass(x):
                fs = [(("field", f.name), getattr(x, f.name)) for f in dataclasses.fields(x) if f.repr]
            else:
                fs = [(("field", n), getattr(x, n)) for n in type(x)._fields]
            return c("punct", "(") + c("name", type(x).__name__), fs, c("punct", ")"), "record"
        return None
    def scalar(x):
        if x is None or x is True or x is False:
            return c("const", repr(x))
        if type(x) is int:
            return c("num", repr(x))
        if type(x) is float:
            if math.isfinite(x):
                return c("num", repr(x))
            return c("punct", "(") + "float " + c("str", "'" + repr(x) + "'") + c("punct", ")")
        if type(x) is complex:
            return c("punct", "(") + "complex " + c("num", repr(x.real)) + " " + c("num", repr(x.imag)) + c("punct", ")")
        import re as _re
        if isinstance(x, _re.Pattern) and isinstance(x.pattern, str):
            return c("str", _regex_lit(x))
        if type(x) is Glob and _bare_glob(x.pattern):
            return c("str", x.pattern)
        if isinstance(x, _pathlib.PurePath) and _bare_path(str(x)):
            return c("str", str(x))
        if type(x) is _Name:
            return c("name", "$" + x if x != "None" else x)
        if type(x) is str:
            return c("str", _str_lit(x))
        if type(x) is bytes:
            return c("str", _bytes_lit(x))
        return repr(x)
    def key(k):
        kind, v = k
        if kind == "field":
            return c("key", v) + c("punct", "=")
        if type(v) is str and v.isidentifier() and v.isascii():
            return c("key", v) + c("punct", ":") + " "
        if v is None or v is True or v is False:
            return c("punct", "(") + c("const", repr(v)) + c("punct", ")") + c("punct", ":") + " "
        if type(v) is str:
            return c("key", _str_lit(v)) + c("punct", ":") + " "
        return flat(v) + c("punct", ":") + " "
    def field_value(k, v, text):
        # (A record's field: a [list], {dict} or {set} reads there in parentheses.)
        if k and k[0] == "field" and _kind(v) in ("list", "dict", "set"):
            return c("punct", "(") + text + c("punct", ")")
        return text
    seen = set()
    def flat(x):
        p = parts(x)
        if p is None:
            return scalar(x)
        o, items, e, kind = p
        if id(x) in seen:
            return o + "..." + e
        seen.add(id(x))
        texts = [(key(k) if k else "") + field_value(k, v, flat(v)) for k, v in items]
        seen.discard(id(x))
        if kind == "record":
            return o + "".join(" " + t for t in texts) + e
        if kind is True:
            if len(texts) == 1:
                return o + texts[0] + c("punct", ",") + e
            return o + c("punct", ", ").join(texts) + e
        return o + " ".join(texts) + e
    def lay(x, at, col):
        """x with its lines indented by at, starting at column col."""
        one = flat(x)
        p = parts(x)
        if p is None or col + _shown_len(one) < width or not p[1] or id(x) in seen:
            return one
        seen.add(id(x))
        o, items, e, kind = p
        comma = c("punct", ",") if kind is True else ""
        pad = " " * (at + 2)
        lines = []
        # (Plain values with no keys: as many to a line as fit.)
        if kind != "record" and all(k is None and parts(v) is None for k, v in items):
            row = ""
            for _, v in items:
                t = scalar(v) + comma
                if row and _shown_len(pad + row + " " + t) > width:
                    lines.append(pad + row)
                    row = ""
                row = row + " " + t if row else t
            lines.append(pad + row)
            items = []
        for k, v in items:
            head = key(k) if k else ""
            wrapped = k is not None and k[0] == "field" and _kind(v) in ("list", "dict", "set")
            body = lay(v, at + 2, at + 2 + _shown_len(head) + (1 if wrapped else 0))
            lines.append(pad + head + field_value(k, v, body) + comma)
        seen.discard(id(x))
        return o + "\n" + "\n".join(lines) + "\n" + " " * at + e
    if _tree_of is not None:
        return _tree_of(x, parts, flat, key, field_value, lay, width)
    return lay(x, indent, indent)

def _tree(x, parts, flat, key, field_value, lay, width):
    """x for a notebook card to fold: {"s": text} for a plain value, or
    {"o": open, "c": close, "f": the whole on a line (or a count), "e":
    open at first, "items": [{"k": key, "v": node, "w": wrapped}], "t": tuple}.
    Texts are colored (ANSI)."""
    seen = set()
    def node(v, col, at):
        p = parts(v)
        if p is None or id(v) in seen:
            return {"s": flat(v)}
        o, items, e, kind = p
        one = flat(v)
        n = len(items)
        # (Folded, it's the whole on a line where that fits, else a count.)
        short = one if col + _shown_len(one) < width else o + "\x1b[90m… " + str(n) + (" item" if n == 1 else " items") + " …\x1b[0m" + e
        # (Plain values with no keys: as many to a line as fit, as pretty does.)
        if kind != "record" and items and all(k is None and parts(vv) is None for k, vv in items):
            comma = "\x1b[90m,\x1b[0m" if kind is True and _wants_color() else ("," if kind is True else "")
            rows, row = [], ""
            for _, vv in items:
                t = flat(vv) + comma
                if row and at + 2 + _shown_len(row + " " + t) > width:
                    rows.append(row)
                    row = ""
                row = row + " " + t if row else t
            rows.append(row)
            return {"o": o, "c": e, "f": short, "e": col + _shown_len(one) >= width, "rows": rows, "t": kind is True}
        seen.add(id(v))
        kids = []
        for k, vv in items:
            head = key(k) if k else ""
            wrapped = k is not None and k[0] == "field" and _kind(vv) in ("list", "dict", "set")
            kids.append({"k": head, "v": node(vv, at + 2 + _shown_len(head), at + 2), "w": wrapped})
        seen.discard(id(v))
        return {"o": o, "c": e, "f": short, "e": n > 0 and col + _shown_len(one) >= width, "items": kids, "t": kind is True}
    return node(x, 0, 0)

def tree(x, color=True, width=None):
    """x as a notebook card folds it (see _tree)."""
    return pretty(x, color=color, width=width, _tree_of=_tree)

def print(*args, sep=" ", end="\n", file=None, flush=False):
    """print: values separated by spaces and a newline after them, as
    Python's print; lists, dicts, sets, tuples and records are laid out by
    pretty (indented over lines when long, colored on a terminal or in a
    notebook).  print $config"""
    import builtins, sys
    out = file if file is not None else sys.stdout
    if file is None or file is sys.stdout:
        color = _wants_color(out)
        # (A path printed is its text; containers are laid out.)
        import re as _re
        args = [pretty(a, color=color) if (_kind(a) and not isinstance(a, _pathlib.PurePath)) or isinstance(a, _re.Pattern) else a for a in args]
    builtins.print(*args, sep=sep, end=end, file=out, flush=flush)

import pathlib as _pathlib

class Path(_pathlib.PosixPath):
    """A path: what /tmp/x, ~/notes, ./run.sh and ../up are as values.  A
    pathlib path ($p.name, $p.parent, $p / 'more', $p.exists, $p.read_text)
    that keeps how it was written (./run.sh stays ./run.sh), which is what
    a command, print and "$p" get; ~ is your home.  + joins as text.
    Path 'x y' makes one from text."""
    def __init__(self, *args, spelled=None):
        super().__init__(*args)
        self._spelled = spelled
    def with_segments(self, *args):
        return Path(*args)
    def __str__(self):
        s = getattr(self, "_spelled", None)
        return s if s is not None else super().__str__()
    def __fspath__(self):
        return str(self)
    def __repr__(self):
        return f"Path({str(self)!r})"
    def __add__(self, other):
        return str(self) + str(other)
    def __radd__(self, other):
        return str(other) + str(self)

def _path_word(text):
    """A path-shaped bare word as a Path (~ expanded; else as written)."""
    import os
    if text.startswith("~"):
        return Path(os.path.expanduser(text))
    return Path(text, spelled=text)

class _NeedHint:
    """Last on sys.meta_path: a module nothing found says how to get it."""
    _pypi = {"cv2": "opencv-python", "PIL": "pillow", "sklearn": "scikit-learn", "yaml": "pyyaml",
             "bs4": "beautifulsoup4", "skimage": "scikit-image", "dateutil": "python-dateutil",
             "mpl_toolkits": "matplotlib", "Crypto": "pycryptodome", "dotenv": "python-dotenv"}
    @classmethod
    def find_spec(cls, name, path=None, target=None):
        if path is not None or "." in name or name.startswith("_"):
            return None
        pkg = cls._pypi.get(name, name)
        raise ModuleNotFoundError(f"No module named {name!r}: `need {pkg}` installs it (from PyPI, once)", name=name)

def _glob_pat(pattern):
    """A pattern as Python's glob reads it: ~ expanded, and bash's [^…] (a
    set not matching) as [!…]."""
    import os, re
    return re.sub(r"\[\^", "[!", os.path.expanduser(pattern))

class Glob:
    """A pattern written bare: *, *.txt, src/**/*.rs, ?.log, [ab]*.  A
    program gets the names it matches; Python gets this: iterate it for
    the matching paths (sorted, read each time), len, in ($p in *.txt),
    [i], .paths.  Printed, or in "$g", it's the names (the pattern itself
    when nothing matches), as echo shows them.  Glob 'x*' makes one."""
    __slots__ = ("pattern",)
    def __init__(self, pattern):
        self.pattern = str(pattern)
    @property
    def paths(self):
        import glob, os
        found = sorted(glob.glob(_glob_pat(self.pattern), recursive=True))
        return [Path(m, spelled=m) for m in found]
    def __iter__(self):
        return iter(self.paths)
    def __len__(self):
        return len(self.paths)
    def __bool__(self):
        return bool(self.paths)
    def __getitem__(self, i):
        return self.paths[i]
    def __contains__(self, x):
        import os
        pat = _glob_pat(self.pattern)
        p = _pathlib.PurePath(os.fspath(x))
        # (A pattern for here, a path written in full: the part under here.)
        if p.is_absolute() and not os.path.isabs(pat):
            try:
                p = p.relative_to(os.getcwd())
            except ValueError:
                return False
        return p.full_match(pat)
    def __str__(self):
        names = self.paths
        return " ".join(str(p) for p in names) if names else self.pattern
    def __repr__(self):
        return f"Glob({self.pattern!r})"
    def __eq__(self, other):
        return isinstance(other, Glob) and other.pattern == self.pattern
    def __hash__(self):
        return hash(("Glob", self.pattern))

_Glob = Glob

def _glob_cmd(words):
    """The glob command: each pattern's matches, sorted, as Paths.  A quoted
    pattern ('*') is matched here; a bare one came already expanded, so a
    name that's there stays as it is.  No match gives nothing."""
    import glob, os
    out = []
    for w in words:
        found = sorted(glob.glob(_glob_pat(w), recursive=True))
        if not found and os.path.lexists(os.path.expanduser(w)):
            found = [w]
        out += [Path(m, spelled=m) for m in found]
    return out

def prog(ns, v, mode):
    """`$cmd args…` with a value at the head: a function is called; text or
    a path runs that program, as bash's `$CMD args` does."""
    import os
    if callable(v) or not isinstance(v, (str, os.PathLike)) or not os.fspath(v):
        return v
    import __tessh__
    return lambda *args: __tessh__.cmd(ns, os.fspath(v), list(args), [], mode, True)

def regex(text):
    """re'…': the pattern compiled (re keeps the compiled ones)."""
    import re
    return re.compile(text)

def matches(s, pattern):
    """s =~ pattern: a regex (re'…') searched in s — the match, or None; a
    Glob (*.py) — whether s, a name or path, fits it; anything else, text —
    whether s has it in it, as is (bash's quoted right side)."""
    import re, os
    if type(pattern) is Glob:
        return os.fspath(s) in pattern if isinstance(s, (str, os.PathLike)) else False
    # (A path, a number: as text.)
    s = os.fspath(s) if isinstance(s, os.PathLike) else s if isinstance(s, (str, bytes)) else str(s)
    if isinstance(pattern, re.Pattern):
        return pattern.search(s)
    return os.fspath(pattern) in s if isinstance(pattern, os.PathLike) else str(pattern) in s

class env_with:
    """NAME=value … program: the program run with those environment
    variables, put back as they were after it, as bash does."""
    def __init__(self, **vs):
        import os
        self.vs = {k: os.fspath(v) if isinstance(v, os.PathLike) else str(v) for k, v in vs.items()}
    def __enter__(self):
        import os
        self.old = {k: os.environ.get(k) for k in self.vs}
        for k, v in self.vs.items():
            os.environ[k] = v
    def __exit__(self, *exc):
        import os
        for k, v in self.old.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v

def _words_as_program(f):
    """f, called with a glob's names where it's given a Glob (as a program
    would be: the pattern itself when nothing matches)."""
    import functools
    @functools.wraps(f)
    def run(*args, **kw):
        out = []
        for a in args:
            if type(a) is Glob:
                names = a.paths
                out.extend(str(p) for p in names) if names else out.append(a.pattern)
            else:
                out.append(a)
        return f(*out, **kw)
    return run

def pick(d, keys, defaults, rest):
    """{a b c=0 **more} = d"""
    mapping = hasattr(d, "keys") and hasattr(d, "__getitem__")
    out = []
    for k in keys:
        if k in defaults:
            out.append(d.get(k, defaults[k]) if mapping else getattr(d, k, defaults[k]))
        else:
            out.append(d[k] if mapping else getattr(d, k))
    if rest:
        out.append({k: v for k, v in (d.items() if mapping else vars(d).items()) if k not in keys})
    return tuple(out)

# ---- Clojure's core functions, Python-sized -------------------------------------

import functools as _ft, itertools as _it

partial = _ft.partial

def identity(x):
    """x itself.  map identity $xs"""
    return x

def constantly(x):
    """A function that always returns x, whatever it's called with."""
    return lambda *a, **k: x

def comp(*fs):
    """comp f g h: a function doing h, then g, then f."""
    if not fs:
        return identity
    def composed(*a, **k):
        v = fs[-1](*a, **k)
        for f in reversed(fs[:-1]):
            v = f(v)
        return v
    return composed

def complement(f):
    """A function returning not f x.  filter (complement even) $xs"""
    return lambda *a, **k: not f(*a, **k)

def juxt(*fs):
    """juxt f g: a function returning [f x, g x]."""
    return lambda *a, **k: [f(*a, **k) for f in fs]

# ---- lazy values and attribute sets (Nix's) ----------------------------------

import os, sys, itertools
from collections.abc import Mapping

class InfiniteRecursion(RecursionError):
    """A lazy value that needs itself to be worked out."""


class Thunk:
    """A value worked out the first time it's wanted, then kept."""
    __slots__ = ("f", "v", "state")

    def __init__(self, f):
        self.f, self.v, self.state = f, None, 0

    def force(self):
        if self.state == 2:
            return self.v
        if self.state == 1:
            raise InfiniteRecursion("infinite recursion: a lazy value needs itself")
        self.state = 1
        try:
            v = self.f()
            while isinstance(v, Thunk):
                v = v.force()
        except BaseException:
            self.state = 0
            raise
        self.v, self.state, self.f = v, 2, None
        return v

    def __repr__(self):
        return repr(self.v) if self.state == 2 else "«lazy»"


def force(v):
    """v's value, if it's lazy (a Thunk); v otherwise."""
    return v.force() if isinstance(v, Thunk) else v


def deep_force(v):
    """v with everything in it worked out (Nix's deepSeq): sets, lists,
    dicts, all the way down. Returns v."""
    v = force(v)
    if isinstance(v, AttrSet):
        for k in v._d:
            deep_force(v[k])
    elif isinstance(v, dict):
        for x in v.values():
            deep_force(x)
    elif isinstance(v, (list, tuple)):
        for x in v:
            deep_force(x)
    return v


class AttrSet(Mapping):
    """Nix's attribute set: names to values, each worked out only when it's
    read (s.name, s["name"]) and then kept. Names come sorted. s | t is
    Nix's s // t: t's names win, and nothing is worked out. Calling a set
    with __functor calls that; str of one with __toString or outPath gives
    that."""
    __slots__ = ("_d",)

    def __init__(self, d=None, **kw):
        object.__setattr__(self, "_d", dict(d or (), **kw))

    def _fill(self, keys, vals):
        self._d.update(zip(keys, vals))
        return self

    def __getitem__(self, k):
        v = self._d[k]
        if isinstance(v, Thunk):
            v = v.force()
            self._d[k] = v
        return v

    def __getattr__(self, k):
        if k.startswith("__") and k.endswith("__"):
            raise AttributeError(k)
        try:
            return self[k]
        except KeyError:
            raise AttributeError(f"attribute '{k}' missing (it has {', '.join(sorted(self._d)) or 'none'})") from None

    def __setattr__(self, k, v):
        raise TypeError("a set doesn't change: make a new one, $s | {%s=…}" % k)

    def __contains__(self, k):
        return k in self._d

    def __iter__(self):
        return iter(sorted(self._d))

    def __len__(self):
        return len(self._d)

    def __or__(self, other):
        if isinstance(other, AttrSet):
            return AttrSet({**self._d, **other._d})
        if isinstance(other, Mapping):
            return AttrSet({**self._d, **other})
        return NotImplemented

    def __ror__(self, other):
        if isinstance(other, Mapping):
            return AttrSet({**dict(other), **self._d})
        return NotImplemented

    def __eq__(self, other):
        if isinstance(other, AttrSet):
            return sorted(self._d) == sorted(other._d) and all(self[k] == other[k] for k in self._d)
        if isinstance(other, Mapping):
            return dict(self) == dict(other)
        return NotImplemented

    __hash__ = None

    def __call__(self, *a, **k):
        if "__functor" not in self._d:
            raise TypeError("a set without __functor isn't a function")
        return self["__functor"](self)(*a, **k)

    def __str__(self):
        if "__toString" in self._d:
            return str(self["__toString"](self))
        if "outPath" in self._d:
            return str(self["outPath"])
        return repr(self)

    def __repr__(self):
        parts = []
        for k in sorted(self._d):
            v = self._d[k]
            parts.append(f"{k}={'«lazy»' if isinstance(v, Thunk) and v.state != 2 else repr(force(v))}")
        return "{" + " ".join(parts) + "}"

    def __dir__(self):
        return sorted(self._d)

    def raw(self, k):
        """The value as it is, lazy or not (no working out)."""
        return self._d[k]


def attrs(keys, vals):
    """A set of those names and values (a value may be a Thunk)."""
    return AttrSet(dict(zip(keys, vals)))


def attr_of(s, k):
    """s's attribute k: a set's, a mapping's, else an object's."""
    s = force(s)
    try:
        return s[k] if isinstance(s, Mapping) else getattr(s, k)
    except (KeyError, AttributeError):
        raise AttributeError(f"attribute '{k}' missing") from None


def fix(f):
    """The set f makes when given itself (Nix's lib.fix): f's values can
    use the finished set's, lazily: fix (fn [self] = a = 1; b = $self.a + 1)."""
    box = []

    class _Self(Mapping):
        __slots__ = ()

        def __getitem__(self, k):
            return box[0][k]

        def __getattr__(self, k):
            if k.startswith("__") and k.endswith("__"):
                raise AttributeError(k)
            return attr_of(box[0], k)

        def __iter__(self):
            return iter(box[0])

        def __len__(self):
            return len(box[0])

        def __contains__(self, k):
            return k in box[0]

        def __repr__(self):
            return "«self»" if not box else repr(box[0])

    box.append(None)
    box[0] = force(f(_Self()))
    return box[0]


def extends(overlay, f):
    """f with overlay on top (Nix's lib.extends): overlay gets the final
    set and the one before, and what it gives is laid over that one.
    fix (extends $overlay $base)."""
    def g(final):
        prev = f(final)
        return prev | overlay(final)(prev) if _curried_one(overlay) else prev | overlay(final, prev)
    return g


def _curried_one(f):
    return isinstance(f, Curried) and f.arities and f.arities[0] == 1


def compose_extensions(*overlays):
    """Several overlays as one, applied in order."""
    def composed(final, prev=None):
        if prev is None:
            return lambda prev: composed(final, prev)
        out = AttrSet()
        for o in overlays:
            step = o(final)(prev | out) if _curried_one(o) else o(final, prev | out)
            out = out | step
        return out
    return composed


def apply_overlays(base, *overlays):
    """fix with each overlay laid on the base set's function in turn."""
    f = base if callable(base) else (lambda final: base)
    for o in overlays:
        f = extends(o, f)
    return fix(f)


def args_set(given, kw, required, allowed, defaults):
    """A {…} parameter's set: what it was given (a set, or names=values),
    checked for the names it needs and takes, with the defaults under it."""
    if given is None:
        given = AttrSet()
    elif not isinstance(given, AttrSet):
        if not isinstance(given, Mapping):
            raise TypeError(f"takes a set ({{…}} or names=values), not {type(given).__name__}")
        given = AttrSet(dict(given))
    if kw:
        given = given | kw
    missing = [n for n in required if n not in given]
    if missing:
        raise TypeError("called without " + ", ".join(missing))
    if allowed is not None:
        extra = sorted(k for k in given._d if k not in allowed)
        if extra:
            raise TypeError("called with " + ", ".join(extra) + ", which it doesn't take (... in its {…} takes any)")
    return (AttrSet(defaults) | given if defaults else given), given


def with_args(f, args):
    """f, marked with the names its {…} parameter takes (True: a default)."""
    try:
        f.__tessh_args__ = args
    except (AttributeError, TypeError):
        pass
    return f


def is_scope(v):
    """A value `with` opens as Nix's (a set), not Python's (a context manager)."""
    return isinstance(v, Mapping) and not hasattr(v, "__enter__")


def scope_cm(v):
    import contextlib
    return contextlib.nullcontext(v) if is_scope(v) else v


def with_lookup(scopes, ns, name):
    """A name in with blocks: the innermost set that has it, else as usual."""
    for sc in scopes:
        if is_scope(sc) and name in sc:
            return sc[name]
    import __tessh__ as T
    return T.lookup(ns, name)


def function_args(f):
    """Nix's builtins.functionArgs: the names f takes by name, each True if
    it has a default."""
    import inspect
    tagged = getattr(f, "__tessh_args__", None)
    if tagged is not None:
        return AttrSet(tagged)
    out = {}
    for prm in inspect.signature(f).parameters.values():
        if prm.kind in (prm.KEYWORD_ONLY, prm.POSITIONAL_OR_KEYWORD):
            out[prm.name] = prm.default is not prm.empty
    return AttrSet(out)


def call_package(pkgs, f, overrides=None, **kw):
    """Nix's callPackage: call f with what it asks for by name from pkgs,
    overrides (a set or name=value) winning. f may be a .tsh file's path,
    loaded first."""
    if isinstance(f, (str, os.PathLike)):
        f = load(f)
    over = dict(overrides or {}, **kw)
    takes = function_args(f)
    if getattr(f, "__tessh_args__", None) is not None:
        # (A {…} parameter: given a set, so nothing it doesn't use is worked out.)
        lazy = {}
        for n in takes:
            if n in over:
                lazy[n] = over[n]
            elif n in pkgs:
                lazy[n] = Thunk((lambda n: lambda: pkgs[n])(n))
            elif not takes[n]:
                raise TypeError(f"call_package: {getattr(f, '__name__', 'it')} needs {n}, and the set has none")
        return f(AttrSet(lazy))
    args = {}
    for n in takes:
        if n in over:
            args[n] = over[n]
        elif n in pkgs:
            args[n] = pkgs[n]
        elif not takes[n]:
            raise TypeError(f"call_package: {getattr(f, '__name__', 'it')} needs {n}, and the set has none")
    return f(**args)


_loaded = {}


def load(path):
    """A .tsh file's value (Nix's import): its `default` if it has one,
    else its names as a set. A folder means its default.tsh. Each file is
    run once."""
    import __tessh__ as T, types
    path = os.path.abspath(os.path.expanduser(os.fspath(path)))
    if os.path.isdir(path):
        path = os.path.join(path, "default.tsh")
    if path in _loaded:
        return _loaded[path]
    mod = types.ModuleType("__tessh_load__")
    ns = mod.__dict__
    T.run_module(path, ns)
    missing = object()
    names = {k: v for k, v in ns.items() if not k.startswith("_") and getattr(T, k, missing) is not v}
    v = names["default"] if "default" in names else AttrSet(names)
    _loaded[path] = v
    return v


class _Lib:
    """Nix's lib and builtins, as far as Python doesn't have them already."""

    @staticmethod
    def attr_names(s):
        return sorted(s)

    @staticmethod
    def attr_values(s):
        return [s[k] for k in sorted(s)]

    @staticmethod
    def map_attrs(f, s):
        return AttrSet({k: Thunk((lambda k: lambda: f(k, s[k]))(k)) for k in s})

    @staticmethod
    def filter_attrs(pred, s):
        return AttrSet({k: _raw(s, k) for k in s if pred(k, s[k])})

    @staticmethod
    def list_to_attrs(pairs):
        out = {}
        for p in pairs:
            name, value = (p["name"], p["value"]) if isinstance(p, Mapping) else p
            out.setdefault(name, value)
        return AttrSet(out)

    @staticmethod
    def gen_attrs(names, f):
        return AttrSet({n: Thunk((lambda n: lambda: f(n))(n)) for n in names})

    @staticmethod
    def remove_attrs(s, names):
        return AttrSet({k: _raw(s, k) for k in s if k not in set(names)})

    @staticmethod
    def intersect_attrs(a, b):
        return AttrSet({k: _raw(b, k) for k in b if k in a})

    @staticmethod
    def cat_attrs(name, sets):
        return [s[name] for s in sets if name in s]

    @staticmethod
    def zip_attrs_with(f, sets):
        names = sorted({k for s in sets for k in s})
        return AttrSet({n: Thunk((lambda n: lambda: f(n, [s[n] for s in sets if n in s]))(n)) for n in names})

    @staticmethod
    def recursive_update(a, b):
        out = dict(_rawmap(a))
        for k in b:
            if k in a and isinstance(a[k], Mapping) and isinstance(b[k], Mapping):
                out[k] = _Lib.recursive_update(a[k], b[k])
            else:
                out[k] = _raw(b, k)
        return AttrSet(out)

    @staticmethod
    def attr_by_path(path, default, s):
        for k in path:
            if not isinstance(s, Mapping) or k not in s:
                return default
            s = s[k]
        return s

    @staticmethod
    def set_attr_by_path(path, value):
        for k in reversed(path):
            value = AttrSet({k: value})
        return value

    @staticmethod
    def has_attr_by_path(path, s):
        for k in path:
            if not isinstance(s, Mapping) or k not in s:
                return False
            s = s[k]
        return True

    @staticmethod
    def optional_attrs(cond, s):
        return s if cond else AttrSet()

    @staticmethod
    def optionals(cond, xs):
        return list(xs) if cond else []

    @staticmethod
    def optional(cond, x):
        return [x] if cond else []

    @staticmethod
    def generic_closure(start_set, operator):
        """builtins.genericClosure: start_set's items and everything operator
        reaches from them, each key once."""
        seen, out, work = set(), [], list(start_set)
        while work:
            item = work.pop(0)
            k = item["key"]
            if k in seen:
                continue
            seen.add(k)
            out.append(item)
            work.extend(operator(item))
        return out

    @staticmethod
    def compare_versions(a, b):
        sa, sb = _Lib.split_version(a), _Lib.split_version(b)
        for x, y in itertools.zip_longest(sa, sb, fillvalue=""):
            if x == y:
                continue
            xd, yd = x.isdigit(), y.isdigit()
            if xd and yd:
                return -1 if int(x) < int(y) else 1
            if x == "pre":
                return -1
            if y == "pre":
                return 1
            if x == "":
                return -1 if yd else 1
            if y == "":
                return 1 if xd else -1
            if xd != yd:
                return 1 if xd else -1
            return -1 if x < y else 1
        return 0

    @staticmethod
    def split_version(v):
        import re
        return re.findall(r"\d+|[^\d.\-]+", v)

    @staticmethod
    def parse_drv_name(s):
        import re
        m = re.match(r"^(.*?)-(?=\d)(.*)$", s)
        return AttrSet(name=m.group(1), version=m.group(2)) if m else AttrSet(name=s, version="")

    @staticmethod
    def concat_strings_sep(sep, xs):
        return sep.join(map(str, xs))

    @staticmethod
    def concat_map_strings(f, xs):
        return "".join(f(x) for x in xs)

    @staticmethod
    def replace_strings(froms, tos, s):
        out, i = [], 0
        while i <= len(s):
            for a, b in zip(froms, tos):
                if a and s.startswith(a, i):
                    out.append(b)
                    i += len(a)
                    break
            else:
                if i < len(s):
                    out.append(s[i])
                i += 1
        return "".join(out)

    @staticmethod
    def trace(msg, v):
        print(f"trace: {msg}", file=sys.stderr)
        return v

    @staticmethod
    def seq(a, b):
        force(a)
        return b

    @staticmethod
    def deep_seq(a, b):
        deep_force(a)
        return b

    @staticmethod
    def try_eval(f):
        try:
            return AttrSet(success=True, value=deep_force(f() if callable(f) else f))
        except Exception:
            return AttrSet(success=False, value=False)

    @staticmethod
    def to_json(v):
        import json
        return json.dumps(deep_force(v), default=lambda o: dict(o) if isinstance(o, Mapping) else str(o), separators=(",", ":"))

    @staticmethod
    def from_json(s):
        import json
        return json.loads(s, object_hook=AttrSet)

    @staticmethod
    def hash_string(algo, s):
        import hashlib
        return hashlib.new(algo, s.encode()).hexdigest()

    fix = staticmethod(fix)
    extends = staticmethod(extends)
    compose_extensions = staticmethod(compose_extensions)
    apply_overlays = staticmethod(apply_overlays)
    function_args = staticmethod(function_args)
    call_package = staticmethod(call_package)
    force = staticmethod(force)
    deep_force = staticmethod(deep_force)

    def __dir__(self):
        return [n for n in type(self).__dict__ if not n.startswith("_")]

    def __repr__(self):
        return "<lib: " + " ".join(sorted(self.__dir__())) + ">"


def _raw(s, k):
    return s.raw(k) if isinstance(s, AttrSet) else s[k]


def _rawmap(s):
    return s._d if isinstance(s, AttrSet) else s


lib = _Lib()

class Curried:
    """A function taking its arguments a group at a time (def f [a] [b],
    or curry f): with fewer it waits for the rest, with more the value
    it gives is called with what's left."""
    __slots__ = ("f", "arities", "args", "__wrapped__")

    def __init__(self, f, arities, args=()):
        self.f, self.arities, self.args = f, tuple(arities), tuple(args)
        self.__wrapped__ = f

    def __call__(self, *a, **k):
        if k:
            raise TypeError(f"{self.__name__} is curried: its arguments go in order, without names")
        args = self.args + a
        f, ar = self.f, self.arities
        while ar and len(args) >= ar[0]:
            f, args, ar = f(*args[:ar[0]]), args[ar[0]:], ar[1:]
        if ar:
            return Curried(f, ar, args)
        return f(*args) if args else f

    @property
    def __name__(self):
        return getattr(self.f, "__name__", "curried")

    @property
    def __doc__(self):
        return getattr(self.f, "__doc__", None)

    def __repr__(self):
        got = f" given {len(self.args)}" if self.args else ""
        return f"<curried {self.__name__} {list(self.arities)}{got}>"

    def __get__(self, obj, cls=None):
        # (A curried def in a class: the object is its first argument.)
        if obj is None:
            return self
        import functools
        return functools.partial(self, obj)


def curried(f, arities):
    """def f [a] [b]: f taking [a], then [b]."""
    return Curried(f, arities)


def curried_by(arities):
    """def f [a] [b]'s decorator: curried(f, arities)."""
    return lambda f: Curried(f, arities)


def curry(f, n=None):
    """curry f: f taking its arguments one or more at a time, as many as it
    needs (n, or its required positional parameters): ((curry $max 2) 1) 3 is 3."""
    if n is None:
        import inspect
        ps = inspect.signature(f).parameters.values()
        n = sum(1 for p in ps if p.default is p.empty and p.kind in (p.POSITIONAL_ONLY, p.POSITIONAL_OR_KEYWORD))
    return Curried(f, [n]) if n else f


def trampoline(f, *a, **k):
    """trampoline f args: f's value, and while that's a function, its value
    called with nothing: functions that call each other last, without the
    stack growing (each returns (fn (other x)) instead of calling it)."""
    v = f(*a, **k)
    while callable(v):
        v = v()
    return v

def inc(x):
    """x + 1."""
    return x + 1

def dec(x):
    """x - 1."""
    return x - 1

def first(xs):
    """The first item of xs, or None if it's empty.  first [1 2 3] -> 1"""
    return next(iter(xs), None)

def second(xs):
    """The second item of xs, or None.  second [1 2 3] -> 2"""
    return next(_it.islice(xs, 1, None), None)

def last(xs):
    """The last item of xs, or None if it's empty.  last [1 2 3] -> 3"""
    if hasattr(xs, "__getitem__") and hasattr(xs, "__len__"):
        return xs[-1] if len(xs) else None
    v = None
    for v in xs:
        pass
    return v

def rest(xs):
    """All of xs but the first, as a list.  rest [1 2 3] -> [2 3]"""
    return list(_it.islice(xs, 1, None))

def butlast(xs):
    """All of xs but the last, as a list.  butlast [1 2 3] -> [1 2]"""
    return list(xs)[:-1]

def take(n, xs):
    """The first n items of xs (any iterable, endless ones too), as a list.  take 2 [1 2 3] -> [1 2]"""
    return list(_it.islice(xs, n))

def drop(n, xs):
    """xs without its first n items, as a list.  drop 1 [1 2 3] -> [2 3]"""
    return list(_it.islice(xs, n, None))

def take_while(pred, xs):
    """Items of xs from the start while pred is true.  take_while (fn x ($x < 3)) [1 2 3 1] -> [1 2]"""
    return list(_it.takewhile(pred, xs))

def drop_while(pred, xs):
    """xs from the first item where pred is false.  drop_while (fn x ($x < 3)) [1 2 3 1] -> [3 1]"""
    return list(_it.dropwhile(pred, xs))

def some(pred, xs):
    """The first true pred x, else None."""
    for x in xs:
        v = pred(x)
        if v:
            return v
    return None

def every(pred, xs):
    """Whether pred is true for every item of xs (true for none)."""
    return all(pred(x) for x in xs)

def keep(f, xs):
    """f of each x, leaving out the Nones."""
    return [v for v in map(f, xs) if v is not None]

def mapcat(f, *xss):
    """f of each item (of several lists, side by side), the results joined as one list.  mapcat (fn x [$x $x]) [1 2] -> [1 1 2 2]"""
    return [y for ys in map(f, *xss) for y in ys]

def frequencies(xs):
    """How many times each item appears: {item: count}.  frequencies 'abca' -> {a: 2 b: 1 c: 1}"""
    out = {}
    for x in xs:
        out[x] = out.get(x, 0) + 1
    return out

def group_by(f, xs):
    """Items grouped by f of each: {f x: [x …]}, in order.  group_by len [a bb c] -> {1: [a c] 2: [bb]}"""
    out = {}
    for x in xs:
        out.setdefault(f(x), []).append(x)
    return out

def partition(n, xs, step=None, pad=None):
    """Lists of n (every step); a short last one only with pad."""
    xs = list(xs)
    step = step or n
    out = []
    for i in range(0, len(xs), step):
        chunk = xs[i:i + n]
        if len(chunk) < n:
            if pad is None:
                break
            chunk = (chunk + list(pad))[:n]
        out.append(chunk)
    return out

def partition_all(n, xs, step=None):
    """Lists of n (every step), the last one short if they don't come out even."""
    xs = list(xs)
    return [xs[i:i + n] for i in range(0, len(xs), step or n)]

def partition_by(f, xs):
    """Runs of xs where f gives the same value, each a list.  partition_by even [1 3 2 4 5] -> [[1 3] [2 4] [5]]"""
    return [list(g) for _, g in _it.groupby(xs, f)]

def interpose(sep, xs):
    """xs with sep between each two items.  interpose , [a b c] -> [a , b , c]"""
    out = []
    for i, x in enumerate(xs):
        if i:
            out.append(sep)
        out.append(x)
    return out

def interleave(*xss):
    """The first of each list, then the second of each, …, until the shortest runs out.  interleave [1 2] [a b] -> [1 a 2 b]"""
    return [x for xs in zip(*xss) for x in xs]

def distinct(xs):
    """xs without repeats, in first-seen order.  distinct [1 2 1 3] -> [1 2 3]"""
    return list(dict.fromkeys(xs))

def flatten(xs):
    """Nested lists and tuples as one list."""
    out = []
    for x in xs:
        if isinstance(x, (list, tuple)):
            out.extend(flatten(x))
        else:
            out.append(x)
    return out

def iterate(f, x):
    """x, f x, f (f x), … (endless: take some)."""
    while True:
        yield x
        x = f(x)

def repeatedly(f, n=None):
    """f called n times (endless without n)."""
    if n is not None:
        return [f() for _ in range(n)]
    return (f() for _ in _it.count())

def zipmap(keys, vals):
    """A dict from keys to vals, side by side.  zipmap [a b] [1 2] -> {a: 1 b: 2}"""
    return dict(zip(keys, vals))

def select_keys(d, keys):
    """A dict with only those keys of d that it has.  select_keys {a: 1 b: 2} [a] -> {a: 1}"""
    return {k: d[k] for k in keys if k in d}

def merge_with(f, *ds):
    """The dicts merged; a key in more than one gets f of their values.  merge_with + {a: 1} {a: 2} -> {a: 3}"""
    out = {}
    for d in ds:
        for k, v in d.items():
            out[k] = f(out[k], v) if k in out else v
    return out

def get_in(d, path, default=None):
    """d[a][b][c] for path [a b c], or default where it's missing."""
    for k in path:
        try:
            d = d[k]
        except (KeyError, IndexError, TypeError):
            return default
    return d

def assoc_in(d, path, v):
    """A copy of d with d[a][b] = v (missing dicts made)."""
    path = list(path)
    if not path:
        return v
    out = dict(d) if isinstance(d, dict) else list(d) if isinstance(d, list) else {}
    k = path[0]
    inner = out[k] if (isinstance(out, dict) and k in out) or (isinstance(out, list) and -len(out) <= k < len(out)) else {}
    out[k] = assoc_in(inner, path[1:], v)
    return out

def update_in(d, path, f, *args):
    """A copy of d with d[a][b] = f d[a][b] args…"""
    return assoc_in(d, path, f(get_in(d, path), *args))
"#;

/// Clojure-style functions every namespace gets (the prelude's).
pub const CORE: &[&str] = &["partial", "identity", "constantly", "comp", "complement", "juxt", "trampoline", "curry", "fix", "call_package", "load", "lib", "inc", "dec", "first", "second", "last", "rest", "butlast", "take", "drop", "take_while", "drop_while", "some", "every", "keep", "mapcat", "frequencies", "group_by", "partition", "partition_all", "partition_by", "interpose", "interleave", "distinct", "flatten", "iterate", "repeatedly", "zipmap", "select_keys", "merge_with", "get_in", "assoc_in", "update_in"];

fn prelude(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    static P: pyo3::sync::PyOnceLock<Py<PyModule>> = pyo3::sync::PyOnceLock::new();
    Ok(P.get_or_try_init(py, || -> PyResult<Py<PyModule>> {
        Ok(PyModule::from_code(py, &std::ffi::CString::new(PRELUDE).unwrap(), c"<tessh>", c"__tessh_prelude__")?.unbind())
    })?
    .bind(py)
    .clone())
}

pub(crate) fn output(py: Python<'_>, text: &str, code: i32, attached: bool) -> PyResult<Py<PyAny>> {
    Ok(prelude(py)?.getattr("Output")?.call1((text, code, "", attached))?.unbind())
}

fn decode(py: Python<'_>, b: &[u8]) -> PyResult<String> {
    PyBytes::new(py, b).call_method1("decode", ("utf-8", "surrogateescape"))?.extract()
}

// ---- names ----------------------------------------------------------------------

fn builtins_dict<'py>(py: Python<'py>, ns: &Bound<'py, PyDict>) -> PyResult<Bound<'py, PyDict>> {
    match ns.get_item("__builtins__")? {
        Some(b) => match b.cast_into::<PyDict>() {
            Ok(d) => Ok(d),
            Err(e) => Ok(e.into_inner().getattr("__dict__")?.cast_into::<PyDict>()?),
        },
        None => Ok(py.import("builtins")?.getattr("__dict__")?.cast_into::<PyDict>()?),
    }
}

/// $name for a name the compiler didn't know: the module's, a builtin, or an
/// environment variable.
#[pyfunction]
fn lookup<'py>(py: Python<'py>, ns: Bound<'py, PyDict>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    if let Some(v) = ns.get_item(name)? {
        return Ok(v);
    }
    if let Some(v) = builtins_dict(py, &ns)?.get_item(name)? {
        return Ok(v);
    }
    if EXPLICIT.load(Ordering::SeqCst) {
        if std::env::var_os(name).is_some() {
            return Err(PyNameError::new_err(format!(
                "name '{name}' is not defined (set -o explicit is on: use $env.{name} for environment variables)"
            )));
        }
        return Err(PyNameError::new_err(format!("name '{name}' is not defined")));
    }
    if let Ok(v) = std::env::var(name) {
        return Ok(PyString::new(py, &v).into_any());
    }
    Err(PyNameError::new_err(format!("name '{name}' is not defined (and there's no environment variable {name})")))
}

/// A macro template's free name, where a local of the same name would hide it.
#[pyfunction]
fn free<'py>(py: Python<'py>, ns: Bound<'py, PyDict>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    if let Some(v) = ns.get_item(name)? {
        return Ok(v);
    }
    if let Some(v) = builtins_dict(py, &ns)?.get_item(name)? {
        return Ok(v);
    }
    Err(PyNameError::new_err(format!("name '{name}' is not defined")))
}

/// A name alone on a line: called if it's callable.
#[pyfunction]
fn auto<'py>(v: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if v.is_callable() {
        v.call0()
    } else {
        Ok(v)
    }
}

static DISPLAY: Mutex<Option<Py<PyAny>>> = Mutex::new(None);

pub fn set_display(f: Py<PyAny>) {
    *DISPLAY.lock().unwrap() = Some(f);
}

/// The notebook's way to show a value, in the kernel.
pub fn display_hook(py: Python<'_>) -> Option<Py<PyAny>> {
    DISPLAY.lock().unwrap().as_ref().map(|d| d.clone_ref(py))
}

/// Show a value at the REPL (the last form of an input).
#[pyfunction]
fn show(py: Python<'_>, v: Bound<'_, PyAny>) -> PyResult<()> {
    // (A Failed, from ? or a ||?/&&? that gave up, is shown as a failed
    // command is: by its status, ✘. `r = (expr)?` keeps it to look at.)
    if v.is_none() || is_attached_output(&v) || v.is_instance(&prelude(py)?.getattr("Failed")?)? {
        return Ok(());
    }
    // (`cmd &` at the prompt: "[1] 12345" said it already.)
    if crate::jobs::announced(&v) {
        return Ok(());
    }
    let d = DISPLAY.lock().unwrap().as_ref().map(|d| d.clone_ref(py));
    match d {
        Some(d) => {
            d.call1(py, (v,))?;
        }
        None => {
            py.import("builtins")?.setattr("_", &v)?;
            let r = pretty_text(py, &v, None)?;
            py.import("builtins")?.getattr("print")?.call1((r,))?;
        }
    }
    Ok(())
}

/// A value as pretty shows it (color: None for "when it's a terminal or notebook").
pub fn pretty_text(py: Python<'_>, v: &Bound<'_, PyAny>, color: Option<bool>) -> PyResult<String> {
    let kw = PyDict::new(py);
    kw.set_item("color", color)?;
    prelude(py)?.getattr("pretty")?.call((v,), Some(&kw))?.extract()
}

/// A missing module's error says `need` gets it.
pub fn install_import_hint(py: Python<'_>) -> PyResult<()> {
    let hint = prelude(py)?.getattr("_NeedHint")?;
    let mp = py.import("sys")?.getattr("meta_path")?;
    if !mp.contains(&hint)? {
        mp.call_method1("append", (hint,))?;
    }
    Ok(())
}

/// In the kernel: values go to notebook cards, which show color.
pub fn set_notebook(py: Python<'_>) -> PyResult<()> {
    prelude(py)?.setattr("_notebook", true)
}

/// A value as a notebook card folds it (JSON), if it's one that folds.
pub fn tree_json(py: Python<'_>, v: &Bound<'_, PyAny>) -> Option<String> {
    let p = prelude(py).ok()?;
    if !p.getattr("_kind").ok()?.call1((v,)).ok()?.is_truthy().ok()? {
        return None;
    }
    let t = p.getattr("tree").ok()?.call1((v,)).ok()?;
    py.import("json").ok()?.call_method1("dumps", (t,)).ok()?.extract().ok()
}

fn is_attached_output(v: &Bound<'_, PyAny>) -> bool {
    v.getattr("attached").and_then(|a| a.extract::<bool>()).unwrap_or(false) && v.extract::<String>().map(|s| s.is_empty()).unwrap_or(false)
}

/// $HISTCMD: the history number of the command running now (at the prompt;
/// 1 in a script, as bash has it).
#[pyfunction]
fn histcmd(py: Python<'_>) -> PyResult<i64> {
    if !INTERACTIVE.load(Ordering::SeqCst) {
        return Ok(1);
    }
    let n = py.import("__tessh_shell__")?.getattr("_history")?.call0()?.len()?;
    Ok(n.max(1) as i64)
}

/// $? set from Python (subshell's block, run in a fork).
#[pyfunction]
fn set_last_status(code: i32) {
    set_status(code);
}

#[pyfunction]
fn status() -> i32 {
    STATUS.load(Ordering::SeqCst)
}

/// (expr)? when expr raised: a Failed holding the exception, and $? 1.
#[pyfunction]
fn failed(py: Python<'_>, e: Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    set_status(1);
    Ok(prelude(py)?.getattr("Failed")?.call1((e,))?.unbind())
}

/// Strict mode (`strict`, `set -e`, `tessh -e`): a program that fails on a
/// line of its own raises CommandFailed, as a builtin there already stops
/// the script.
pub static STRICT: AtomicBool = AtomicBool::new(false);

fn command_failed(py: Python<'_>, code: i32, err: &str, cmd: &str) -> PyErr {
    match prelude(py).and_then(|p| p.getattr("CommandFailed")).and_then(|c| c.call1((code, err, cmd))) {
        Ok(e) => PyErr::from_value(e),
        Err(e) => e,
    }
}

/// (x)!: x, unless it failed. A Failed raises its exception again; a
/// command's result with a nonzero status raises CommandFailed (status,
/// what it said on stderr when that was kept, and cmd, its line).
#[pyfunction]
#[pyo3(signature = (v, cmd=""))]
fn ensure<'py>(py: Python<'py>, v: Bound<'py, PyAny>, cmd: &str) -> PyResult<Bound<'py, PyAny>> {
    let p = prelude(py)?;
    if v.is_instance(&p.getattr("Failed")?)? {
        return Err(PyErr::from_value(v.getattr("error")?));
    }
    if v.is_instance(&p.getattr("Output")?)? {
        let code: i32 = v.getattr("code")?.extract()?;
        if code != 0 {
            let err: String = v.getattr("err")?.extract().unwrap_or_default();
            return Err(command_failed(py, code, &err, cmd));
        }
    }
    Ok(v)
}

/// After a program or pipe on a line of its own: in strict mode, a failure
/// raises CommandFailed.
/// Whether `trap … ERR` is set (shell.rs): run for a failing command on a
/// line of its own, before strict mode stops the script.
pub static ERR_TRAP: AtomicBool = AtomicBool::new(false);
/// `trap … DEBUG`, and `set -x`: something to do before each command.
pub static DEBUG_TRAP: AtomicBool = AtomicBool::new(false);
pub static XTRACE: AtomicBool = AtomicBool::new(false);
/// `set -o pipefail`: a pipe's status is its last failing stage's.
pub static PIPEFAIL: AtomicBool = AtomicBool::new(false);
/// `set -v`: each line shown (to stderr) as it's read.
pub static VERBOSE: AtomicBool = AtomicBool::new(false);
static PIPESTATUS: Mutex<Vec<i32>> = Mutex::new(Vec::new());

/// A pipe's programs' statuses, kept as $PIPESTATUS: its status, the last
/// one's (with pipefail, the last that failed).
pub fn pipe_status(codes: Vec<i32>) -> i32 {
    let last = codes.last().copied().unwrap_or(0);
    let code = if PIPEFAIL.load(Ordering::SeqCst) { codes.iter().rev().find(|c| **c != 0).copied().unwrap_or(0) } else { last };
    *PIPESTATUS.lock().unwrap() = codes;
    code
}

/// $PIPESTATUS: the statuses of the last pipe's programs.
#[pyfunction]
fn pipestatus() -> Vec<i32> {
    let v = PIPESTATUS.lock().unwrap().clone();
    if v.is_empty() { vec![STATUS.load(Ordering::SeqCst)] } else { v }
}

/// Before a command: set -x's `+ line`, and the DEBUG trap.
fn before_command(py: Python<'_>, line: &str) -> PyResult<()> {
    if DEBUG_TRAP.load(Ordering::SeqCst) || XTRACE.load(Ordering::SeqCst) {
        py.import("__tessh_shell__")?.getattr("before_command")?.call1((line,))?;
    }
    Ok(())
}

fn strict_check(py: Python<'_>, v: Py<PyAny>, cmd: &str) -> PyResult<Py<PyAny>> {
    if ERR_TRAP.load(Ordering::SeqCst) && STATUS.load(Ordering::SeqCst) != 0 {
        let code = STATUS.load(Ordering::SeqCst);
        py.import("__tessh_shell__")?.getattr("run_err_trap")?.call0()?;
        // ($? in it, and after, is the command's.)
        set_status(code);
    }
    if STRICT.load(Ordering::SeqCst) {
        let code = STATUS.load(Ordering::SeqCst);
        if code != 0 {
            let err: String = v.bind(py).getattr("err").and_then(|e| e.extract()).unwrap_or_default();
            return Err(command_failed(py, code, &err, cmd));
        }
    }
    Ok(v)
}

/// `! cmd`: its status the other way round, 1 for success and 0 for
/// failure, $? too, as bash's !. (Not a command: Python's not.)
#[pyfunction]
fn negate(py: Python<'_>, v: Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    if v.hasattr("code")? && v.hasattr("attached")? {
        let code: i32 = v.getattr("code")?.extract()?;
        let new = if code == 0 { 1 } else { 0 };
        set_status(new);
        let text: String = v.str()?.extract()?;
        let attached: bool = v.getattr("attached")?.extract()?;
        return output(py, &text, new, attached);
    }
    Ok(pyo3::types::PyBool::new(py, !v.is_truthy()?).to_owned().into_any().unbind())
}

// ---- words ----------------------------------------------------------------------

#[pyfunction]
fn g(py: Python<'_>, pattern: Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    Ok(prelude(py)?.getattr("_Glob")?.call1((pattern.str()?,))?.unbind())
}

pub fn expanduser(s: &str) -> String {
    if s == "~" || s.starts_with("~/") {
        if let Ok(h) = std::env::var("HOME") {
            return format!("{h}{}", &s[1..]);
        }
    } else if let Some(rest) = s.strip_prefix('~') {
        let (user, tail) = rest.split_once('/').map(|(u, t)| (u, format!("/{t}"))).unwrap_or((rest, String::new()));
        if let Ok(c) = std::ffi::CString::new(user) {
            let pw = unsafe { libc::getpwnam(c.as_ptr()) };
            if !pw.is_null() {
                let dir = unsafe { std::ffi::CStr::from_ptr((*pw).pw_dir) }.to_string_lossy().to_string();
                return dir + &tail;
            }
        }
    }
    s.to_string()
}

#[pyfunction]
fn t(v: Bound<'_, PyAny>) -> PyResult<Bound<'_, PyAny>> {
    match v.extract::<String>() {
        Ok(s) if s.starts_with('~') => Ok(PyString::new(v.py(), &expanduser(&s)).into_any()),
        _ => Ok(v),
    }
}

/// `set -f` (noglob): globs stay as written.
pub static NOGLOB: AtomicBool = AtomicBool::new(false);
/// `set -n` (noexec): a script's lines are read and checked, not run.
pub static NOEXEC: AtomicBool = AtomicBool::new(false);
/// `set -o ignoreeof`: Ctrl+D at the prompt ten times before it leaves.
pub static IGNOREEOF: AtomicBool = AtomicBool::new(false);
/// `set -o explicit`: a name that isn't a function is an error, not a
/// program; `\name` (or a path) runs a program.
pub static EXPLICIT: AtomicBool = AtomicBool::new(false);

fn glob_expand(p: &str) -> Vec<String> {
    let p = expanduser(p);
    if NOGLOB.load(Ordering::SeqCst) {
        return vec![p];
    }
    if !p.contains(['*', '?', '[']) {
        return vec![p];
    }
    // (bash's [^…] is the glob crate's [!…].)
    let p = p.replace("[^", "[!");
    // (A dot file only for a part of the pattern that starts with a dot, and
    // never . or .., as bash has it. The glob crate's own require_literal_
    // leading_dot drops every dot file, .b* too, and gives . and .. for .*;
    // with ** its way is kept.)
    let deep = p.contains("**");
    let opts = glob::MatchOptions { case_sensitive: true, require_literal_separator: true, require_literal_leading_dot: deep };
    let pat_parts: Vec<&str> = p.split('/').collect();
    let dot_ok = |m: &str| {
        let parts: Vec<&str> = m.split('/').collect();
        // (From the end: the crate leaves out a leading ./ of the pattern.)
        deep || parts.iter().rev().zip(pat_parts.iter().rev()).all(|(n, q)| if *n == "." || *n == ".." { n == q } else { !n.starts_with('.') || q.starts_with('.') })
    };
    let mut m: Vec<String> = glob::glob_with(&p, opts).map(|it| it.filter_map(|x| x.ok()).map(|x| x.to_string_lossy().to_string()).filter(|x| dot_ok(x)).collect()).unwrap_or_default();
    m.sort();
    if m.is_empty() {
        vec![p]
    } else {
        m
    }
}

fn word(v: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(b) = v.cast::<PyBytes>() {
        return decode(v.py(), b.as_bytes());
    }
    if v.hasattr("__fspath__")? {
        return v.call_method0("__fspath__")?.extract();
    }
    Ok(v.str()?.to_string())
}

/// The arguments: globs expanded, lists spread.
fn argv(py: Python<'_>, items: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    let globc = prelude(py)?.getattr("_Glob")?;
    let mut out = vec![];
    for x in items.try_iter()? {
        let x = x?;
        if x.is_instance(&globc)? {
            out.extend(glob_expand(&x.getattr("pattern")?.extract::<String>()?));
        } else if x.is_instance_of::<PyList>() || x.is_instance_of::<PyTuple>() {
            for y in x.try_iter()? {
                let y = y?;
                // (A glob in it, as `def ll *w` then `ls *$w` gives: its names.)
                if y.is_instance(&globc)? {
                    out.extend(glob_expand(&y.getattr("pattern")?.extract::<String>()?));
                } else {
                    out.push(word(&y)?);
                }
            }
        } else if x.is_none() || is_attached_output(&x) {
            continue;
        } else if py.import("inspect")?.call_method1("isroutine", (&x,))?.is_truthy()? {
            // (A method not called, $s.lower: its repr isn't what was meant.)
            return Err(PyTypeError::new_err(format!("a function, not its value, given to a program: {} (call it: put it in parentheses alone, or give it its arguments)", x.repr()?)));
        } else {
            out.push(word(&x)?);
        }
    }
    Ok(out)
}

// ---- running ----------------------------------------------------------------------

#[pyclass(module = "__tessh__")]
pub struct Stage {
    /// cmd, call or value
    kind: &'static str,
    words: Vec<String>,
    redirs: Vec<(String, Option<String>)>,
    obj: Option<Py<PyAny>>,
}

#[pymethods]
impl Stage {
    fn __repr__(&self) -> String {
        match self.kind {
            "cmd" => format!("Cmd({})", self.words.join(" ")),
            k => format!("<{k} stage>"),
        }
    }
}

#[pyfunction]
fn call_stage(f: Py<PyAny>) -> Stage {
    Stage { kind: "call", words: vec![], redirs: vec![], obj: Some(f) }
}

#[pyfunction]
fn value_stage(v: Py<PyAny>) -> Stage {
    Stage { kind: "value", words: vec![], redirs: vec![], obj: Some(v) }
}

fn redirs_of(r: &Bound<'_, PyAny>) -> PyResult<Vec<(String, Option<String>)>> {
    let mut out = vec![];
    for x in r.try_iter()? {
        let x = x?;
        let op: String = x.get_item(0)?.extract()?;
        let t = x.get_item(1)?;
        let here = op.ends_with("<<") || op.ends_with("<<<");
        out.push((op, if t.is_none() { None } else if here { Some(word(&t)?) } else { Some(expanduser(&word(&t)?)) }));
    }
    Ok(out)
}

fn is_command_fn(v: &Bound<'_, PyAny>) -> bool {
    v.hasattr("_tessh_command").unwrap_or(false)
}

fn resolve_callable<'py>(py: Python<'py>, ns: &Bound<'py, PyDict>, name: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
    if name.contains(['.', '/']) {
        return Ok(None);
    }
    let v = match ns.get_item(name)? {
        Some(v) => Some(v),
        None => builtins_dict(py, ns)?.get_item(name)?,
    };
    Ok(v.filter(|v| v.is_callable()))
}

/// A command: a Python function by that name if there is one (unless
/// forced), else a program. mode: attach, capture, bg or stage.
#[pyfunction]
#[pyo3(signature = (ns, head, args, redirs, mode="attach", force=false))]
fn cmd<'py>(py: Python<'py>, ns: Bound<'py, PyDict>, head: Bound<'py, PyAny>, args: Bound<'py, PyAny>, redirs: Bound<'py, PyAny>, mode: &str, force: bool) -> PyResult<Py<PyAny>> {
    // ("stmt": a command whose status nothing checks, a line of its own.
    // Otherwise "attach".)
    let unchecked = mode == "stmt";
    let mode = if unchecked { "attach" } else { mode };
    let words = argv(py, &args)?;
    let red = redirs_of(&redirs)?;
    let head_s = word(&head)?;
    if mode != "stage" && (DEBUG_TRAP.load(Ordering::SeqCst) || XTRACE.load(Ordering::SeqCst)) {
        let mut all = vec![head_s.clone()];
        all.extend(words.iter().cloned());
        before_command(py, &shell_join(&all))?;
    }
    // (A line that's only a folder — ~, /tmp, ../src — goes there, as fish
    // does and zsh with autocd: a folder isn't a program.)
    if !force && mode != "stage" && mode != "bg" && words.is_empty() && red.is_empty() {
        let pathish = head_s.contains('/') || head_s.starts_with('~') || head_s == "." || head_s == "..";
        let d = expanduser(&head_s);
        if pathish && std::path::Path::new(&d).is_dir() {
            go(py, &d, false)?;
            set_status(0);
            return Ok(py.None());
        }
    }
    // (`:` is bash's null command: it does nothing, successfully, so
    // `: >file` empties a file and `while :` loops.)
    if head_s == ":" && mode != "stage" && mode != "bg" {
        with_redirs(py, &red, || Ok(()))?;
        set_status(0);
        return output(py, "", 0, mode != "capture");
    }
    if !force {
        if let Some(f) = resolve_callable(py, &ns, &head_s)? {
            // (type ls, hash -r, exec zsh, eval "…": the compiler made them
            // commands, for their words; the shell's, not Python's.)
            let f = shell_dual(py, &head_s, &f)?.unwrap_or(f);
            // (exec with only redirections: they stay, for tessh and every
            // program after, as bash's `exec >log`, `exec 3<file`, `exec 2>&1`.)
            if words.is_empty() && !red.is_empty() && mode != "stage" && f.cast::<Builtin>().is_ok_and(|b| b.get().name == "exec") {
                exec_redirs(py, &red)?;
                set_status(0);
                return output(py, "", 0, mode != "capture");
            }
            let kw = PyDict::new(py);
            if f.hasattr("_tessh_wants_ns")? {
                kw.set_item("_ns", &ns)?;
            }
            let mut fargs: Vec<Bound<'py, PyAny>> = vec![f.clone()];
            fargs.extend(words.iter().map(|w| PyString::new(py, w).into_any()));
            let fargs = PyTuple::new(py, fargs)?;
            if mode == "stage" {
                let partial = py.import("functools")?.getattr("partial")?;
                // (A builtin in a pipe: what it prints goes down the pipe, and
                // what comes in is its input, so `history | grep x` and
                // `echo hi | read v` work. Last in the pipe, its output is shown.)
                // (An alias: its own way in a pipe, … | its text.)
                if let Ok(pf) = f.getattr("_tessh_pipe") {
                    let mut pargs: Vec<Bound<'py, PyAny>> = vec![pf];
                    pargs.extend(words.iter().map(|w| PyString::new(py, w).into_any()));
                    let pargs = PyTuple::new(py, pargs)?;
                    let p = partial.call(&pargs, Some(&kw))?;
                    let kw_last = kw.copy()?;
                    kw_last.set_item("last", true)?;
                    p.setattr("_tessh_last", partial.call(&pargs, Some(&kw_last))?)?;
                    return Ok(Py::new(py, call_stage(p.unbind()))?.into_any());
                }
                if f.cast::<Builtin>().is_ok() {
                    let staged = py.import("__tessh_shell__")?.getattr("staged")?;
                    let mut sargs: Vec<Bound<'py, PyAny>> = vec![staged];
                    sargs.extend(fargs.iter());
                    let sargs = PyTuple::new(py, sargs)?;
                    let p = partial.call(&sargs, Some(&kw))?;
                    let kw_last = kw.copy()?;
                    kw_last.set_item("_last", true)?;
                    p.setattr("_tessh_last", partial.call(&sargs, Some(&kw_last))?)?;
                    return Ok(Py::new(py, call_stage(p.unbind()))?.into_any());
                }
                let p = partial.call(fargs, Some(&kw))?;
                return Ok(Py::new(py, call_stage(p.unbind()))?.into_any());
            }
            let thunk_f = f.clone();
            let kw2 = kw.clone();
            // (A builtin used as a value, `m = (umask)`, `t = (type -t ls)`:
            // what it prints is the value, as bash's $(…) has it.)
            let capture_print = mode == "capture" && f.cast::<Builtin>().is_ok_and(|b| !["source", "exit", "logout", "exec", "eval"].contains(&b.get().name));
            let call = move |py: Python<'py>| -> PyResult<Bound<'py, PyAny>> {
                if capture_print {
                    let mut a: Vec<Bound<'py, PyAny>> = vec![thunk_f.clone()];
                    a.extend(words.iter().map(|w| PyString::new(py, w).into_any()));
                    return py.import("__tessh_shell__")?.getattr("captured")?.call(PyTuple::new(py, a)?, Some(&kw2));
                }
                thunk_f.call(PyTuple::new(py, &words)?, Some(&kw2))
            };
            if mode == "bg" {
                let partial = py.import("functools")?.getattr("partial")?;
                let p = partial.call(fargs, Some(&kw))?;
                return crate::jobs::bg_call(py, p);
            }
            let builtin = f.cast::<Builtin>().ok().map(|b| b.get().name);
            let attached = mode != "capture";
            // (A builtin that fails gives a status, as bash's do, when
            // something checks it: `cd dir || exit 1`, `if cd dir`,
            // `r = (cd dir)`. On a line of its own, nothing checks it, and
            // it stops the script: no `cd dir` failing quietly before an
            // `rm -rf *`. Its message goes where its 2> sends it.)
            let soft = !unchecked && builtin.is_some_and(|n| n != "source");
            return with_redirs(py, &red, || match call(py) {
                Err(e) if soft && e.is_instance_of::<pyo3::exceptions::PyException>(py) => {
                    let name = builtin.unwrap();
                    let msg = e.value(py).str()?.to_string();
                    let msg = if msg.starts_with(&format!("{name}:")) { msg } else { format!("{name}: {msg}") };
                    let code = if msg.contains("usage:") { 2 } else { 1 };
                    let sys = py.import("sys")?;
                    sys.getattr("stdout")?.call_method0("flush")?;
                    let err = sys.getattr("stderr")?;
                    err.call_method1("write", (format!("tessh: {msg}\n"),))?;
                    err.call_method0("flush")?;
                    set_status(code);
                    prelude(py)?.getattr("Output")?.call1(("", code, msg, attached))
                }
                // (On a line of its own, it stops the script, reported as bash
                // reports a builtin's error: one line, without a traceback.)
                Err(e) if builtin.is_some_and(|n| n != "source") && e.is_instance_of::<pyo3::exceptions::PyException>(py) => {
                    let _ = e.value(py).setattr("_tessh_builtin", builtin.unwrap());
                    Err(e)
                }
                r => r,
            })
            .map(|v| v.unbind());
        }
    }
    // (set -o explicit: no falling back to a program. A typo or a missing
    // def is an error; \name, or a path, says a program is meant.)
    if !force && EXPLICIT.load(Ordering::SeqCst) && !head_s.contains('/') {
        return Err(pyo3::exceptions::PyNameError::new_err(format!(
            "name '{head_s}' is not defined (set -o explicit is on: \\{head_s} runs the program)"
        )));
    }
    let mut all = vec![head_s];
    all.extend(words);
    let line = shell_join(&all);
    let stage = Stage { kind: "cmd", words: all, redirs: red, obj: None };
    if mode == "stage" {
        return Ok(Py::new(py, stage)?.into_any());
    }
    let r = run_stages(py, vec![stage], mode)?;
    if unchecked { strict_check(py, r, &line) } else { Ok(r) }
}

/// Python's type, hash, exec or eval, run as a command (`type ls`): the
/// shell's builtin of that name instead.
fn shell_dual<'py>(py: Python<'py>, name: &str, f: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    let name: &'static str = match name {
        "type" => "type",
        "hash" => "hash",
        "exec" => "exec",
        "eval" => "eval",
        _ => return Ok(None),
    };
    if !f.is(&py.import("builtins")?.getattr(name)?) {
        return Ok(None);
    }
    Ok(Some(Py::new(py, Builtin { name })?.into_bound(py).into_any()))
}

/// A tessh builtin by name (`builtin cd /`), or None.
pub fn builtin_named<'py>(py: Python<'py>, name: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
    if let Some(n) = COMMAND_BUILTINS.iter().find(|n| **n == name) {
        return Ok(Some(Py::new(py, Builtin { name: n })?.into_bound(py).into_any()));
    }
    // (set -x, set -o pipefail, set -- args: the compiler sends them here.)
    if name == "set" {
        return Ok(Some(Py::new(py, Builtin { name: "set" })?.into_bound(py).into_any()));
    }
    shell_dual(py, name, &py.import("builtins")?.getattr(match name {
        "type" | "hash" | "exec" | "eval" => name,
        _ => return Ok(None),
    })?)
}

/// Words as one command line, quoted where they need it (for messages).
fn shell_join(words: &[String]) -> String {
    words
        .iter()
        .map(|w| if !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:,+@%~".contains(c)) { w.clone() } else { format!("'{}'", w.replace('\'', "'\\''")) })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Run a pipe: programs, Python calls (given what came before as their last
/// argument) and, first, a value to feed in.
#[pyfunction]
#[pyo3(signature = (stages, mode="attach"))]
fn pipe(py: Python<'_>, stages: Vec<Bound<'_, PyAny>>, mode: &str) -> PyResult<Py<PyAny>> {
    // ("stmt": a pipe on a line of its own, which strict mode checks.)
    let unchecked = mode == "stmt";
    let mode = if unchecked { "attach" } else { mode };
    let mut ss = vec![];
    for s in stages {
        match s.extract::<PyRef<Stage>>() {
            Ok(st) => ss.push(Stage { kind: st.kind, words: st.words.clone(), redirs: st.redirs.clone(), obj: st.obj.as_ref().map(|o| o.clone_ref(py)) }),
            Err(_) => ss.push(Stage { kind: "value", words: vec![], redirs: vec![], obj: Some(s.unbind()) }),
        }
    }
    let line = ss.iter().map(|s| if s.kind == "cmd" { shell_join(&s.words) } else { "…".into() }).collect::<Vec<_>>().join(" | ");
    before_command(py, &line)?;
    let r = run_stages(py, ss, mode)?;
    if unchecked { strict_check(py, r, &line) } else { Ok(r) }
}

fn run_stages(py: Python<'_>, stages: Vec<Stage>, mode: &str) -> PyResult<Py<PyAny>> {
    let capture = mode == "capture";
    if mode == "bg" {
        if stages.iter().all(|s| s.kind == "cmd") {
            return run_procs(py, &stages, None, false, true);
        }
        // (A pipe with Python in it: in a thread.)
        let tessh = py.import("__tessh__")?;
        let objs: Vec<Py<PyAny>> = stages.into_iter().map(|s| Py::new(py, s).map(|x| x.into_any())).collect::<PyResult<_>>()?;
        let partial = py.import("functools")?.getattr("partial")?;
        let p = partial.call1((tessh.getattr("pipe")?, objs, "capture"))?;
        return crate::jobs::bg_call(py, p);
    }
    let mut data: Option<Py<PyAny>> = None;
    let mut result: Py<PyAny> = py.None();
    let mut i = 0;
    while i < stages.len() {
        let s = &stages[i];
        match s.kind {
            "value" => {
                let v = s.obj.as_ref().unwrap().clone_ref(py);
                data = Some(v.clone_ref(py));
                result = v;
                i += 1;
            }
            // (A function or a do block first, more after: what it prints goes
            // down the pipe, then what it gives back, as <(f) has it.)
            "call" if i == 0 && stages.len() > 1 => {
                let obj = s.obj.as_ref().unwrap().bind(py).clone();
                flush_python(py);
                let sys = py.import("sys")?;
                let saved = [sys.getattr("stdin")?.unbind(), sys.getattr("stdout")?.unbind(), sys.getattr("stderr")?.unbind()];
                let meaningful = |v: &Bound<'_, PyAny>| !v.is_none() && !is_attached_output(v);
                if !capture && stages[1..].iter().all(|s| s.kind == "cmd") {
                    use std::os::fd::{IntoRawFd, OwnedFd};
                    let (r, w) = std::io::pipe()?;
                    let children = spawn_chain(&stages[1..], Some(Stdio::from(r)), None)?;
                    let fd: OwnedFd = w.into();
                    let kw = PyDict::new(py);
                    kw.set_item("buffering", 1)?;
                    kw.set_item("errors", "surrogateescape")?;
                    let f = py.import("os")?.getattr("fdopen")?.call((fd.into_raw_fd(), "w"), Some(&kw))?;
                    PY_STREAMS.with(|p| p.borrow_mut().push(saved));
                    sys.setattr("stdout", &f)?;
                    let res = obj.call1((py.None(),));
                    let base = PY_STREAMS.with(|p| p.borrow_mut().pop()).unwrap();
                    let res = match res {
                        Ok(v) => {
                            if meaningful(&v) {
                                if let Ok(b) = feed_bytes(py, &v) {
                                    let _ = f.call_method1("write", (String::from_utf8_lossy(&b).to_string(),));
                                }
                            }
                            Ok(())
                        }
                        Err(e) if e.is_instance_of::<pyo3::exceptions::PyBrokenPipeError>(py) => Ok(()),
                        Err(e) => Err(e),
                    };
                    let _ = f.call_method0("close");
                    sys.setattr("stdout", base[1].bind(py))?;
                    let code = wait_all(py, children)?;
                    res?;
                    set_status(code);
                    return output(py, "", code, true);
                }
                let buf = py.import("io")?.getattr("StringIO")?.call0()?;
                PY_STREAMS.with(|p| p.borrow_mut().push(saved));
                sys.setattr("stdout", &buf)?;
                let res = obj.call1((py.None(),));
                let base = PY_STREAMS.with(|p| p.borrow_mut().pop()).unwrap();
                sys.setattr("stdout", base[1].bind(py))?;
                let v = res?;
                let mut text: String = buf.call_method0("getvalue")?.extract()?;
                let d: Py<PyAny> = if text.is_empty() {
                    v.unbind()
                } else {
                    if meaningful(&v) {
                        text.push_str(&String::from_utf8_lossy(&feed_bytes(py, &v)?));
                    }
                    PyString::new(py, &text).into_any().unbind()
                };
                data = Some(d.clone_ref(py));
                result = d;
                i += 1;
            }
            "call" => {
                let arg = data.take().unwrap_or_else(|| py.None());
                let obj = s.obj.as_ref().unwrap().bind(py);
                // (A builtin last in the pipe: its output shown, not kept.)
                let f = match obj.getattr("_tessh_last") {
                    Ok(l) if i + 1 == stages.len() => l,
                    _ => obj.clone(),
                };
                let v = f.call1((arg,))?.unbind();
                data = Some(v.clone_ref(py));
                // (A builtin's status is its own.)
                let code = if f.is(obj) && !obj.hasattr("_tessh_last")? { 0 } else { v.bind(py).getattr("code").ok().and_then(|c| c.extract::<i32>().ok()).unwrap_or(0) };
                result = v;
                set_status(code);
                i += 1;
            }
            _ => {
                let mut j = i;
                while j < stages.len() && stages[j].kind == "cmd" {
                    j += 1;
                }
                let last = j == stages.len();
                let r = run_procs(py, &stages[i..j], data.take(), capture || !last, false)?;
                data = Some(r.clone_ref(py));
                result = r;
                i = j;
            }
        }
    }
    Ok(result)
}

fn feed_bytes(py: Python<'_>, data: &Bound<'_, PyAny>) -> PyResult<Vec<u8>> {
    if let Ok(b) = data.cast::<PyBytes>() {
        return Ok(b.as_bytes().to_vec());
    }
    if let Ok(s) = data.cast::<PyString>() {
        return Ok(s.to_string().into_bytes());
    }
    if data.is_none() {
        return Ok(vec![]);
    }
    match data.try_iter() {
        Ok(it) => {
            let mut out = vec![];
            for x in it {
                out.extend(word(&x?)?.into_bytes());
                out.push(b'\n');
            }
            let _ = py;
            Ok(out)
        }
        Err(_) => Ok(data.str()?.to_string().into_bytes()),
    }
}

fn flush_python(py: Python<'_>) {
    if let Ok(sys) = py.import("sys") {
        for s in ["stdout", "stderr"] {
            if let Ok(f) = sys.getattr(s) {
                let _ = f.call_method0("flush");
            }
        }
    }
}

pub(crate) fn tty_ok() -> bool {
    INTERACTIVE.load(Ordering::SeqCst) && unsafe { libc::isatty(0) == 1 && libc::tcgetpgrp(0) == libc::getpgrp() }
}

enum Out {
    Inherit,
    Pipe(std::io::PipeWriter),
    File(File),
}

/// What a redirection does, for which file descriptor.
#[derive(Clone, Copy, PartialEq, Debug)]
enum RKind {
    Out,
    Append,
    In,
    ReadWrite,
    Both,
    BothAppend,
    /// n>&m, n<&m: n becomes a copy of m.
    Dup(i32),
    Close,
    /// <<<word, <<EOF: the text on its input.
    Here,
}

/// `2>>`, `3<`, `>&-`, `<<<`, `&>` …: (fd, what), by bash's rules.
fn parse_redir(op: &str) -> Option<(i32, RKind)> {
    match op {
        "&>" => return Some((1, RKind::Both)),
        "&>>" => return Some((1, RKind::BothAppend)),
        "&>&1" => return Some((2, RKind::Dup(1))),
        ">&" => return Some((1, RKind::Both)),
        _ => {}
    }
    let d = op.bytes().take_while(|b| b.is_ascii_digit()).count();
    let fd: Option<i32> = if d > 0 { op[..d].parse().ok() } else { None };
    let r = &op[d..];
    let (dflt, k) = match r {
        ">" | ">|" => (1, RKind::Out),
        ">>" => (1, RKind::Append),
        "<" => (0, RKind::In),
        "<>" => (0, RKind::ReadWrite),
        "<<<" | "<<" => (0, RKind::Here),
        _ => {
            let (dflt, m) = if let Some(m) = r.strip_prefix(">&") { (1, m) } else { (0, r.strip_prefix("<&")?) };
            (dflt, if m == "-" { RKind::Close } else { RKind::Dup(m.parse().ok()?) })
        }
    };
    Some((fd.unwrap_or(dflt), k))
}

/// `set -C` (noclobber): `>` and `&>` won't overwrite a file that's there
/// (`>|` does).
pub static NOCLOBBER: AtomicBool = AtomicBool::new(false);

fn clobber_check(op: &str, target: &Option<String>) -> PyResult<()> {
    if !NOCLOBBER.load(Ordering::SeqCst) || op.ends_with(">|") || op.ends_with(">>") {
        return Ok(());
    }
    if let Some(t) = target {
        if std::fs::metadata(t).is_ok_and(|m| m.is_file()) {
            return Err(PyOSError::new_err(format!("{t}: cannot overwrite existing file (set -C; >| does)")));
        }
    }
    Ok(())
}

/// A here-string's or heredoc's text: <<<word gets a newline, a heredoc
/// loses the one the reader put first.
fn here_text(op: &str, t: &Option<String>) -> String {
    let t = t.clone().unwrap_or_default();
    if op.ends_with("<<<") { t + "\n" } else { t.strip_prefix('\n').map(str::to_string).unwrap_or(t) }
}

/// A pipe whose read end gives `data` (written by a thread of its own).
fn data_pipe(data: Vec<u8>) -> PyResult<std::io::PipeReader> {
    let (r, mut w) = std::io::pipe()?;
    std::thread::spawn(move || {
        let _ = w.write_all(&data);
    });
    Ok(r)
}

/// The redirections of a program, done in the child in order, as bash
/// does them (so `>f 2>&1` and `2>&1 >f` differ): files opened here, then
/// dup2'd there over the descriptor each names. Kept open till it's run.
fn child_redirs(command: &mut Command, redirs: &[(String, Option<String>)]) -> PyResult<Vec<std::os::fd::OwnedFd>> {
    use std::os::fd::{AsRawFd, OwnedFd};
    let mut keep: Vec<OwnedFd> = vec![];
    // (src: a descriptor of ours, or -1 for the child's own m; dst; close?)
    let mut acts: Vec<(i32, i32, i32)> = vec![];
    for (op, target) in redirs {
        let Some((fd, k)) = parse_redir(op) else { return Err(PyValueError::new_err(format!("unknown redirection {op}"))) };
        let ours = |f: OwnedFd, keep: &mut Vec<OwnedFd>| {
            let raw = f.as_raw_fd();
            keep.push(f);
            raw
        };
        match k {
            RKind::Out | RKind::Append | RKind::In | RKind::ReadWrite => {
                if k == RKind::Out {
                    clobber_check(op, target)?;
                }
                let f = open_redir(match k { RKind::Out => ">", RKind::Append => ">>", RKind::In => "<", _ => "<>" }, target)?;
                acts.push((ours(f.into(), &mut keep), fd, 0));
            }
            RKind::Both | RKind::BothAppend => {
                if k == RKind::Both {
                    clobber_check(op, target)?;
                }
                let raw = ours(open_redir(if k == RKind::Both { ">" } else { ">>" }, target)?.into(), &mut keep);
                acts.push((raw, 1, 0));
                acts.push((raw, 2, 0));
            }
            RKind::Here => {
                let r = data_pipe(here_text(op, target).into_bytes())?;
                acts.push((ours(r.into(), &mut keep), fd, 0));
            }
            RKind::Dup(m) => acts.push((-1, fd, m)),
            RKind::Close => acts.push((-2, fd, 0)),
        }
    }
    if acts.is_empty() {
        return Ok(keep);
    }
    unsafe {
        command.pre_exec(move || {
            // (Ours first moved out of the way, above any it'll be put on.)
            for a in acts.iter_mut() {
                if a.0 >= 0 {
                    let h = libc::fcntl(a.0, libc::F_DUPFD_CLOEXEC, 100);
                    if h < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    a.0 = h;
                }
            }
            for &(src, dst, m) in acts.iter() {
                let r = match src {
                    -2 => {
                        libc::close(dst);
                        0
                    }
                    -1 if m == dst => 0,
                    -1 => libc::dup2(m, dst),
                    s => libc::dup2(s, dst),
                };
                if r < 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    Ok(keep)
}

/// `exec` with redirections: tessh's own descriptors changed, for good.
fn exec_redirs(py: Python<'_>, redirs: &[(String, Option<String>)]) -> PyResult<()> {
    use std::os::fd::{AsRawFd, OwnedFd};
    flush_python(py);
    for (op, target) in redirs {
        let Some((fd, k)) = parse_redir(op) else { return Err(PyValueError::new_err(format!("exec: unknown redirection {op}"))) };
        let put = |src: i32, dst: i32| -> PyResult<()> {
            if src != dst && unsafe { libc::dup2(src, dst) } < 0 {
                return Err(PyOSError::new_err(format!("exec: {op}: {}", std::io::Error::last_os_error())));
            }
            Ok(())
        };
        match k {
            RKind::Out | RKind::Append | RKind::In | RKind::ReadWrite => {
                if k == RKind::Out {
                    clobber_check(op, target)?;
                }
                let f: OwnedFd = open_redir(match k { RKind::Out => ">", RKind::Append => ">>", RKind::In => "<", _ => "<>" }, target)?.into();
                put(f.as_raw_fd(), fd)?;
            }
            RKind::Both | RKind::BothAppend => {
                if k == RKind::Both {
                    clobber_check(op, target)?;
                }
                let f: OwnedFd = open_redir(if k == RKind::Both { ">" } else { ">>" }, target)?.into();
                put(f.as_raw_fd(), 1)?;
                put(f.as_raw_fd(), 2)?;
            }
            RKind::Here => {
                let r: OwnedFd = data_pipe(here_text(op, target).into_bytes())?.into();
                put(r.as_raw_fd(), fd)?;
            }
            RKind::Dup(m) => put(m, fd)?,
            RKind::Close => unsafe {
                libc::close(fd);
            },
        }
    }
    Ok(())
}

/// A program redirected to or from a named pipe: run through /bin/sh, which
/// opens it, so tessh doesn't wait there for the other end (`cat <fifo &`
/// goes on at once). Rust's spawn waits for the program to start, so the
/// open can't be the child's own before exec. None: no named pipe (or a
/// redirection sh can't do: a here-string, a descriptor above 9).
fn fifo_trampoline(words: &[String], redirs: &[(String, Option<String>)]) -> Option<Vec<String>> {
    use std::os::unix::fs::FileTypeExt;
    let fifo = |t: &str| std::fs::metadata(t).is_ok_and(|m| m.file_type().is_fifo());
    if !redirs.iter().any(|(_, t)| t.as_deref().is_some_and(fifo)) {
        return None;
    }
    let mut parts = vec![];
    let mut paths = vec![];
    for (op, target) in redirs {
        let (fd, k) = parse_redir(op)?;
        if !(0..=9).contains(&fd) {
            return None;
        }
        let mut path = |paths: &mut Vec<String>| -> Option<String> {
            paths.push(target.clone()?);
            Some(format!("\"${{{}}}\"", paths.len()))
        };
        parts.push(match k {
            RKind::Out => format!("{fd}>{}", path(&mut paths)?),
            RKind::Append => format!("{fd}>>{}", path(&mut paths)?),
            RKind::In => format!("{fd}<{}", path(&mut paths)?),
            RKind::ReadWrite => format!("{fd}<>{}", path(&mut paths)?),
            RKind::Both => format!(">{} 2>&1", path(&mut paths)?),
            RKind::BothAppend => format!(">>{} 2>&1", path(&mut paths)?),
            RKind::Dup(m) if (0..=9).contains(&m) => format!("{fd}>&{m}"),
            RKind::Close => format!("{fd}>&-"),
            _ => return None,
        });
    }
    let script = format!("exec {}; shift {}; exec \"$@\"", parts.join(" "), paths.len());
    let mut v = vec!["/bin/sh".to_string(), "-c".into(), script, "sh".into()];
    v.extend(paths);
    v.extend(words.iter().cloned());
    Some(v)
}

fn open_redir(op: &str, target: &Option<String>) -> PyResult<File> {
    let t = target.clone().ok_or_else(|| PyValueError::new_err(format!("{op} needs a file")))?;
    let r = if op == "<" {
        File::open(&t)
    } else if op == "<>" {
        OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&t)
    } else if op.ends_with(">>") {
        OpenOptions::new().create(true).append(true).open(&t)
    } else {
        File::create(&t)
    };
    r.map_err(|e| PyOSError::new_err(format!("{t}: {e}")))
}

fn to_stdio(o: &Out) -> PyResult<Stdio> {
    Ok(match o {
        Out::Inherit => Stdio::inherit(),
        Out::Pipe(w) => Stdio::from(w.try_clone()?),
        Out::File(f) => Stdio::from(f.try_clone()?),
    })
}

/// A word for a POSIX shell (and fish): quoted unless plain.
fn sh_quote(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:@%+,".contains(c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Resolve missing interactive programs before constructing the child, so the
/// normal pipe, redirection, process-substitution and job-control paths apply.
///
/// The lookup and picker are built in (nix-command-not-found's library): no
/// external handler program on PATH is needed. `TESSH_COMMAND_NOT_FOUND=0`
/// turns it off.
fn command_not_found_words(words: &[String], enabled: bool) -> Vec<String> {
    if !enabled || words.is_empty() || words[0].contains('/') || which(&words[0]).is_some() {
        return words.to_vec();
    }
    // An existing but non-executable PATH entry is permission denied (126),
    // rather than a missing command. Missing script interpreters likewise
    // stay with the ordinary spawn error because `which` found the script.
    if std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|d| d.join(&words[0]).exists())) {
        return words.to_vec();
    }
    if std::env::var("TESSH_COMMAND_NOT_FOUND").as_deref() == Ok("0") {
        return words.to_vec();
    }
    #[cfg(unix)]
    {
        // On benOS (or when `ben` is on PATH), consult `ben locate --json <cmd>`:
        // - If ben-index has a native recipe or /ben/store hit, auto-run via `ben locate --run`.
        // - If only nix-index matched and we're on pure benOS (no `nix` on PATH) or
        //   BEN_AUTO_INSTALL=1, auto-fetch from the Nix binary cache into /ben/store and run.
        // - Otherwise fall through to the interactive nix-command-not-found picker.
        if let Some(ben_bin) = which("ben") {
            if let Ok(out) = std::process::Command::new(&ben_bin)
                .args(["locate", "--json", &words[0]])
                .output()
            {
                if out.status.success() {
                    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                        let has_ben = val
                            .get("ben_providers")
                            .and_then(|v| v.as_array())
                            .is_some_and(|a| !a.is_empty());
                        let has_nix = val
                            .get("nix_providers")
                            .and_then(|v| v.as_array())
                            .is_some_and(|a| !a.is_empty());
                        let auto_nix = has_nix
                            && (which("nix").is_none()
                                || std::env::var("BEN_AUTO_INSTALL").as_deref() == Ok("1"));
                        if has_ben || auto_nix {
                            let mut argv = vec![
                                ben_bin,
                                "locate".into(),
                                "--run".into(),
                                words[0].clone(),
                                "--".into(),
                            ];
                            argv.extend(words[1..].iter().cloned());
                            return argv;
                        }
                    }
                }
            }
        }
        let args: Vec<std::ffi::OsString> = words[1..].iter().map(std::ffi::OsString::from).collect();
        let resolved = match nix_command_not_found::resolve(&words[0], &args) {
            Ok(nix_command_not_found::Outcome::Run(argv)) => argv.into_iter().map(|s| s.to_string_lossy().into_owned()).collect(),
            // (Esc in the picker: nothing runs, status 130, as for Ctrl-C.)
            Ok(nix_command_not_found::Outcome::Cancelled) => vec!["/bin/sh".into(), "-c".into(), "exit 130".into()],
            // (Not in the index, or no terminal: the ordinary not-found error.)
            _ => words.to_vec(),
        };
        resolved
    }
    #[cfg(not(unix))]
    words.to_vec()
}

/// Run a chain of programs connected by pipes.
fn run_procs(py: Python<'_>, cmds: &[Stage], data: Option<Py<PyAny>>, capture: bool, bg: bool) -> PyResult<Py<PyAny>> {
    flush_python(py);
    // (At the terminal: a file that isn't a program, typed alone, is shown
    // (the viewer, or its own app); cat colors files and draws pictures.)
    if !capture && !bg && data.is_none() && cmds.len() == 1 && cmds[0].redirs.is_empty() && !PASS_THROUGH.load(Ordering::SeqCst) && PROCSUBS.with(|p| p.borrow().is_empty()) && unsafe { libc::isatty(1) == 1 && libc::isatty(0) == 1 } && py_redirected(py, 1).is_none() {
        let words = cmds[0].words.clone();
        let interactive = INTERACTIVE.load(Ordering::SeqCst);
        if let Some(code) = py.detach(|| crate::viewer::intercept(&words, interactive)) {
            set_status(code);
            return output(py, "", code, true);
        }
    }
    if let Some(hook) = EXEC_HOOK.get() {
        hook(exec_record(cmds));
    }
    let handled_words: Vec<_> = cmds.iter().map(|c| command_not_found_words(
        &c.words, !bg && (INTERACTIVE.load(Ordering::SeqCst) || TTY_HOOK.get().is_some())
    )).collect();
    // (No terminal here: programs whose output is shown run in the one there
    // is, so whichever is a terminal app gets it.)
    if let Some(hook) = TTY_HOOK.get() {
        // (Not with <(…) or >(…) open: their /dev/fd paths are ours, not the terminal's.)
        if !capture && !bg && data.is_none() && cmds.iter().all(|c| c.redirs.is_empty()) && PROCSUBS.with(|p| p.borrow().is_empty()) && PY_STREAMS.with(|s| s.borrow().is_empty()) {
            // (Variables set or unset here since: given to each program.)
            let mut envs: Vec<String> = vec![];
            if let Some(base) = HOOK_ENV.get() {
                let now: std::collections::HashMap<String, String> = std::env::vars().collect();
                let mut set: Vec<_> = now.iter().filter(|(k, v)| base.get(*k) != Some(*v)).collect();
                set.sort();
                for k in base.keys().filter(|k| !now.contains_key(*k)) {
                    envs.push(format!("-u {}", sh_quote(k)));
                }
                for (k, v) in set {
                    envs.push(sh_quote(&format!("{k}={v}")));
                }
            }
            let pre = if envs.is_empty() { String::new() } else { format!("env {} ", envs.join(" ")) };
            let line = handled_words.iter().map(|words| pre.clone() + &words.iter().map(|w| sh_quote(w)).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(" | ");
            let cwd = std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            if let Some(code) = hook(py, &line, &cwd)? {
                set_status(code);
                return output(py, "", code, true);
            }
        }
    }
    // (Run by a Python call whose output, errors or input were redirected:
    // the program's go there too, as in a bash function. Output passes
    // through Python's stream; errors go to its file; input comes from it.)
    let (py_out, py_err, py_in) = if bg { (None, None, None) } else { (py_redirected(py, 1), py_redirected(py, 2), py_redirected(py, 0)) };
    let pass = (PASS_THROUGH.load(Ordering::SeqCst) || py_out.is_some()) && !capture && !bg;
    let capture = capture || pass;
    let job_control = tty_ok() && !capture;
    let mut in_fd: Option<std::os::fd::OwnedFd> = None;
    let feed = match &data {
        Some(d) => Some(feed_bytes(py, d.bind(py))?),
        None => match &py_in {
            Some(i) => match stream_fd(i) {
                Some(fd) => {
                    in_fd = Some(fd);
                    None
                }
                None => Some(feed_bytes(py, &i.call_method0("read")?)?),
            },
            None => None,
        },
    };
    let err_fd = py_err.as_ref().and_then(stream_fd);
    let mut children: Vec<Child> = vec![];
    let mut pgid: i32 = 0;
    let mut prev_reader: Option<std::io::PipeReader> = None;
    let mut cap_reader: Option<std::io::PipeReader> = None;
    let mut first_stdin: Option<std::process::ChildStdin> = None;
    for (k, c) in cmds.iter().enumerate() {
        let last = k + 1 == cmds.len();
        let tramp = fifo_trampoline(&handled_words[k], &c.redirs);
        let (words, no_redirs): (&[String], &[(String, Option<String>)]) = match &tramp {
            Some(t) => (t, &[]),
            None => (&handled_words[k], &c.redirs),
        };
        let mut command = Command::new(&words[0]);
        command.args(&words[1..]);
        // stdin
        let mut stdin: Option<Stdio> = None;
        if let Some(r) = prev_reader.take() {
            stdin = Some(Stdio::from(r));
        } else if k == 0 && feed.is_some() {
            stdin = Some(Stdio::piped());
        } else if let (0, Some(fd)) = (k, in_fd.take()) {
            stdin = Some(Stdio::from(fd));
        }
        // stdout
        let mut out = Out::Inherit;
        let mut reader = None;
        if !last || capture {
            let (r, w) = std::io::pipe()?;
            reader = Some(r);
            out = Out::Pipe(w);
        }
        if let Some(s) = stdin {
            command.stdin(s);
        }
        command.stdout(to_stdio(&out)?);
        // (The kernel: stderr through Python's too, after the run.)
        match err_fd.as_ref().and_then(|f| f.try_clone().ok()) {
            Some(f) => command.stderr(Stdio::from(f)),
            None => command.stderr(Stdio::inherit()),
        };
        // (A redirection that can't be made, a file not there or set -C's
        // refusal, fails the command, status 1, as bash's does.)
        let _keep = match child_redirs(&mut command, no_redirs) {
            Ok(k) => k,
            Err(e) => {
                for ch in children.iter_mut() {
                    let _ = ch.kill();
                    let _ = ch.wait();
                }
                let msg = format!("tessh: {}\n", e.value(py));
                let err = py.import("sys")?.getattr("stderr")?;
                err.call_method1("write", (msg,))?;
                let _ = err.call_method0("flush");
                set_status(1);
                return output(py, "", 1, !capture);
            }
        };
        if job_control || bg {
            command.process_group(pgid);
        }
        // (What tessh ignores, Ctrl+Z, Ctrl+C at the prompt, SIGPIPE, the
        // program mustn't: ignored signals carry across exec.)
        unsafe {
            command.pre_exec(|| {
                for s in [libc::SIGTSTP, libc::SIGTTOU, libc::SIGTTIN, libc::SIGINT, libc::SIGQUIT, libc::SIGPIPE, libc::SIGXFSZ] {
                    libc::signal(s, libc::SIG_DFL);
                }
                Ok(())
            });
        }
        drop(out);
        match command.spawn() {
            Ok(mut ch) => {
                if pgid == 0 && (job_control || bg) {
                    pgid = ch.id() as i32;
                }
                if k == 0 {
                    first_stdin = ch.stdin.take();
                }
                children.push(ch);
            }
            Err(e) => {
                for ch in children.iter_mut() {
                    let _ = ch.kill();
                }
                let (code, what) = match e.kind() {
                    std::io::ErrorKind::NotFound => (127, "command not found"),
                    std::io::ErrorKind::PermissionDenied => (126, "permission denied"),
                    _ => (126, "can't run"),
                };
                // (Where the command's errors were to go: 2>f, 2>>f, &>f, 2>&-.)
                let mut to: Option<(String, bool)> = None;
                let mut closed = false;
                for (op, target) in &c.redirs {
                    match parse_redir(op) {
                        Some((2, RKind::Out)) | Some((_, RKind::Both)) => (to, closed) = (target.clone().map(|t| (t, false)), false),
                        Some((2, RKind::Append)) | Some((_, RKind::BothAppend)) => (to, closed) = (target.clone().map(|t| (t, true)), false),
                        Some((2, RKind::Close)) => closed = true,
                        _ => {}
                    }
                }
                let msg = format!("tessh: {what}: {}\n", c.words[0]);
                match to {
                    _ if closed => {}
                    Some((f, append)) => {
                        let _ = std::fs::OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(&f).and_then(|mut fl| fl.write_all(msg.as_bytes()));
                    }
                    None => eprint!("{msg}"),
                }
                set_status(code);
                return output(py, "", code, !capture);
            }
        }
        // (The parent's copies of the pipe's write end must close.)
        drop(command);
        if last && capture {
            cap_reader = reader;
        } else {
            prev_reader = reader;
        }
    }
    if let (Some(bytes), Some(mut w)) = (feed, first_stdin.take()) {
        std::thread::spawn(move || {
            let _ = w.write_all(&bytes);
        });
    }
    if bg {
        let words = cmds[0].words.join(" ");
        let (job, n) = crate::jobs::add_job(children, pgid, words.clone(), false, None);
        if INTERACTIVE.load(Ordering::SeqCst) {
            eprintln!("[{n}] {pgid}");
        }
        return crate::jobs::job_ref(py, job);
    }
    if let Some(mut r) = cap_reader {
        let reader = std::thread::spawn(move || {
            let mut buf = vec![];
            let _ = r.read_to_end(&mut buf);
            buf
        });
        let code = wait_all(py, children)?;
        let buf = py.detach(|| reader.join().unwrap_or_default());
        set_status(code);
        let mut text = decode(py, &buf)?;
        if pass {
            let sys = py.import("sys")?;
            sys.getattr("stdout")?.call_method1("write", (text.as_str(),))?;
            flush_python(py);
            return output(py, "", code, true);
        }
        if text.ends_with('\n') {
            text.pop();
        }
        return output(py, &text, code, false);
    }
    let code = if job_control {
        let words = cmds[0].words.join(" ");
        py.detach(|| crate::jobs::wait_foreground(children, pgid, words, None))
    } else {
        wait_all(py, children)?
    };
    set_status(code);
    py.check_signals()?;
    if code == 130 && job_control {
        return Err(pyo3::exceptions::PyKeyboardInterrupt::new_err(""));
    }
    output(py, "", code, true)
}

/// Wait for the programs, letting Ctrl+C (a KeyboardInterrupt) through: they
/// get SIGINT, then SIGKILL if they linger.
// ---- process substitution: <(cmd) and >(cmd) ----------------------------------------

/// One open: our end of its pipe (its /dev/fd path), and what runs it.
struct ProcSub {
    fd: Option<std::os::fd::OwnedFd>,
    children: Vec<Child>,
    thread: Option<std::thread::JoinHandle<()>>,
}

thread_local! {
    /// This thread's open ones, oldest first: the command they're for
    /// closes and waits for those made since its mark (ps_done).
    static PROCSUBS: std::cell::RefCell<Vec<ProcSub>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[pyfunction]
fn ps_mark() -> usize {
    PROCSUBS.with(|p| p.borrow().len())
}

/// The command's done: its <(…)/>(…) closed, then waited for (a >(…)'s
/// program finishes what it was given first).
#[pyfunction]
fn ps_done(py: Python<'_>, mark: usize, value: Py<PyAny>) -> PyResult<Py<PyAny>> {
    let mut subs = PROCSUBS.with(|p| {
        let mut p = p.borrow_mut();
        let at = mark.min(p.len());
        p.split_off(at)
    });
    for s in subs.iter_mut() {
        s.fd = None;
    }
    py.detach(|| {
        for s in subs.iter_mut() {
            for ch in s.children.iter_mut() {
                let _ = ch.wait();
            }
            if let Some(t) = s.thread.take() {
                let _ = t.join();
            }
        }
    });
    Ok(value)
}

/// Programs piped one into the next, the first's input and the last's
/// output given (or the terminal's): not waited for.
fn spawn_chain(cmds: &[Stage], mut first_in: Option<Stdio>, mut last_out: Option<Stdio>) -> PyResult<Vec<Child>> {
    let mut children: Vec<Child> = vec![];
    let mut prev: Option<std::io::PipeReader> = None;
    for (k, c) in cmds.iter().enumerate() {
        let tramp = fifo_trampoline(&c.words, &c.redirs);
        let (words, no_redirs): (&[String], &[(String, Option<String>)]) = match &tramp {
            Some(t) => (t, &[]),
            None => (&c.words, &c.redirs),
        };
        let mut command = Command::new(&words[0]);
        command.args(&words[1..]);
        if let Some(r) = prev.take() {
            command.stdin(Stdio::from(r));
        } else if let Some(s) = first_in.take() {
            command.stdin(s);
        }
        if k + 1 < cmds.len() {
            let (r, w) = std::io::pipe()?;
            command.stdout(Stdio::from(w));
            prev = Some(r);
        } else if let Some(s) = last_out.take() {
            command.stdout(s);
        }
        let _keep = child_redirs(&mut command, no_redirs)?;
        unsafe {
            command.pre_exec(|| {
                for s in [libc::SIGTSTP, libc::SIGTTOU, libc::SIGTTIN, libc::SIGINT, libc::SIGQUIT, libc::SIGPIPE, libc::SIGXFSZ] {
                    libc::signal(s, libc::SIG_DFL);
                }
                Ok(())
            });
        }
        match command.spawn() {
            Ok(ch) => children.push(ch),
            Err(e) => {
                for ch in children.iter_mut() {
                    let _ = ch.kill();
                }
                return Err(PyOSError::new_err(format!("{}: {e}", c.words[0])));
            }
        }
    }
    Ok(children)
}

/// `<(cmd)`: a path (/dev/fd/N) that reads what cmd prints; `>(cmd)`: one
/// that cmd reads what's written to. Programs run alongside; a pipe with
/// Python in it is run first (<) or after, on what was written (>).
#[pyfunction]
fn procsub(py: Python<'_>, dir: &str, stages: Vec<Bound<'_, PyAny>>) -> PyResult<String> {
    use std::os::fd::{AsRawFd, OwnedFd};
    let mut ss = vec![];
    for s in stages {
        match s.extract::<PyRef<Stage>>() {
            Ok(st) => ss.push(Stage { kind: st.kind, words: st.words.clone(), redirs: st.redirs.clone(), obj: st.obj.as_ref().map(|o| o.clone_ref(py)) }),
            Err(_) => ss.push(Stage { kind: "value", words: vec![], redirs: vec![], obj: Some(s.unbind()) }),
        }
    }
    flush_python(py);
    let programs = ss.iter().all(|s| s.kind == "cmd");
    let (r, w) = std::io::pipe()?;
    let (ours, children, thread): (OwnedFd, Vec<Child>, Option<std::thread::JoinHandle<()>>) = if dir == "<" {
        if programs {
            (r.into(), spawn_chain(&ss, None, Some(Stdio::from(w)))?, None)
        } else {
            // (What it prints, then what it gives back, if anything.)
            let sys = py.import("sys")?;
            let saved = sys.getattr("stdout")?;
            let buf = py.import("io")?.getattr("StringIO")?.call0()?;
            sys.setattr("stdout", &buf)?;
            let out = run_stages(py, ss, "capture");
            sys.setattr("stdout", saved)?;
            let out = out?;
            let mut text: String = buf.call_method0("getvalue")?.extract()?;
            if !out.bind(py).is_none() {
                text.push_str(&feed_bytes(py, out.bind(py)).map(|b| String::from_utf8_lossy(&b).to_string())?);
            }
            let bytes = text.into_bytes();
            let mut w = w;
            (r.into(), vec![], Some(std::thread::spawn(move || {
                let _ = w.write_all(&bytes);
            })))
        }
    } else if programs {
        (w.into(), spawn_chain(&ss, Some(Stdio::from(r)), None)?, None)
    } else {
        let objs: Vec<Py<PyAny>> = ss.into_iter().map(|s| Py::new(py, s).map(|x| x.into_any())).collect::<PyResult<_>>()?;
        let mut r = r;
        (w.into(), vec![], Some(std::thread::spawn(move || {
            let mut buf = vec![];
            let _ = r.read_to_end(&mut buf);
            Python::attach(|py| {
                let text = PyString::new(py, &String::from_utf8_lossy(&buf)).into_any().unbind();
                let mut st = vec![Stage { kind: "value", words: vec![], redirs: vec![], obj: Some(text) }];
                for o in &objs {
                    if let Ok(s) = o.bind(py).extract::<PyRef<Stage>>() {
                        st.push(Stage { kind: s.kind, words: s.words.clone(), redirs: s.redirs.clone(), obj: s.obj.as_ref().map(|o| o.clone_ref(py)) });
                    }
                }
                if let Err(e) = run_stages(py, st, "attach") {
                    e.print(py);
                }
            });
        })))
    };
    // (Programs started from here on get it: no close-on-exec.)
    let raw = ours.as_raw_fd();
    unsafe {
        libc::fcntl(raw, libc::F_SETFD, 0);
    }
    PROCSUBS.with(|p| p.borrow_mut().push(ProcSub { fd: Some(ours), children, thread }));
    Ok(format!("/dev/fd/{raw}"))
}

fn wait_all(py: Python<'_>, mut children: Vec<Child>) -> PyResult<i32> {
    let mut code = 0;
    loop {
        let done = py.detach(|| {
            let mut all = true;
            for ch in children.iter_mut() {
                match ch.try_wait() {
                    Ok(Some(_)) => {}
                    Ok(None) => all = false,
                    Err(_) => {}
                }
            }
            if !all {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            all
        });
        if done {
            let codes: Vec<i32> = children.iter_mut().map(|ch| ch.wait().map(exit_code).unwrap_or(1)).collect();
            code = pipe_status(codes);
            return Ok(code);
        }
        if let Err(e) = py.check_signals() {
            for ch in children.iter() {
                unsafe { libc::kill(ch.id() as i32, libc::SIGINT) };
            }
            py.detach(|| {
                let start = std::time::Instant::now();
                while start.elapsed() < std::time::Duration::from_millis(500) {
                    if children.iter_mut().all(|c| matches!(c.try_wait(), Ok(Some(_)))) {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                for c in children.iter_mut() {
                    let _ = c.kill();
                    let _ = c.wait();
                }
            });
            set_status(130);
            return Err(e);
        }
    }
}

pub(crate) fn exit_code(s: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    match s.code() {
        Some(c) => c,
        None => 128 + s.signal().unwrap_or(0),
    }
}

#[pyfunction]
#[pyo3(name = "bg_call")]
fn py_bg_call(py: Python<'_>, thunk: Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    crate::jobs::bg_call(py, thunk)
}

// ---- redirections of Python calls ------------------------------------------------------

thread_local! {
    /// sys.stdout, stderr and stdin as they were before the first redirection
    /// of a Python call (`f >file`, `f <<<text`) still in force: programs
    /// the call runs use what took their place.
    static PY_STREAMS: std::cell::RefCell<Vec<[Py<PyAny>; 3]>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What a redirected Python call put in place of sys.`name` (0 stdin, 1
/// stdout, 2 stderr), for a program it runs; None when it's as it was.
fn py_redirected<'py>(py: Python<'py>, fd: usize) -> Option<Bound<'py, PyAny>> {
    let base = PY_STREAMS.with(|s| s.borrow().first().map(|b| b[fd].clone_ref(py)))?;
    let now = py.import("sys").ok()?.getattr(["stdin", "stdout", "stderr"][fd]).ok()?;
    (!now.is(base.bind(py)) && !now.is_none()).then_some(now)
}

/// A redirected stream's file descriptor, a copy of it, if it has one.
fn stream_fd(f: &Bound<'_, PyAny>) -> Option<std::os::fd::OwnedFd> {
    use std::os::fd::{BorrowedFd, AsFd};
    let n: i32 = f.call_method0("fileno").ok()?.extract().ok()?;
    if n < 0 {
        return None;
    }
    unsafe { BorrowedFd::borrow_raw(n) }.as_fd().try_clone_to_owned().ok()
}

struct RedirState {
    saved: [Py<PyAny>; 3],
    opened: Vec<Py<PyAny>>,
}

fn restore_redirs(py: Python<'_>, st: RedirState) -> PyResult<()> {
    let sys = py.import("sys")?;
    PY_STREAMS.with(|s| s.borrow_mut().pop());
    let _ = sys.getattr("stdout").and_then(|o| o.call_method0("flush"));
    let _ = sys.getattr("stderr").and_then(|o| o.call_method0("flush"));
    let [o, e, i] = st.saved;
    sys.setattr("stdout", o)?;
    sys.setattr("stderr", e)?;
    sys.setattr("stdin", i)?;
    for fl in st.opened {
        let _ = fl.bind(py).call_method0("close");
    }
    Ok(())
}

/// Python's streams redirected (what `f >file` and `do >file` do), until
/// restore_redirs; programs run meanwhile use what took their place.
fn apply_redirs(py: Python<'_>, redirs: &[(String, Option<String>)]) -> PyResult<RedirState> {
    let sys = py.import("sys")?;
    let saved = [sys.getattr("stdout")?.unbind(), sys.getattr("stderr")?.unbind(), sys.getattr("stdin")?.unbind()];
    PY_STREAMS.with(|s| s.borrow_mut().push([saved[2].clone_ref(py), saved[0].clone_ref(py), saved[1].clone_ref(py)]));
    let mut st = RedirState { saved, opened: vec![] };
    match apply_each(py, redirs, &mut st.opened) {
        Ok(()) => Ok(st),
        Err(e) => {
            restore_redirs(py, st)?;
            Err(e)
        }
    }
}

fn apply_each(py: Python<'_>, redirs: &[(String, Option<String>)], opened: &mut Vec<Py<PyAny>>) -> PyResult<()> {
    let sys = py.import("sys")?;
    let open = py.import("builtins")?.getattr("open")?;
    // (Python's own streams for 0, 1 and 2; more are only a program's.)
    let names = ["stdin", "stdout", "stderr"];
    for (op, target) in redirs {
        let Some((fd, k)) = parse_redir(op) else { return Err(PyValueError::new_err(format!("unknown redirection {op}"))) };
        let slot = |fd: i32| -> PyResult<&str> {
            names.get(fd as usize).copied().filter(|_| fd >= 0).ok_or_else(|| PyValueError::new_err(format!("{op}: only a program has file descriptor {fd}")))
        };
        let file = |mode: &str| -> PyResult<Bound<'_, PyAny>> {
            let t = target.clone().ok_or_else(|| PyValueError::new_err(format!("{op} needs a file")))?;
            open.call1((t, mode))
        };
        match k {
            RKind::Out | RKind::Append | RKind::In | RKind::ReadWrite => {
                if k == RKind::Out {
                    clobber_check(op, target)?;
                }
                let fl = file(match k { RKind::Out => "w", RKind::Append => "a", RKind::In => "r", _ => "r+" })?;
                sys.setattr(slot(fd)?, &fl)?;
                opened.push(fl.unbind());
            }
            RKind::Both | RKind::BothAppend => {
                if k == RKind::Both {
                    clobber_check(op, target)?;
                }
                let fl = file(if k == RKind::Both { "w" } else { "a" })?;
                sys.setattr("stdout", &fl)?;
                sys.setattr("stderr", &fl)?;
                opened.push(fl.unbind());
            }
            RKind::Here => {
                let io = py.import("io")?.getattr("StringIO")?.call1((here_text(op, target),))?;
                sys.setattr(slot(fd)?, &io)?;
            }
            RKind::Dup(m) => {
                let to = sys.getattr(slot(m)?)?;
                sys.setattr(slot(fd)?, to)?;
            }
            RKind::Close => {
                let fl = open.call1(("/dev/null", if fd == 0 { "r" } else { "w" }))?;
                sys.setattr(slot(fd)?, &fl)?;
                opened.push(fl.unbind());
            }
        }
    }
    Ok(())
}

fn with_redirs<'py, T>(py: Python<'py>, redirs: &[(String, Option<String>)], f: impl FnOnce() -> PyResult<T>) -> PyResult<T> {
    if redirs.is_empty() {
        return f();
    }
    let st = apply_redirs(py, redirs)?;
    let r = f();
    restore_redirs(py, st)?;
    r
}

/// `do >log` with a block: `with __tessh__.redirecting([…])`, the block's
/// output (its programs' too) redirected, its names still the caller's.
#[pyclass(module = "__tessh__", unsendable)]
pub struct Redirecting {
    redirs: Vec<(String, Option<String>)>,
    st: Option<RedirState>,
}

#[pymethods]
impl Redirecting {
    fn __enter__(&mut self, py: Python<'_>) -> PyResult<()> {
        flush_python(py);
        self.st = Some(apply_redirs(py, &self.redirs)?);
        Ok(())
    }
    fn __exit__(&mut self, py: Python<'_>, _t: Bound<'_, PyAny>, _v: Bound<'_, PyAny>, _tb: Bound<'_, PyAny>) -> PyResult<bool> {
        if let Some(st) = self.st.take() {
            restore_redirs(py, st)?;
        }
        Ok(false)
    }
}

#[pyfunction]
fn redirecting(redirs: Bound<'_, PyAny>) -> PyResult<Redirecting> {
    Ok(Redirecting { redirs: redirs_of(&redirs)?, st: None })
}

#[pyfunction]
fn redirect(py: Python<'_>, thunk: Bound<'_, PyAny>, redirs: Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let red = redirs_of(&redirs)?;
    with_redirs(py, &red, || thunk.call0()).map(|v| v.unbind())
}

// ---- the environment -------------------------------------------------------------------

/// $env: the environment, by attribute or by key.
#[pyclass(module = "__tessh__", name = "Env")]
pub struct Env;

#[pymethods]
impl Env {
    fn __getattr__(&self, k: &str) -> PyResult<Option<String>> {
        if k.starts_with("__") {
            return Err(pyo3::exceptions::PyAttributeError::new_err(k.to_string()));
        }
        Ok(std::env::var(k).ok())
    }
    fn __setattr__(&self, k: &str, v: Bound<'_, PyAny>) -> PyResult<()> {
        unsafe { std::env::set_var(k, word(&v)?) };
        sync_os_environ(v.py(), k)
    }
    fn __delattr__(&self, py: Python<'_>, k: &str) -> PyResult<()> {
        unsafe { std::env::remove_var(k) };
        sync_os_environ(py, k)
    }
    fn __getitem__(&self, k: &str) -> PyResult<String> {
        std::env::var(k).map_err(|_| pyo3::exceptions::PyKeyError::new_err(k.to_string()))
    }
    fn __setitem__(&self, k: &str, v: Bound<'_, PyAny>) -> PyResult<()> {
        self.__setattr__(k, v)
    }
    fn __delitem__(&self, py: Python<'_>, k: &str) -> PyResult<()> {
        self.__delattr__(py, k)
    }
    fn __contains__(&self, k: &str) -> bool {
        std::env::var_os(k).is_some()
    }
    fn __len__(&self) -> usize {
        std::env::vars_os().count()
    }
    fn __iter__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let keys: Vec<String> = std::env::vars_os().map(|(k, _)| k.to_string_lossy().to_string()).collect();
        Ok(PyList::new(py, keys)?.call_method0("__iter__")?.unbind())
    }
    #[pyo3(signature = (k, default=None))]
    fn get(&self, py: Python<'_>, k: &str, default: Option<Py<PyAny>>) -> Py<PyAny> {
        match std::env::var(k) {
            Ok(v) => PyString::new(py, &v).into_any().unbind(),
            Err(_) => default.unwrap_or_else(|| py.None()),
        }
    }
    fn items(&self) -> Vec<(String, String)> {
        std::env::vars_os().map(|(k, v)| (k.to_string_lossy().to_string(), v.to_string_lossy().to_string())).collect()
    }
    fn __repr__(&self) -> String {
        format!("<env: {} variables>", std::env::vars_os().count())
    }
}

/// Keep Python's os.environ (its own copy) in step with the process's.
fn sync_os_environ(py: Python<'_>, k: &str) -> PyResult<()> {
    let env = py.import("os")?.getattr("environ")?;
    let data = env.getattr("_data")?;
    let key = env.call_method1("encodekey", (k,))?;
    match std::env::var(k) {
        Ok(v) => data.set_item(key, env.call_method1("encodevalue", (v,))?)?,
        Err(_) => {
            let _ = data.del_item(key);
        }
    }
    Ok(())
}

pub fn setenv(py: Python<'_>, k: &str, v: Option<&str>) -> PyResult<()> {
    match v {
        Some(v) => py.import("os")?.getattr("environ")?.set_item(k, v)?,
        None => {
            let env = py.import("os")?.getattr("environ")?;
            if env.contains(k)? {
                env.del_item(k)?;
            }
        }
    }
    Ok(())
}

fn chdir(py: Python<'_>, d: &str) -> PyResult<()> {
    go(py, d, false).map(|_| ())
}

/// $PWD as bash sets it at start: kept while it names the folder tessh is
/// in, else that folder's path (a program that started tessh somewhere else
/// may have left its own).
pub fn sync_pwd(py: Python<'_>) -> PyResult<()> {
    let p = logical_pwd();
    if !p.is_empty() && std::env::var("PWD").ok().as_deref() != Some(p.as_str()) {
        setenv(py, "PWD", Some(&p))?;
    }
    Ok(())
}

/// The folder as the shell names it: $PWD while it's still where we are
/// (it keeps the symlinks you went through), else the real path.
fn logical_pwd() -> String {
    use std::os::unix::fs::MetadataExt;
    let real = std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    match std::env::var("PWD") {
        Ok(p) if p.starts_with('/') => {
            let same = |a: &str, b: &str| match (std::fs::metadata(a), std::fs::metadata(b)) {
                (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
                _ => false,
            };
            if same(&p, ".") { p } else { real }
        }
        _ => real,
    }
}

/// `a/./b/../c` as `a/c`, by the names alone (as cd -L reads them).
fn tidy_path(p: &str) -> String {
    let mut parts: Vec<&str> = vec![];
    for x in p.split('/') {
        match x {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            x => parts.push(x),
        }
    }
    format!("/{}", parts.join("/"))
}

/// Go to d: by the path as written (-L, the default, as bash does) or the
/// real one (-P, symlinks resolved). Sets $OLDPWD and $PWD; the new $PWD.
fn go(py: Python<'_>, d: &str, physical: bool) -> PyResult<String> {
    let old = logical_pwd();
    let fail = |e: std::io::Error| {
        let msg = e.to_string();
        let msg = msg.split(" (os error").next().unwrap_or(&msg).to_string();
        PyOSError::new_err(format!("cd: {d}: {msg}"))
    };
    let new = if physical {
        std::env::set_current_dir(d).map_err(fail)?;
        std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
    } else {
        let want = tidy_path(&if d.starts_with('/') { d.to_string() } else { format!("{old}/{d}") });
        // (Where the names don't lead anywhere, the path as the system reads it.)
        match std::env::set_current_dir(&want) {
            Ok(()) => want,
            Err(_) => {
                std::env::set_current_dir(d).map_err(fail)?;
                std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
            }
        }
    };
    *OLDPWD.lock().unwrap() = Some(old.clone());
    setenv(py, "OLDPWD", Some(&old))?;
    setenv(py, "PWD", Some(&new))?;
    Ok(new)
}

/// cd's target: d, or where $CDPATH finds it (and whether to say so).
fn cdpath(d: &str) -> (String, bool) {
    let rel = !(d.starts_with('/') || d == "." || d == ".." || d.starts_with("./") || d.starts_with("../"));
    if let (true, Ok(cp)) = (rel, std::env::var("CDPATH")) {
        for base in cp.split(':') {
            let cand = if base.is_empty() { format!("./{d}") } else { format!("{}/{d}", base.trim_end_matches('/')) };
            if std::path::Path::new(&cand).is_dir() {
                return (cand, !base.is_empty() && base != ".");
            }
        }
    }
    (d.to_string(), false)
}

/// The folder stack, as dirs shows it: the current folder, then the stack
/// from its top.
fn dir_list() -> Vec<String> {
    let mut v = vec![logical_pwd()];
    v.extend(DIRSTACK.lock().unwrap().iter().rev().cloned());
    v
}

fn set_dir_list(v: &[String]) {
    *DIRSTACK.lock().unwrap() = v.iter().skip(1).rev().cloned().collect();
}

/// +N (from the left, the current folder 0) or -N (from the right) as an index.
fn stack_index(cmd: &str, a: &str, len: usize) -> PyResult<Option<usize>> {
    let (sign, n) = a.split_at(1);
    if !(sign == "+" || sign == "-") || n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    let n: usize = n.parse().unwrap_or(usize::MAX);
    let i = if sign == "+" { Some(n).filter(|n| *n < len) } else { len.checked_sub(n + 1) };
    i.map(Some).ok_or_else(|| PyIndexError::new_err(format!("{cmd}: {a}: directory stack index out of range")))
}

fn b64d(s: &str) -> PyResult<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(s.trim_end_matches('=')).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// From Tessera: variables set and unset, and a folder (base64 JSON).
#[pyfunction]
fn apply_env(py: Python<'_>, b64: &str) -> PyResult<()> {
    let v: serde_json::Value = serde_json::from_slice(&b64d(b64)?).map_err(|e| PyValueError::new_err(e.to_string()))?;
    apply_json(py, &v)
}

pub fn apply_json(py: Python<'_>, v: &serde_json::Value) -> PyResult<()> {
    if let Some(set) = v["set"].as_object() {
        for (k, x) in set {
            setenv(py, k, x.as_str())?;
        }
    }
    if let Some(un) = v["unset"].as_array() {
        for k in un.iter().filter_map(|x| x.as_str()) {
            setenv(py, k, None)?;
        }
    }
    if let Some(d) = v["cd"].as_str().filter(|d| !d.is_empty()) {
        chdir(py, d)?;
    }
    Ok(())
}

/// For Tessera: the environment and folder, written to two files.
#[pyfunction]
fn dump_env(b64_env: &str, b64_pwd: &str) -> PyResult<()> {
    let e = String::from_utf8_lossy(&b64d(b64_env)?).to_string();
    let w = String::from_utf8_lossy(&b64d(b64_pwd)?).to_string();
    let mut out = Vec::new();
    for (k, v) in std::env::vars_os() {
        out.extend(k.as_encoded_bytes());
        out.push(b'=');
        out.extend(v.as_encoded_bytes());
        out.push(0);
    }
    std::fs::write(e, out)?;
    std::fs::write(w, std::env::current_dir()?.to_string_lossy().as_bytes())?;
    Ok(())
}

// ---- builtins ------------------------------------------------------------------------------

pub const COMMAND_BUILTINS: &[&str] = &[
    "cd", "pushd", "popd", "dirs", "export", "unset", "exit", "source", "which", "glob", "jobs", "fg", "bg", "need", "view", "strict", "nixpick",
    // (Job control and the login shell's: jobs.rs. The rest: shell.rs.)
    "wait", "disown", "kill", "suspend", "logout",
    "trap", "ulimit", "umask", "read", "history", "fc", "shift", "getopts", "times", "caller", "builtin", "enable",
    "readonly", "declare", "typeset", "local", "alias", "unalias", "shopt", "bind", "complete", "compgen", "select",
    "mapfile", "readarray", "time", "coproc", "compopt",
];

pub fn is_command_builtin(n: &str) -> bool {
    COMMAND_BUILTINS.contains(&n)
}

/// A shell builtin: a command function (its arguments are read as words).
#[pyclass(module = "__tessh__", name = "Builtin", frozen)]
pub struct Builtin {
    name: &'static str,
}

#[pymethods]
impl Builtin {
    /// Its usage, for help and the completion panel.
    #[getter]
    fn _tessh_usage(&self) -> &'static str {
        match self.name {
            "cd" => "cd [-L|-P [-e]] [--] [dir]\n\nGo to dir: home without one, the last folder for - (and says where), ~ and ~user for homes, and $CDPATH's folders for a name that isn't there. -L (the default) keeps the path as written, symlinks and all; -P goes by the real folders. The folder is this shell's, and every program it runs starts there.",
            "pushd" => "pushd [-n] [dir | +N | -N]\n\nGo to dir, keeping the folder you were in on the stack (dirs lists it, popd goes back). Alone, swap the top two; +N/-N turn the stack so its Nth folder (from the left or right of dirs) is on top. -n changes the stack only.",
            "popd" => "popd [-n] [+N | -N]\n\nBack to the folder on top of the stack (pushd put it there). +N/-N drop the Nth folder (from the left or right of dirs) instead; -n changes the stack only.",
            "dirs" => "dirs [-clpv] [+N | -N]\n\nThe folder stack, the current folder first. -c clears it, -l spells out ~, -p puts one folder a line, -v numbers them, +N/-N shows just that one.",
            "export" => "export NAME=value …\n\nSet environment variables for this shell and every program it runs. export NAME alone exports the tessh variable $NAME's value.",
            "unset" => "unset NAME …\n\nRemove environment variables.",
            "exit" => "exit [status]\n\nEnd tessh (a script, or the REPL) with status: without one, the last command's ($?). At the prompt, with jobs still running or stopped, it says so and stays; exit again ends them (they get SIGHUP) and leaves.",
            "source" => "source file [arg …]\n\nRun a tessh file here: its names and folder changes stay in this shell. With args, $argv is [file arg …] while it runs.",
            "which" => "which name …\n\nWhere each program is on PATH (name: path, or name: not found); its value is the first path found.",
            "glob" => "glob pattern …\n\nThe paths matching the patterns (*, ?, […], **), sorted, as a list of Paths ($p.name, $p.is_dir, …). Quoted patterns ('*') match too; one matching nothing adds nothing.",
            "jobs" => "jobs [-lprs] [%job …]\n\nThe background jobs (commands run with a trailing &, programs stopped with Ctrl+Z): [n] running, stopped, done or exit N, then the command. + marks the current job (%+, what fg and bg take without one) and - the one before (%-). -l adds the process IDs, -p prints only them, -r lists only running jobs, -s only stopped ones.",
            "fg" => "fg [%job]\n\nBring a job to the foreground (the current one without a job: the latest stopped or sent to the background) and wait for it. A job is %n (or n), %%, %+, %- (the one before), %name (its command starts with name) or %?text (its command has text in it).",
            "bg" => "bg [%job …]\n\nLet a stopped job (the current one without a job) run on in the background. Jobs are named as for fg.",
            "view" => crate::viewer::USAGE,
            "strict" => "strict [on | off]\n\nStrict mode, bash's set -e: a program or pipe that fails on a line of its own raises CommandFailed (status, stderr, command), so the script stops with \"Unhandled error\" unless a try catches it. On without an argument; strict off ends it. set -e / set +e and tessh -e say the same. A failure something checks (||, &&, if, r = (cmd)) doesn't raise.",
            "nixpick" => "nixpick COMMAND [ARG …]\nnixpick --forget COMMAND\n\nA command that isn't installed runs from the package you picked for it (nix-index), without asking. nixpick opens the package menu for it again: the new pick runs and is remembered. --forget forgets the pick, so the menu shows next time.",
            "need" => "need package \"package>=version\" …\n\nPyPI packages this script, cell or REPL uses: uv installs them once into a cache, and they import from the next line. Quote a version range, so its > isn't a redirection.",
            n => crate::shell::usage(n).unwrap_or("A tessh builtin."),
        }
    }

    #[getter]
    fn _tessh_command(&self) -> bool {
        true
    }

    #[getter]
    fn _tessh_wants_ns(&self) -> PyResult<bool> {
        if self.name == "export" || self.name == "source" || crate::shell::wants_ns(self.name) {
            Ok(true)
        } else {
            Err(pyo3::exceptions::PyAttributeError::new_err("_tessh_wants_ns"))
        }
    }

    #[pyo3(signature = (*args, _ns=None))]
    fn __call__(&self, py: Python<'_>, args: Vec<Bound<'_, PyAny>>, _ns: Option<Bound<'_, PyDict>>) -> PyResult<Py<PyAny>> {
        // (One that's done its work is a success, exit status 0, as in bash:
        // so `cd dir || exit 1` and `cd dir && make` go on as they should.)
        let v = self.run(py, args, _ns)?;
        if v.is_none(py) && self.name != "glob" {
            set_status(0);
            return output(py, "", 0, true);
        }
        Ok(v)
    }
}

impl Builtin {
    fn run(&self, py: Python<'_>, args: Vec<Bound<'_, PyAny>>, _ns: Option<Bound<'_, PyDict>>) -> PyResult<Py<PyAny>> {
        let words: Vec<String> = args.iter().map(word).collect::<PyResult<_>>()?;
        let none = py.None();
        match self.name {
            // view file…: shown full screen (the file viewer).
            "view" => {
                let code = py.detach(|| crate::viewer::view_builtin(&words));
                set_status(code);
                if code != 0 {
                    return output(py, "", code, true);
                }
                Ok(none)
            }
            // nixpick cmd [args] / --forget cmd: the command-not-found menu
            // again for cmd, or its remembered package forgotten.
            "nixpick" => {
                #[cfg(unix)]
                let code = py.detach(|| nix_command_not_found::nixpick(&words));
                #[cfg(not(unix))]
                let code = 1;
                set_status(code);
                if code != 0 {
                    return output(py, "", code, true);
                }
                Ok(none)
            }
            // need pkg "pkg>=1" …: PyPI packages, installed with uv (once, kept
            // in a cache) and importable from the next line.
            "need" => {
                if words.is_empty() {
                    return Err(PyTypeError::new_err("need package…"));
                }
                crate::deps::ensure(py, &words, None)?;
                Ok(none)
            }
            // cd [-L|-P [-e]] [--] [dir|-]: bash's.
            "cd" => {
                let usage = "cd: usage: cd [-L|[-P [-e]]] [-@] [dir]";
                let mut physical = false;
                let mut rest = &words[..];
                while let Some(a) = rest.first() {
                    if a == "--" {
                        rest = &rest[1..];
                        break;
                    }
                    if !a.starts_with('-') || a == "-" {
                        break;
                    }
                    for c in a[1..].chars() {
                        match c {
                            'L' => physical = false,
                            'P' => physical = true,
                            'e' => {}
                            '@' => return Err(PyValueError::new_err(format!("cd: -@: extended attributes aren't on this system\n{usage}"))),
                            c => return Err(PyValueError::new_err(format!("cd: -{c}: invalid option\n{usage}"))),
                        }
                    }
                    rest = &rest[1..];
                }
                if rest.len() > 1 {
                    return Err(PyTypeError::new_err("cd: too many arguments"));
                }
                let (d, say) = match rest.first().map(String::as_str) {
                    None => (std::env::var("HOME").map_err(|_| PyOSError::new_err("cd: HOME not set"))?, false),
                    Some("-") => {
                        let d = OLDPWD.lock().unwrap().clone().or_else(|| std::env::var("OLDPWD").ok());
                        (d.ok_or_else(|| PyOSError::new_err("cd: OLDPWD not set"))?, true)
                    }
                    Some("") => return Ok(none),
                    Some(d) => cdpath(&expanduser(d)),
                };
                let new = go(py, &expanduser(&d), physical)?;
                if say {
                    py_print(py, &new)?;
                }
                Ok(none)
            }
            // pushd [-n] [dir|+N|-N], popd [-n] [+N|-N], dirs [-clpv] [+N|-N]: bash's.
            "pushd" | "popd" => {
                let cmd = self.name;
                let mut stay = false;
                let mut arg: Option<&String> = None;
                for a in &words {
                    if a == "-n" {
                        stay = true;
                    } else if a == "--" {
                    } else if arg.is_none() {
                        arg = Some(a);
                    } else {
                        return Err(PyTypeError::new_err(format!("{cmd}: too many arguments")));
                    }
                }
                let mut v = dir_list();
                let len = v.len();
                let at = match arg {
                    Some(a) => stack_index(cmd, a, len)?,
                    None => None,
                };
                if cmd == "popd" {
                    if len < 2 {
                        return Err(PyIndexError::new_err("popd: directory stack empty"));
                    }
                    if let (Some(a), None) = (arg, at) {
                        return Err(PyValueError::new_err(format!("popd: {a}: invalid argument\npopd: usage: popd [-n] [+N | -N]")));
                    }
                    let i = at.unwrap_or(0);
                    if i == 0 && !stay {
                        go(py, &v[1], false)?;
                        v.remove(0);
                        v[0] = logical_pwd();
                    } else {
                        v.remove(if i == 0 { 1 } else { i });
                    }
                } else {
                    match (arg, at) {
                        (None, _) => {
                            if len < 2 {
                                return Err(PyIndexError::new_err("pushd: no other directory"));
                            }
                            v.swap(0, 1);
                        }
                        (Some(_), Some(i)) => {
                            if stay {
                                v[1..].rotate_left(i.saturating_sub(1));
                            } else {
                                v.rotate_left(i);
                            }
                        }
                        (Some(d), None) => {
                            let (d, _) = cdpath(&expanduser(d));
                            v.insert(if stay { 1 } else { 0 }, d);
                        }
                    }
                    if !stay && v[0] != logical_pwd() {
                        let new = go(py, &v[0], false)?;
                        v[0] = new;
                    }
                }
                set_dir_list(&v);
                print_dirs(py, &[])?;
                Ok(none)
            }
            "dirs" => {
                print_dirs(py, &words)?;
                Ok(none)
            }
            "export" => {
                for a in &words {
                    match a.split_once('=') {
                        Some((k, v)) => setenv(py, k, Some(v))?,
                        None => {
                            let v = match &_ns {
                                Some(ns) => ns.get_item(a)?.map(|v| word(&v)).transpose()?,
                                None => None,
                            };
                            let v = v.or_else(|| std::env::var(a).ok()).unwrap_or_default();
                            setenv(py, a, Some(&v))?;
                        }
                    }
                }
                Ok(none)
            }
            "unset" => {
                for a in &words {
                    setenv(py, a, None)?;
                }
                Ok(none)
            }
            "strict" => {
                let on = match words.first().map(String::as_str) {
                    None | Some("on") => true,
                    Some("off") => false,
                    Some(w) => return Err(PyTypeError::new_err(format!("strict: on or off, not {w}"))),
                };
                STRICT.store(on, Ordering::SeqCst);
                Ok(none)
            }
            // (exit and logout: with jobs left at the prompt, a word first.)
            "exit" | "logout" => {
                if self.name == "logout" && !crate::LOGIN.load(Ordering::SeqCst) {
                    return Err(PyOSError::new_err("logout: not a login shell: use exit"));
                }
                let code: i32 = match words.first() {
                    Some(c) => c.parse().map_err(|_| PyValueError::new_err(format!("{}: {c}: a number, the exit status\n{}: usage: {} [n]", self.name, self.name, self.name)))?,
                    None => STATUS.load(Ordering::SeqCst),
                };
                if !crate::jobs::exit_check(py)? {
                    set_status(1);
                    return output(py, "", 1, true);
                }
                Err(PySystemExit::new_err(code & 0xff))
            }
            "source" => {
                let path = words.first().ok_or_else(|| PyTypeError::new_err("source: which file?"))?;
                let ns = _ns.ok_or_else(|| PyTypeError::new_err("source: no namespace"))?;
                // (source file args…: $argv is [file args…] while it runs, as bash's $@.)
                if words.len() > 1 {
                    let old = ns.get_item("argv")?;
                    ns.set_item("argv", PyList::new(py, &words)?)?;
                    let r = crate::runner::run_file(py, &expanduser(path), &ns).map_err(|e| e.into_pyerr(py));
                    match old {
                        Some(o) => ns.set_item("argv", o)?,
                        None => ns.del_item("argv")?,
                    }
                    py.import("__tessh_shell__")?.getattr("after_source")?.call0()?;
                    r?;
                    return Ok(none);
                }
                let r = crate::runner::run_file(py, &expanduser(path), &ns).map_err(|e| e.into_pyerr(py));
                // (trap … RETURN: when a sourced file is done, as bash's.)
                py.import("__tessh_shell__")?.getattr("after_source")?.call0()?;
                r?;
                Ok(none)
            }
            "which" => {
                let mut found = None;
                for n in &words {
                    let p = which(n);
                    match &p {
                        Some(p) => py_print(py, &format!("{n}: {p}"))?,
                        None => py_print(py, &format!("{n}: not found"))?,
                    }
                    found = found.or(p);
                }
                output(py, found.as_deref().unwrap_or(""), if found.is_some() { 0 } else { 1 }, false)
            }
            "glob" => Ok(prelude(py)?.getattr("_glob_cmd")?.call1((words,))?.unbind()),
            "jobs" => {
                crate::jobs::jobs(py, &words)?;
                Ok(none)
            }
            "fg" => crate::jobs::fg(py, words.first().map(String::as_str)),
            "bg" => {
                crate::jobs::bg(py, &words)?;
                Ok(none)
            }
            "wait" => crate::jobs::wait(py, &words),
            "disown" => {
                crate::jobs::disown(py, &words)?;
                Ok(none)
            }
            "kill" => crate::jobs::kill(py, &words),
            "suspend" => {
                crate::jobs::suspend(&words)?;
                Ok(none)
            }
            _ => crate::shell::run(py, self.name, &words, _ns),
        }
    }

    fn __repr__(&self) -> String {
        format!("<tessh builtin {}>", self.name)
    }
}

fn print_dirs(py: Python<'_>, opts: &[String]) -> PyResult<()> {
    let (mut long, mut lines, mut numbered) = (false, false, false);
    let mut only: Option<String> = None;
    let v = dir_list();
    for a in opts {
        if let Some(i) = stack_index("dirs", a, v.len())? {
            only = Some(v[i].clone());
            continue;
        }
        if !a.starts_with('-') || a.len() < 2 {
            return Err(PyValueError::new_err(format!("dirs: {a}: invalid argument\ndirs: usage: dirs [-clpv] [+N] [-N]")));
        }
        for c in a[1..].chars() {
            match c {
                'c' => {
                    DIRSTACK.lock().unwrap().clear();
                    return Ok(());
                }
                'l' => long = true,
                'p' => lines = true,
                'v' => {
                    lines = true;
                    numbered = true
                }
                c => return Err(PyValueError::new_err(format!("dirs: -{c}: invalid option\ndirs: usage: dirs [-clpv] [+N] [-N]"))),
            }
        }
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let show = |d: &str| match d.strip_prefix(home.as_str()) {
        Some(t) if !long && !home.is_empty() && (t.is_empty() || t.starts_with('/')) => format!("~{t}"),
        _ => d.to_string(),
    };
    if let Some(d) = only {
        return py_print(py, &show(&d));
    }
    let shown: Vec<String> = v.iter().enumerate().map(|(i, d)| if numbered { format!("{i:2}  {}", show(d)) } else { show(d) }).collect();
    py_print(py, &shown.join(if lines { "\n" } else { " " }))
}

/// A builtin's output, through Python's print: redirections and the
/// notebook see it.
pub(crate) fn py_print(py: Python<'_>, s: &str) -> PyResult<()> {
    py.import("builtins")?.getattr("print")?.call1((s,))?;
    Ok(())
}

/// Before each prompt (and notebook cell): prompt_hooks, run.
pub fn run_prompt_hooks(py: Python<'_>) {
    // (First, the jobs that ended since the last prompt, as bash's "Done".)
    if let Err(e) = crate::jobs::job_notices(py) {
        e.print(py);
    }
    let r = py.import("__tessh__").and_then(|m| m.getattr("run_prompt_hooks")).and_then(|f| f.call0());
    if let Err(e) = r {
        e.print(py);
    }
}

/// `direnv export json`, applied: what the folder's .envrc sets, set, what
/// it unsets (or set before, on leaving), unset. Its messages ("direnv:
/// loading", a blocked .envrc) go to stderr, Python's (a notebook card's).
#[pyfunction]
fn direnv_export(py: Python<'_>) -> PyResult<()> {
    if std::env::var("TESSH_DIRENV").as_deref() == Ok("0") {
        return Ok(());
    }
    // (Nothing loaded and no .envrc here or above: nothing for direnv to
    // do, and the prompt doesn't wait on it.)
    if std::env::var("DIRENV_DIR").map_or(true, |d| d.is_empty()) {
        let here = std::env::current_dir().unwrap_or_default();
        if !here.ancestors().any(|d| d.join(".envrc").exists() || d.join(".env").exists()) {
            return Ok(());
        }
    }
    let Some(bin) = which("direnv") else { return Ok(()) };
    let out = py.detach(|| Command::new(&bin).args(["export", "json"]).stdin(Stdio::null()).output());
    let Ok(out) = out else { return Ok(()) };
    if !out.stderr.is_empty() {
        let sys = py.import("sys")?;
        sys.getattr("stderr")?.call_method1("write", (String::from_utf8_lossy(&out.stderr).to_string(),))?;
        let _ = sys.getattr("stderr")?.call_method0("flush");
    }
    if out.stdout.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(());
    }
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&out.stdout).map_err(|e| PyValueError::new_err(format!("direnv export json: {e}")))?;
    for (k, v) in map {
        setenv(py, &k, v.as_str())?;
    }
    Ok(())
}

pub fn which(n: &str) -> Option<String> {
    if n.contains('/') {
        return std::path::Path::new(n).is_file().then(|| n.to_string());
    }
    let path = std::env::var_os("PATH")?;
    for d in std::env::split_paths(&path) {
        let p = d.join(n);
        if let Ok(m) = std::fs::metadata(&p) {
            use std::os::unix::fs::PermissionsExt;
            if m.is_file() && m.permissions().mode() & 0o111 != 0 {
                return Some(p.to_string_lossy().to_string());
            }
        }
    }
    None
}

/// Make a function a command function: its arguments are read as words.
/// Given words instead (`command ls -l`, `command *$argv_list`), it runs
/// that program, passing over a function of that name, as bash's does.
#[pyfunction]
#[pyo3(signature = (*args))]
fn command<'py>(py: Python<'py>, args: Vec<Bound<'py, PyAny>>) -> PyResult<Bound<'py, PyAny>> {
    if let [f] = &args[..] {
        if f.is_callable() {
            // (Its words as a program's: a glob, the names it matches.)
            let w = prelude(py)?.getattr("_words_as_program")?.call1((f,))?;
            w.setattr("_tessh_command", true)?;
            return Ok(w);
        }
    }
    // (command -v name, command -V name: what it is; command -p prog: the program.)
    if args.first().and_then(|a| a.extract::<String>().ok()).is_some_and(|a| a.len() > 1 && a.starts_with('-') && a[1..].chars().all(|c| "vVp".contains(c))) {
        return Ok(crate::shell::command_opts(py, &args)?.into_bound(py));
    }
    let words = argv(py, &PyList::new(py, &args)?.into_any())?;
    let Some((head, rest)) = words.split_first() else {
        return Err(PyTypeError::new_err("command: which program? (or @command on a function)"));
    };
    let rest = PyList::new(py, rest)?;
    let v = cmd(py, PyDict::new(py), PyString::new(py, head).into_any(), rest.into_any(), PyList::empty(py).into_any(), "attach", true)?;
    Ok(v.into_bound(py))
}

/// Quote a string so it parses back as a single literal word in tessh.
pub fn tessh_quote(s: &str) -> String {
    if !s.is_empty()
        && !s.starts_with('~')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | ':' | '@' | '+' | '%'))
    {
        return s.to_string();
    }
    if !s.contains('\'') && !s.chars().any(|c| c.is_control()) {
        return format!("'{s}'");
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '$' => out.push_str("\\$"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Format an interpolated value inside `"..."`: lists/tuples become
/// space-separated tessh-quoted elements; all other values pass through.
#[pyfunction]
fn interp_val<'py>(py: Python<'py>, v: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if v.is_instance_of::<PyList>() || v.is_instance_of::<PyTuple>() {
        let mut parts = Vec::new();
        for item in v.try_iter()? {
            let item = item?;
            let s = item.str()?;
            parts.push(tessh_quote(s.to_str()?));
        }
        return Ok(PyString::new(py, &parts.join(" ")).into_any());
    }
    Ok(v)
}

pub fn module(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    let m = PyModule::new(py, "__tessh__")?;
    m.add_class::<Stage>()?;
    crate::jobs::add(&m)?;
    m.add_class::<Env>()?;
    m.add_class::<Builtin>()?;
    m.add_class::<Redirecting>()?;
    for f in [
        wrap_pyfunction!(lookup, &m)?,
        wrap_pyfunction!(free, &m)?,
        wrap_pyfunction!(auto, &m)?,
        wrap_pyfunction!(show, &m)?,
        wrap_pyfunction!(status, &m)?,
        wrap_pyfunction!(set_last_status, &m)?,
        wrap_pyfunction!(histcmd, &m)?,
        wrap_pyfunction!(negate, &m)?,
        wrap_pyfunction!(failed, &m)?,
        wrap_pyfunction!(ensure, &m)?,
        wrap_pyfunction!(g, &m)?,
        wrap_pyfunction!(t, &m)?,
        wrap_pyfunction!(cmd, &m)?,
        wrap_pyfunction!(pipe, &m)?,
        wrap_pyfunction!(procsub, &m)?,
        wrap_pyfunction!(direnv_export, &m)?,
        wrap_pyfunction!(pipestatus, &m)?,
        wrap_pyfunction!(ps_mark, &m)?,
        wrap_pyfunction!(ps_done, &m)?,
        wrap_pyfunction!(call_stage, &m)?,
        wrap_pyfunction!(value_stage, &m)?,
        wrap_pyfunction!(py_bg_call, &m)?,
        wrap_pyfunction!(redirect, &m)?,
        wrap_pyfunction!(redirecting, &m)?,
        wrap_pyfunction!(apply_env, &m)?,
        wrap_pyfunction!(dump_env, &m)?,
        wrap_pyfunction!(command, &m)?,
        wrap_pyfunction!(interp_val, &m)?,
    ] {
        m.add_function(f)?;
    }
    m.add("Output", prelude(py)?.getattr("Output")?)?;
    m.add("Failed", prelude(py)?.getattr("Failed")?)?;
    m.add("CommandFailed", prelude(py)?.getattr("CommandFailed")?)?;
    m.add("run_top", prelude(py)?.getattr("run_top")?)?;
    for n in ["prompt_hooks", "before_prompt", "run_prompt_hooks", "direnv_hook"] {
        m.add(n, prelude(py)?.getattr(n)?)?;
    }
    m.add("pick", prelude(py)?.getattr("pick")?)?;
    m.add("curried", prelude(py)?.getattr("curried")?)?;
    m.add("curried_by", prelude(py)?.getattr("curried_by")?)?;
    for n in ["Thunk", "AttrSet", "attrs", "attr_of", "force", "deep_force", "InfiniteRecursion", "args_set", "with_args", "scope_cm", "with_lookup", "is_scope"] {
        m.add(n, prelude(py)?.getattr(n)?)?;
    }
    for n in CORE {
        m.add(*n, prelude(py)?.getattr(*n)?)?;
    }
    m.add("print", prelude(py)?.getattr("print")?)?;
    m.add("Path", prelude(py)?.getattr("Path")?)?;
    m.add("Glob", prelude(py)?.getattr("Glob")?)?;
    m.add("regex", prelude(py)?.getattr("regex")?)?;
    m.add("matches", prelude(py)?.getattr("matches")?)?;
    m.add("prog", prelude(py)?.getattr("prog")?)?;
    m.add("env_with", prelude(py)?.getattr("env_with")?)?;
    m.add("path_word", prelude(py)?.getattr("_path_word")?)?;
    m.add("pretty", prelude(py)?.getattr("pretty")?)?;
    m.add("env", Py::new(py, Env)?)?;
    for n in COMMAND_BUILTINS {
        m.add(*n, Py::new(py, Builtin { name: n })?)?;
    }
    crate::help::add(&m)?;
    crate::shell::add(&m)?;
    py.import("sys")?.getattr("modules")?.set_item("__tessh__", &m)?;
    Ok(m)
}

/// The names every tessh namespace gets.
pub fn install(py: Python<'_>, ns: &Bound<'_, PyDict>) -> PyResult<()> {
    let m = py.import("__tessh__")?;
    for n in COMMAND_BUILTINS.iter().chain(["command", "env", "Output", "Failed", "CommandFailed", "help", "print", "pretty", "Path", "Glob", "prompt_hooks", "before_prompt", "direnv_hook"].iter()).chain(CORE.iter()) {
        if !ns.contains(*n)? {
            ns.set_item(*n, m.getattr(*n)?)?;
        }
    }
    let _ = PyBytes::new(py, b"");
    Ok(())
}
