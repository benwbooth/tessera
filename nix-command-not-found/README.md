# nix-command-not-found

A Rust command-not-found resolver. It is **built into bensh** and **into
Tessera** (for the zsh and bash panes it starts); the same code also builds a
**standalone binary** for zsh/bash used outside Tessera.

It searches the local nix-index database for exact executable/symlink matches
under `/bin`, opens a small terminal dropdown (keyboard and mouse), and runs
the exact missing command via:

```sh
nix run --impure --expr '<generated>' selected -- ORIGINAL_ARGUMENTS
```

The generated expression selects the matching output (`.bin` for split
packages, otherwise `.out`) and overrides its `meta.mainProgram` with the
missing command, so secondary executables work: an `xzcat` from `nixpkgs#xz`
even though that package launches `xz` by default.

Arguments are passed directly, including empty arguments, spaces and shell
metacharacters. No shell command string is evaluated. Standard input, output,
errors, environment and working directory are inherited. The selector reads
and draws on `/dev/tty`, so pipes and redirections still work.

**Nix run behavior:** the expression is evaluated against your current
`nixpkgs` flake (`builtins.getFlake "nixpkgs"`), so the index and the flake
should refer to compatible revisions. Packages absent from the flake or
without a runnable program fail as Nix reports them. `--impure` is required
for the flake lookup.

## Where it runs

| Where | How |
|---|---|
| **bensh** | Linked in. Nothing to install or source. `TESSH_COMMAND_NOT_FOUND=0` disables it. |
| **Tessera** (zsh, bash panes) | Built in as `tessera command-not-found`; Tessera's shell integration installs the hook for its panes automatically. Nothing to install. |
| **zsh/bash elsewhere** | The standalone binary plus the hooks below. |

In Tessera the shell hooks are only installed where the user hasn't already
defined `command_not_found_handle`/`command_not_found_handler`, so your own
handler still wins.

## Build and enable

From the Tessera repository:

```sh
cargo build --release -p nix-command-not-found
install -Dm755 target/release/nix-command-not-found ~/.local/bin/nix-command-not-found
# Or the Nix package: a static (musl) single file that runs anywhere.
nix build .#nix-command-not-found
```

`nix-locate`, a populated nix-index database, and flake-enabled `nix` must be
available. Run `nix-index` to create a database or configure nix-index-database.
`NIX_INDEX_DATABASE` is honored by nix-locate. The index and your `nixpkgs` flake
should refer to compatible revisions.

For zsh/bash **outside Tessera**, source the appropriate hook **after** system
command-not-found configuration:

```sh
# ~/.bashrc
source /path/to/tessera/nix-command-not-found/shell/bash.sh
# ~/.zshrc
source /path/to/tessera/nix-command-not-found/shell/zsh.zsh
```

For the Nix package, hooks are under
`$out/share/nix-command-not-found/{bash.sh,zsh.zsh}`. In Home Manager, install
`packages.${system}.nix-command-not-found`, then source its hook in
`programs.bash.initExtra` / `programs.zsh.initContent`. Disable competing
command-not-found integration, or ensure these hooks are sourced last.

Bensh scripts and background commands keep their ordinary command-not-found
behavior. Bash/Zsh hooks also skip noninteractive scripts. A foreground
controlling terminal is required; the picker never opens on a background job
or consumes pipeline input for selection.

## Selection and history

The picker is a small menu in MS-DOS Editor's style: a square box, the
title (and the typed filter) in the top border, the packages below with the
selected row a solid highlighted bar, and the count and keys in the bottom
border, MS-DOS Editor style: black on gray, the chosen row white on black, a
shadow beside it. It is only as tall and as wide as its items.

- Type to filter package names (case-insensitive substring).
- Keyboard: Up/Down or Tab/Shift-Tab, Ctrl-N/Ctrl-P, PgUp/PgDn, Home/End;
  Enter runs; Backspace deletes; Ctrl-U clears; Ctrl-W deletes a word;
  Delete clears; Escape or Ctrl-C/G cancels with status 130.
- Mouse: scroll moves; click a row to highlight, click again to run.
- `▲`/`▼` on the border show that the list scrolls.

**Remembered.** The package you pick runs that command from then on without
the menu: a dim line says which (`cowsay ← nixpkgs#cowsay`). To change it:

```sh
nixpick cowsay [args]      # the menu again (last pick marked ★ last); the new pick runs and is remembered
nixpick --forget cowsay    # forget it: the menu shows next time
```

`nixpick` is a builtin in bensh and a function in Tessera's bash and zsh;
elsewhere it is `nix-command-not-found --pick` / `--forget`.

**Resetting.** In the picker, `Ctrl-R` forgets the current command's default
(back to alphabetical) without leaving it. Outside the picker:

```sh
nix-command-not-found --reset cowsay    # forget one command's picks
nix-command-not-found --reset           # forget every command
nix-command-not-found --list            # command<TAB>pick
nix-command-not-found --list cowsay     # every remembered pick for cowsay
nix-command-not-found --ask cowsay      # show the menu next time
```

**Notebook cells.** A cell runs in the pane's shell, so a picker opened there
is that shell's: answer it in the pane's terminal card once, and it runs
without asking from then on (including in cells).

History is stored in
`${XDG_STATE_HOME:-$HOME/.local/state}/nix-command-not-found/history.json`.
It records package selections, never arguments. Writes are locked and atomic.
Choices are remembered when accepted, even if Nix subsequently fails. Stale
choices are only shown when they are still present in the current index query.
Unknown commands and index errors return 127. After selection, the handler
replaces itself with Nix, preserving the program's exit status and signals.

## Verification

```sh
cargo test -p nix-command-not-found
nix develop --command cargo build -p bensh
cargo build -p nix-command-not-found
# The Nix package is a static (musl) single file:
nix build .#nix-command-not-found && file result/bin/nix-command-not-found
# Built into Tessera too (no window; answers and exits):
target/debug/tessera command-not-found --help
ben lang build nix-command-not-found/tests/terminal_integration.ben -o /tmp/nix_cnf_terminal_integration && /tmp/nix_cnf_terminal_integration --live
```

The PTY checks use real interactive Bash, Zsh and Bensh with deterministic Nix
fixtures for argument boundaries, exit status, MRU ordering, history reset,
pipelines, output redirection and cancellation. `--live` additionally searches
the actual nix-index database and runs `hello` and `xzcat` (a secondary
executable from `nixpkgs#xz`) with arguments. Bensh's checks also run with the
standalone binary removed from `PATH`, since its picker is linked in.
