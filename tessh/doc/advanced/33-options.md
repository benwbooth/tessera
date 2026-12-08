# 33. Options
<!-- help: abs-options abs-33 options set shopt errexit nounset xtrace noclobber pipefail -->

Bash's options change how the shell itself behaves: `set -o name` or `set
-x` turns one on, `set +o name` or `set +x` turns it off, and the same
letters work after the `#!` line (`#!/bin/bash -x`) or on the command line
(`bash -v script`). `shopt -s name` sets the newer ones.

tessh's `set` has a few of these. Strict mode is `strict` / `strict off`,
also spelled `set -e` / `set +e`, `set -o errexit` and `tessh -e`. `set -x`
/ `set +x` (xtrace) shows each command on stderr before it runs, after
`$PS4` or `+ `. `set -v` (verbose) shows each line on stderr as it's read.
`set -o pipefail` makes a pipe fail if any program in it fails, and `set
-C` (noclobber) keeps `>` from overwriting a file (`>|` still does). `set -o name` and `set +o name` take errexit, xtrace, verbose, nounset,
pipefail, noclobber, ignoreeof and explicit, and `set -o` alone lists them. `set -u` is always on: an unset
name is an error, and `set +u` says so and fails. `set -- a b` (or `set a
b`) makes `$argv` `[script a b]`. The rest of tessh's behavior is fixed,
mostly at what bash's careful scripters turn on, and Python modules cover
the rest. `set -f` (noglob) leaves globs as written, `set -n` (noexec)
reads and checks a script without running it, and `set -o ignoreeof`
keeps Ctrl+D from leaving the prompt. bash's other options aren't there.
`set`
given a value is still Python's set type.

```bash no-run
#!/bin/bash

set -o verbose
# Command echoing on.
command
...
command

set +o verbose
# Command echoing off.
command
# Not echoed.
```

Bash's options, and where tessh stands on each:

| bash | name | tessh |
| --- | --- | --- |
| `-B` / `+B` | braceexpand | **Gap:** no brace expansion; `x{a,b}y` stays as written. Use a list: `["x${c}y" for c in [a b]]` |
| `-C` | noclobber | `set -C`: `>` won't overwrite a file; `>|` does |
| `-D` | (list `$"…"` strings) | none |
| `-a` | allexport | none: `export` each name, or set `$env[name]` |
| `-b` | notify | none; jobs that end are reported before the next prompt, and `jobs` shows them |
| `-c …` | (run a string) | `tessh -c 'code' args…` |
| `checkjobs` | | none to set: `exit` in an interactive tessh with jobs left warns first |
| `-e` | errexit | `strict` (or `set -e`, `tessh -e`): a program or pipe failing on a line of its own raises `CommandFailed`; `strict off` / `set +e` ends it. Without it a builtin (`cd`, `pushd`, `source`…) failing on a line of its own still stops the script, and so does a Python error. One command at a time: `(cmd)!` raises if `cmd` fails, and `(expr)?` turns a Python error into a false value |
| `-f` | noglob | `set -f`: globs stay as written (a variable's value is never globbed anyway, and a quoted pattern is text) |
| `globstar` | | always on: `**/*.py` searches the subfolders |
| `-i` | interactive | `tessh` alone is the REPL |
| `-n` | noexec | `set -n`: the rest of the script is read and checked, not run (ignored at the prompt); `tessh --check script` checks one from outside |
| `-o posix` | | none |
| `-o pipefail` | | `set -o pipefail`: a pipe fails if any program in it fails. Without it a pipe's status is its last program's. `$PIPESTATUS` lists every program's status |
| *(tessh)* | explicit | `set -o explicit`: unknown commands aren't run as external programs (use `\name` or a path), and `$NAME` doesn't silently fall back to environment variables (use `$env.NAME`) |
| `-p` | privileged | none |
| `-r` | restricted | none |
| `-s` | stdin | `tessh --check` reads stdin; a script is read from a file or `-c` |
| `-t` | (exit after one command) | none |
| `-u` | nounset | always: an unknown `$name` is a `NameError`. `set -u` is accepted; `set +u` says it's always on and fails |
| `-v` | verbose | `set -v`: each line is shown on stderr as it's read |
| `-x` | xtrace | `set -x` / `set +x`: each command is shown on stderr before it runs, after `$PS4` (or `+ `). `tessh --py` shows the compiled Python, and `sys.settrace` can trace lines (chapter 32) |
| `-` / `--` | end of options | `$argv` is the list as given; `set -- a b` (or `set a b`) makes it `[script a b]` |

A few of these, tried:

```tessh
#!/usr/bin/env tessh
mkdir -p sub/deep ; touch a.py sub/b.py sub/deep/c.py

echo x{a,b}y                       # No brace expansion: stays as written.
print ["x${c}y" for c in [a b]]   # A list does the job.

echo **/*.py                       # globstar is always on.

pattern = "*.py"
echo $pattern                      # A value is never globbed (noglob for free).

false | true                       # pipefail is off: the last program's status.
print $?

try                                # nounset: an unknown name is an error.
  print $nothing_here
except NameError as e
  print $e
```

```output
x{a,b}y
['xay' 'xby']
a.py sub/b.py sub/deep/c.py
*.py
0
name 'nothing_here' is not defined (and there's no environment variable nothing_here)
```
