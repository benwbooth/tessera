# BenLang Guide

BenLang is a unified systems language, scripting language, and interactive shell. It combines the ergonomics of a modern shell (`tessh` prompt, interactive `ls`, `cdh`, pipelines, jobs, redirections) with a statically typed, zero-GC compiled language (LLVM 21 native codegen & in-process LLVM 21 ORC LLJIT for `ben lang run` and the REPL, plus a C23 seed backend and SPIR-V GPU emitter), Swift-style ownership (`borrowing`, `inout`, `consuming`, `~Copyable`, `Arc`), colorless concurrency, hygienic macros, and native Vulkan declarative UI (`BenUI`).

Start the interactive shell with `ben shell`, run a script directly via LLVM 21 ORC LLJIT with `ben lang run file.ben`, or compile a native binary with `ben lang build file.ben out/app`.

Inside `ben shell`, you start in **shell mode** (commands run directly, with syntax highlighting, completions, autosuggestions, and mouse support). Switch to **system/code mode** anytime with `:mode system` (or back with `:mode shell`) to evaluate BenLang expressions and declarations directly.

---

# Words and Values

## Words

In shell mode, bare words are commands and arguments — just like POSIX sh, zsh, or bash, without needing quotes around paths, flags, or URLs:

```ben
ls -la ~/src/benos
git status --short
curl https://example.com/api/v1/status
```

In code mode (and `.ben` source files), identifiers start with a letter or `_` and follow `snake_case` for functions and variables, `PascalCase` for types (`struct`, `enum`, `trait`), and `SCREAMING_SNAKE_CASE` for constants.

## Numbers

Integers default to 64-bit signed (`i64`) and floating-point literals default to 64-bit (`f64`). Underscores can be used anywhere as visual separators:

```ben
count = 1_000_000
mask = 0xff_00_ff
bits = 0b1010_0101
ratio = 3.14159265
small = 1.5e-6
```

Explicit numeric types (`i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32`, `f64`) are supported for FFI, binary formats, and GPU shaders.

## Strings

Strings are immutable UTF-8 value types. Interpolation is built in: use `$name` for simple variables and `${expr}` for arbitrary expressions:

```ben
user = "ben"
msg = "Hello, $user! 2 + 2 = ${2 + 2}"
```

Escape a literal dollar sign with `\$` (e.g. `price = "\$42"`).

### Multiline and Raw Strings

Use triple quotes `"""` for multiline text blocks (leading common indentation is stripped automatically), and `r"..."` or `r"""..."""` for raw strings where backslashes are preserved verbatim:

```ben
help = """
  ben - BenLang Compiler & Interactive Shell

  guide       Open the interactive BenLang Guide
  ls          Inline interactive folder browser
  cdh         Recent directories history
"""

pattern = r"^\d{4}-\d{2}-\d{2}$"
```

### Slices and Indexing

BenLang supports Python-style slicing and negative indexing on strings and arrays:

```ben
s = "hello world"
first = s[0:5]       # "hello"
tail = s[6:]         # "world"
parts: Array[i64] = [1, 2, 3]
last = parts[-1]     # last element of an Array
```

## Paths and URLs

Filesystem paths and URLs are first-class values:

```ben
cfg = Path "/etc/benos/config.ben"
if cfg.exists
  text = (cfg.read ?? "").trim
  print text

repo = https://github.com/benwbooth/benos
```

`Path.read` returns `String ! IoError`; `??` supplies a fallback value on error.

## Variables

Bindings are **immutable by default**. Use `mut` only when a variable needs reassignment or in-place mutation:

```ben
name = "benos"
mut retries = 0
retries += 1
```

Compound assignment operators (`+=`, `-=`, `*=`, `/=`, `%=`) are preferred for updating accumulators.

---

# Calls and Structure

## Calls

BenLang uses **indentation-based blocks** (2 spaces, no braces, no semicolons) and **space-separated function calls**. Zero-argument functions and methods are called without trailing `()`:

```ben
# Good — idiomatic BenLang
msg = format_bytes total_size
clean = raw.trim
items.push next_item

# Parenthesize compound sub-expressions passed as arguments
dist = hypot (x2 - x1) (y2 - y1)
```

## UFCS and Qualified UFCS

BenLang supports **Uniform Function Call Syntax (UFCS)**: any function whose first parameter matches a value can be called as `receiver.fn args...`. You can also qualify the module right in the chain (`receiver.mod.fn args...`) to keep namespaces clean:

