#!/usr/bin/env bash
# Makes packaging/icons/breeze-icons.tar.xz: the Breeze icon themes (breeze,
# breeze-dark) exactly as the Linux desktop has them, for the builds whose
# platform has none (macOS, Windows). Built by Nix from /etc/nixos's nixpkgs
# (KDE's source release leaves breeze-dark, the 24 px sizes and index.theme
# to its CMake build, so the built package is what gets shipped).
#   packaging/icons/make-breeze-icons.sh [flake to take nixpkgs from]
set -euo pipefail
cd "$(dirname "$0")"
pkg=$(nix build --no-link --print-out-paths --inputs-from "${1:-/etc/nixos}" nixpkgs#kdePackages.breeze-icons)
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime=@0 --mode=u+w \
    -C "$pkg/share/icons" -cJf breeze-icons.tar.xz breeze breeze-dark
echo "breeze-icons.tar.xz from $(basename "$pkg"): $(du -h breeze-icons.tar.xz | cut -f1)"
