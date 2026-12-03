#!/usr/bin/env bash
# Makes breeze-icons.rcc (a Qt resource file) from breeze-icons.tar.xz, for
# Windows: there the themes go as one file beside tessera.exe, not as a
# hundred thousand files once their links are copied out. Tessera registers
# it at :/tessera-icons and searches it first (include/bundled_fonts.h).
#   packaging/icons/make-breeze-rcc.sh OUT.rcc [RCC]   (RCC: Qt's rcc tool)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${1:?usage: make-breeze-rcc.sh OUT.rcc [RCC]}")
rcc=${2:-$(command -v rcc || echo /usr/lib/qt6/libexec/rcc)}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tar -xJf "$here/breeze-icons.tar.xz" -C "$work"
cd "$work"
{
  echo '<RCC><qresource prefix="/">'
  # (-L: the links' targets, as files of their own.)
  find -L breeze breeze-dark -type f | LC_ALL=C sort | sed 's|.*|<file>&</file>|'
  echo '</qresource></RCC>'
} > icons.qrc
"$rcc" --binary --compress-algo zlib -o "$out" icons.qrc
echo "$(basename "$out"): $(du -h "$out" | cut -f1)" >&2