```ben
import string
import json
import encoding

words = raw.trim.string.split " "
digest = "hello".encoding.sha256
port = ("{\"port\": 8080}".json.parse.get "port").as_i64 ?? 8080
print port
```

Real struct fields always take precedence over module aliases. Imported modules are required before using `receiver.mod.fn` chains.

## Keyword Arguments and Overloading

Functions support named keyword arguments (`name=value`), default values, static overloading (by type, arity, or keyword labels), and type-safe varargs (`..xs:i64`):

```ben
def connect host:String port:i64=5432 tls:bool=true -> String
  "$host:$port:$tls"

def sum_all ..xs:i64 -> i64
  mut total: i64 = 0
  for x in xs
    total += x
  total

conn = connect host="db.local" port=5433
print (sum_all 1 2 3 4)
```

Overloads are resolved statically at the call site:

```ben
def tag x:i64 -> String = "int:$x"
def tag x:String -> String = "str:$x"
print (tag 7)
print (tag "ben")
```

When a call has many arguments, place each keyword argument on its own indented line for readability.

## Lines and Indentation

- 2-space indentation throughout; no tabs and no semicolons.
- Multi-line expressions continue automatically inside `(...)`, `[...]`, and `{...}`.
- A new pipeline stage may start on the next line with `|>` indented one level.
- In the interactive shell, press **Right Shift** (tap) or **Shift+Enter** / **Alt+Enter** to insert a newline with automatic indentation (`if`, `def`, `for`, `while`, `match`, `struct`, `enum` all auto-indent the next line).

## Operators

| Category | Operators |
|---|---|
| Arithmetic | `+`, `-`, `*`, `/`, `%` |
| Comparison | `==`, `!=`, `<`, `<=`, `>`, `>=` |
| Logical | `and`, `or`, `not` |
| Bitwise | `&`, `|`, `^`, `<<`, `>>` |
| Coalescing & Try | `??` / `or` (fallback for `Option`/`Result`), `?` (propagate error) |
| Pipeline | `|>` (pass left value into right function) |
| Range | `a..b` (exclusive), `a..=b` (inclusive) |

When the left side of `or` is an `Option` or `Result`, `or` supplies a fallback value; on booleans it is logical OR.

## Pipelines (`|>`)

Chain data transformations left-to-right with `|>`. `x |> f a` passes `x` as the first argument to `f`. Pipeline stages may continue on indented lines, and inline lambdas (`fn (x) = ...`) work as stages or arguments:

```ben
def double x:i64 -> i64 = x * 2
def inc x:i64 -> i64 = x + 1

result = 3
  |> double
  |> inc
print result

triple = 5 |> fn (v) = v * 3
print triple
```

For collection transforms, UFCS methods compose naturally:

```ben
nums: Array[i64] = [1, 2, 3, 4]
evens = nums.filter (fn (x) = x % 2 == 0)
doubled = evens.map (fn (x) = x * 2)
print (doubled.sum)
```

---

# Commands (Shell Mode)

## Running Commands

In shell mode, any command on your `PATH` runs directly with full TTY passthrough, job control, exit code tracking, and duration timing (shown as `took 2.4s` or `✘ 1` in the right prompt bar):

```ben
git log --oneline -n 10
cargo test --release
nix build .#default
```

In code mode (`.ben` scripts), invoke an external command explicitly with a leading backslash `\cmd` (which returns `Result[String, String]` with captured stdout) or via `import process` (`process.run_cmd`, `process.run_sh`). Prefer stdlib modules (`fs`, `os`, `net`, `sqlite`, `json`) over shelling out in code mode.

## Globs

Wildcards `*`, `?`, and `[...]` expand against matching filenames in shell mode:

```ben
ls benlang/src/*.ben
wc -l scripts/*.ben
```

## Pipes and Logical Chaining

Connect stdout to stdin with `|`, and chain commands conditionally with `&&`, `||`, and `;`:

```ben
ps aux | grep ben | head -n 5
ben lang build app.ben out/app && ./out/app
true || echo "not reached"
```

## Redirections

Standard POSIX redirections work directly in shell mode:

```ben
echo "hello" > /tmp/out.txt
echo "more" >> /tmp/out.txt
make 2>&1 | tee build.log
./tool < input.txt
```

## Jobs

Press **Right Ctrl** (tap) or append `&` to run a command in the background. Use `jobs`, `fg`, and `bg` to inspect and resume background jobs; `wait` waits for them.

## Environment and Folders

