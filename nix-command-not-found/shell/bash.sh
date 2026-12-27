# Source after any system command-not-found hook in ~/.bashrc.
command_not_found_handle() {
    if ! command -v nix-command-not-found >/dev/null 2>&1; then
        printf 'bash: %s: command not found\n' "$1" >&2
        return 127
    fi
    case $- in
        *i*) command nix-command-not-found -- "$@" ;;
        *) printf 'bash: %s: command not found\n' "$1" >&2; return 127 ;;
    esac
}
