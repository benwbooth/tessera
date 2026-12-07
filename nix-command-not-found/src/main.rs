//! The standalone handler for zsh and bash (tessh and Tessera have it
//! built in).

fn main() {
    let code = nix_command_not_found::cli(std::env::args_os().skip(1));
    std::process::exit(code);
}