- `cd <dir>` changes directory and persists it to `~/.ben_cd_history`.
- `cdh` lists recent directories; `cdh 3` jumps directly to entry #3.
- Click any segment in the purple path pill (`~/src/benos`) to `cd` directly to `~`, `~/src`, or `~/src/benos`.
- Click the folder icon or press `Ctrl+L` to open the interactive folder browser.
- Read environment variables in code with `import env` and `env.get_env_or "KEY" "default"` or `env.get "KEY"` (which returns `Option[String]`).

## Interactive `ls` and Folder Browser

Running `ls` in `ben shell` renders an **inline interactive listing** directly above your prompt using `tessh`'s exact down-then-across column grid layout (`editor_ls.ben`):

- **Click any folder** (`benlang/`) to navigate into it inline without leaving your prompt.
- **Click `cd here`** (appears once you navigate into a subfolder) to `cd` your shell there.
- **Click any file** to open it immediately in the MS-DOS Edit file viewer (`pager`).
- **Click `Grid` / `Details`** to toggle between compact multi-column grid and `-l` details table with real file sizes.
- **Click `Hidden`** to toggle dotfiles (`.git`, `.env`, etc.).
- **Click `←` / `↑`** to go back or up to the parent directory.
- Run `ls -i [dir]` or `browse [dir]` for full-screen folder browsing.

## Shell Builtins

| Builtin | Description |
|---|---|
| `cd [dir]` | Change directory and record in `~/.ben_cd_history` |
| `cdh [n]` | Show recent directories or jump to entry `n` |
| `ls [flags] [dir]` | Inline interactive grid/details file browser |
| `guide` / `help` | Open this full-screen MS-DOS Edit interactive guide |
| `pager <file>` / `view <file>` | Open any Markdown or source file in the full-screen viewer |
| `:mode shell` / `:mode system` | Switch between shell mode and BenLang code evaluation mode |
| `:keys emacs\|vi\|vscode` | Switch editor keybindings (also `Alt+V` or `▾` menu) |
| `history` / `Ctrl+R` | Search interactive command history |
| `export K=V` / `unset K` | Set or remove environment variables |
| `exit` / `quit` | Exit the shell |

---

# Programming in BenLang

## Functions and Tail-Call Optimization

Functions are declared with `def`. The final expression is returned automatically (omit redundant `return`):

```ben
## Computes factorial using tail recursion (O(1) stack with TCO).
def factorial_acc n:i64 acc:i64 -> i64
  if n <= 1
    acc
  else
    factorial_acc (n - 1) (acc * n)

def factorial n:i64 -> i64
  factorial_acc n 1
```

## Conditionals

`if` / `elif` / `else` are expressions that return values:

```ben
score = 85
label = if score >= 90
  "A"
elif score >= 80
  "B"
else
  "C"
print label
```

## Loops

BenLang provides `while` and `for x in iter` loops with `break` and `continue`:

```ben
items: Array[String] = ["a", "", "b"]
for item in items
  if item.is_empty
    continue
  print item

mut i = 0
while i < 10
  i += 1
  if i == 5
    break
```

## Collections

- **Arrays**: `Array[T]` (`[1, 2, 3]`, `.length`, `.is_empty`, `.push x`, `.pop`, `arr[i]`, `arr[-1]`, `.map`, `.filter`, `.sum`)
- **Maps / Dicts**: `Map[K, V]` (`{"host": "localhost", "port": "5432"}`, `.get key` -> `Option[V]`, `.insert key value`, `.remove key`, `.contains_key key`, `m[key]`)
- **Sets**: `Set[T]` (`{1, 2, 3}`, `.insert x`, `.contains x`, `.remove x`)

```ben
names: Array[String] = ["ben", "os"]
print "$names"
m: Map[String, String] = {"host": "localhost", "port": "5432"}
print (m.get "host" ?? "")
s: Set[i64] = {1, 2, 3}
print (s.contains 2)
```

## Structs and Enums

Declare data models with `struct` and sum types with `enum`. Multi-field struct literals use clean indented brace-free syntax with field shorthand:

```ben
struct Point
  x: f64
  y: f64

enum Status
  Pending
  Running(i64)
  Done(String)
  Failed { code: i64, msg: String }

p = Point
  x: 10.0
  y: 20.0
print "${p.x}, ${p.y}"

s: Status = Failed { code: 3, msg: "bad" }
u: Status = Status.Failed { code: 4, msg: "also bad" }
```

