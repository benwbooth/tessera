# Source after any system command-not-found hook in ~/.zshrc.
command_not_found_handler() {
    if ! command -v nix-command-not-found >/dev/null 2>&1; then
        print -ru2 -- "zsh: $1: command not found"
        return 127
    fi
    if [[ -o interactive ]]; then
        command nix-command-not-found -- "$@"
    else
        print -ru2 -- "zsh: $1: command not found"
        return 127
    fi
}