Named-field enum variants can be constructed unqualified (`Failed { ... }`) or qualified (`Status.Failed { ... }`).

## Match and Pattern Matching

`match` destructures enums, structs, tuples, literals, and guards cleanly. Matches over enums are checked exhaustively:

```ben
def describe st:Status -> String
  match st
    Pending -> "waiting"
    Running pid -> "running (pid $pid)"
    Done out -> "finished: $out"
    Failed { code, msg } -> "error $code: $msg"
```

## Errors (`Result`, `?`, `anyhow` / `thiserror` style)

Errors are explicit values (`Result[T, E]` and `Option[T]`). Propagate errors with `?`, provide defaults with `??` or `or` (for `Option` and `Result`), and handle errors inline with `catch e ->`. `stdlib/error.ben` provides `AnyError`, `IoError`, `ProcessError`, `.context "msg"`, and `ensure`/`fail` helpers:

```ben
import json
import error

struct Config
  port: i64

def load_config path:Path -> Result[Config, error.AnyError]
  raw = path.read?
  obj = json.try_parse raw?
  port = (obj.get "port").as_i64 ?? 8080
  Ok Config
    port: port

r = load_config (Path "/etc/benos/config.json")
port = r ?? Config { port: 8080 }

def safe_div a:i64 b:i64 -> i64 ! String
  if b == 0
    fail "division by zero"
  a / b

def calc x:i64 y:i64 -> i64 ! String
  q = safe_div x y?
  q * 10

ok = calc 20 4 or -1
err = calc 20 0 ?? -1
handled = calc 20 0 catch e ->
  print "error: $e"
  -1
```

## Imports and Namespacing

Imports are strictly namespaced to prevent global scope pollution:

```ben
import fs
import json
import sqlite
from math import gcd
```

Core types (`i64`, `f64`, `bool`, `String`, `Array`, `Option`, `Result`, `Path`, `Channel`, `Mutex`, `AtomicI64`), `print`, `Some`/`None`, and `Ok`/`Err` are built in without imports.

## `do` Monads and `let` Blocks

Use `do` notation to chain `Option`, `Result`, `Array`, or custom monads cleanly without nested `match` pyramids. Each `x <- expr` binds the unwrapped value and short-circuits on failure:

```ben
def half n:i64 -> Option[i64]
  if n % 2 == 0
    Some (n / 2)
  else
    None

def quarter n:i64 -> Option[i64]
  do
    h <- half n
    half h

print (quarter 8)   # Some(2)
print (quarter 3)   # None
```

---

# Ownership and Concurrency

## Swift-Style Memory Safety (Zero GC)

BenLang achieves deterministic, zero-GC memory safety:

1. **Value semantics by default**: `String`, `Array`, `Map`, `Set`, `struct`, and `enum` values behave as independent values; the compiler inserts copies/clones where needed so mutations never alias unexpectedly.
2. **Immutable parameters by default**: Read-only parameters are passed without mutation (`borrowing` is the default for aggregate parameters). Mark parameters `inout` to mutate a caller's binding in place (with the Law of Exclusivity), or `consuming` to transfer ownership.
3. **Move-Only Resources (`~Copyable`)**: File descriptors, sockets, and GPU handles cannot be accidentally duplicated; pass ownership with `consuming` and use `borrow`/`borrowing` for temporary access. `struct Handle ~Copyable` / `@noncopyable` are supported.

```ben
struct Handle ~Copyable
  fd: i64

def close_handle consuming h:Handle -> ()
  ()

def read_fd borrowing h:Handle -> i64
  h.fd

h = Handle
  fd: 3
print (read_fd h)
close_handle h
# close_handle h   <-- compile error: use of consumed noncopyable value `h`
```

4. **Shared Identity (`Arc[T]`)**: Use `Arc.new value`, `.clone`, and `.strong_count` when shared ownership across tasks/threads is needed. Reference-counted values are released deterministically.

```ben
struct Point
  x: i64
  y: i64

shared = Arc.new (Point { x: 1, y: 2 })
copy = shared.clone
print shared.strong_count
print (copy.x + copy.y)
```

## Colorless Concurrency

`await` works from any function without viral `async` coloring. Spawn structured OS-thread tasks with `spawn` and communicate via typed `Channel[T]` or `Mutex[T]`:

```ben
def sum_slice xs:Array[i64] start:i64 end:i64 -> i64
  mut total: i64 = 0
  mut i = start
  while i < end
    total += xs[i]
    i += 1
  total

def parallel_sum xs:Array[i64] -> i64
  mid = xs.length / 2
  t1 = spawn fn () -> i64
    sum_slice xs 0 mid
  t2 = spawn fn () -> i64
    sum_slice xs mid xs.length
  (await t1) + (await t2)

print (parallel_sum [1, 2, 3, 4])
```

Channels, mutexes, and atomics:

```ben
ch: Channel[i64] = channel
counter = atomic_new 0

t1 = spawn fn () -> i64
  _ = counter.fetch_add 10
  ch.send 33
  1

r1 = t1.join
ch.close
print (r1 + (ch.recv ?? 0) + counter.load)
```

---

# Macros and Reflection

## Hygienic Macros

BenLang supports hygienic compile-time macros (`macro`) and procedural S-expression macros (`defmacro` with quote/quasiquote and `sexpr.gensym` hygiene), plus `@derive` code generation:

```ben
macro square x = x * x
print (square 7)
```

Supported derives include `Debug`, `Eq`, `Hash`, `Ord`, `Default`, `Json`, and `FromJson`:

```ben
import reflect

@derive(Debug, Eq, Hash, Ord, Default, Json, FromJson)
struct Config
  host: String = "localhost"
  port: i64 = 8080

cfg = Config { port: 9000 }
print cfg.debug_str
print (cfg == Config { port: 9000 })
print cfg.to_json
r = Config.from_json "{\"port\": 9000}"
print r.is_ok
```

## Reflection

Inspect struct fields, enum variants, and type metadata at compile time or runtime via `import reflect` (`reflect.type_of`, `field_names`, `variant_names`, `get_field`, `debug`, `to_dict`, and `to_json`):

```ben
import reflect

struct Pair
  a: i64
  b: String

p = Pair { a: 3, b: "hi" }
ti = reflect.type_of Pair
print ti.field_names
print (reflect.get_field p "a" ?? "")
print (reflect.debug p)
print (reflect.to_json p)
```

---

# Declarative UI (`BenUI`)

Write native Wayland / Vulkan desktop applications declaratively using namespaced `ui.*` blocks:

```ben
import ui

def render_header title:String on_refresh:String -> ui.El
  ui.Row spacing=8 pad=10
    ui.Label text=title bold=true size=15
    ui.Spacer
    ui.Button text="Refresh" action=on_refresh
```

Children of a `ui.*` widget can be written either as an indented block (shown above) or explicitly with `children=[...]`:

```ben
def render_header explicit_title:String -> ui.El
  ui.Row spacing=8 pad=10 children=[
    ui.Label text=explicit_title size=15
  ]
```

## Automated Porting (`ben-port` & `portdb`)

BenLang includes a pure-BenLang automated porting framework for migrating Rust, `cxx-qt`, QML, and Leptos applications:

- **`out/ben-port`**: AST-based Rust / `cxx-qt` / QML / Leptos → BenLang transpiler:
  - `./out/ben-port rust in.rs out.ben`
  - `./out/ben-port qml in.qml out.ben`
  - `./out/ben-port batch <project|all>` (transpiles all tracked projects in `porting.db`)
- **`out/portdb`**: Pure-BenLang SQLite3 porting database tracker (`summary`, `gate <proj>`, `next <proj>`, `sections`, `deps`, `map`, `verify`, `sql`).
- **`out/verify_tui`**: Pure-BenLang 2D-VT100 PTY visual & behavioral regression suite.

---

# Backends and Tooling

## Compiler Commands

`ben lang` compiles and runs `.ben` code with the LLVM 21 native backend, LLVM 21 ORC LLJIT, C23 seed backend, and SPIR-V GPU emitter:

| Command | Target |
|---|---|
| `ben lang build app.ben out/app` (or `-o out/app`) | Native binary via LLVM 21 + `clang` (`--debug` emits DWARF debug info) |
| `ben lang emit-llvm app.ben out.ll` | LLVM 21 IR (with general mutual TCO) |
| `ben lang emit-c23 app.ben out.c` | Portable C23 source |
| `ben lang emit-spirv app.ben out.spv` | SPIR-V GPU compute shader words |
| `ben lang emit-mir app.ben out.json` | Lowered MIR JSON |
| `ben lang run app.ben` | Execute in-process via LLVM 21 ORC LLJIT |
| `ben lang check app.ben` | Fast typecheck & diagnostics |
| `ben lang test app.ben` | Run `@test` / `@property` tests |
| `ben lang fmt app.ben` | Canonical 2-space formatter (`--check` supported) |
| `ben lang doc app.ben` | Extract `##` documentation as Markdown |
| `ben lang lsp` | Stdio Language Server Protocol server (diagnostics, hover, definition, references, rename, completions, symbols, inlay hints, semantic tokens, code actions) |
| `ben lang dap` | Stdio Debug Adapter Protocol server over compiled native LLVM binaries with DWARF source mapping via GDB (line breakpoints, real call frames, stepIn/stepOut/next/continue, per-frame stack/scopes/variables, evaluate, captured output events) |
| `ben lang watch app.ben` | Built-in inotify file watcher & rebuild loop |
| `ben lang repl` / `ben lang shell` | Interactive REPL / shell |

Example:

```sh
ben lang check src/main.ben
ben lang build src/main.ben out/app
ben lang build --debug src/main.ben out/app.debug  # native binary with DWARF debug info
./out/app
ben lang run src/main.ben
```

## BenOS Packages and User Profiles

BenLang powers BenOS declarative system recipes (`/etc/benos`) with content-addressable store derivations, input-addressable symlinks for incremental builds, and rootless per-user profiles for installing userspace apps without `sudo`.

---

# Running BenLang

## The Prompt Bar and Options Menu

The live prompt bar renders powerline pills matching `tessh`:

- **`▾` Menu Pill**: Click to open the Options dropdown below the prompt (BenLang Guide, Interactive `ls`, Folders/cdh, Shell/System mode, Indentation submenu, Editor keys Emacs/Vi/VSCode, Keyboard shortcuts).
- **Path Pill (`~/src/benos`)**: Click any parent directory segment to `cd` directly there.
- **Git Pill (`main !2 ?1`)**: Shows clean (green) or dirty (yellow) status (`+staged`, `!modified`, `?untracked`); click to inspect git actions.
- **Right Pills**: Cloud context (`gcloud`, `aws`, `kube`), active `venv`, command duration (`took 2.4s`), exit status (`✘ 1`), and `+` quick browser pill.

## Keyboard Shortcuts

| Key | Action |
|---|---|
| **Right Shift** (tap) | Insert newline with auto-indent (or accept completion) |
| **Left Shift** (tap) | Accept ghost autosuggestion / open completions |
| **Right Ctrl** (tap) | Run command in background (`&`) |
| **Shift+Enter** / **Alt+Enter** | Insert newline (multi-line editor with line numbers) |
| **Tab** / **Ctrl+Space** | Open or accept completion dropdown |
| **Ctrl+R** | Interactive live-filtering command history search |
| **Ctrl+L** | Open interactive folder browser (`ls -i`) |
| **Ctrl+Z** / **Ctrl+Y** | Undo / Redo edit |
| **Alt+V** | Cycle key mode (`Emacs` / `Vi` / `VS Code`) |
| **Ctrl+Alt+S** | Open indentation settings submenu |
| **F1** / **Shift+F1** | Quick shortcuts popup / Full BenLang Guide |

## Mouse and Clipboard

- **Click** anywhere in the input line to place the cursor.
- **Drag** to select text; releasing copies automatically via OSC 52 clipboard.
- **Scroll wheel** navigates popups, history, and the full-screen guide.
- **Click above the prompt** to yield mouse control back to the terminal for scrollback selection.

## The Guide and File Viewer

This viewer is modeled directly on MS-DOS Edit (`tessh/src/editor/pager.rs`):

- **Top Menu Bar**: Click `File`, `Edit`, `Search`, `View`, `Options`, or `Help` (or press `F10` and use arrow keys).
- **Guide Tabs**: Click any tab in the top border (`Guide`, `Reference`, `Style`, `Spec`) or press `Tab` / `Shift+Tab` to switch documents.
- **Options → Themes**: Switch live between `Classic`, `Edit (blue)`, `Terminal`, `Amber`, `Green`, and `Light`.
- **Contents Window**: Click any heading on the left to jump straight to that section; scroll it independently with the mouse wheel or its `↑ ░ █ ↓` scrollbar.
- **Search**: Press `/` or click `⌕ Find in guide (/)`, type to filter live, and press `n` / `N` for next/previous match.
- **Selection & Copy**: Drag across lines or press `Ctrl+A` to select all, then `Ctrl+C` or `y` to copy to clipboard.
- **Help**: Press `F1` or click `F1 Help` on the cyan status bar.
- **Exit**: Press `q`, `Esc`, or click `Q Exit`.
