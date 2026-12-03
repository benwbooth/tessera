#!/usr/bin/env bash
# Fills a folder with the fonts Tessera bundles on macOS (and Windows):
# the ones the Linux desktop it's made on has through fontconfig, from the
# same releases nixpkgs packages (nerd-fonts v3.5.0, Inter 4.1).
#
#   packaging/macos/fetch-fonts.sh Tessera.app/Contents/Resources/fonts
#
# Downloads are kept in $TESSERA_FONT_CACHE (default ~/.cache/tessera-fonts)
# and checked against the pinned sha256s below.
set -euo pipefail

dest=${1:?usage: fetch-fonts.sh DEST_DIR}
cache=${TESSERA_FONT_CACHE:-$HOME/.cache/tessera-fonts}
mkdir -p "$dest/licenses" "$cache"

nf=https://github.com/ryanoasis/nerd-fonts/releases/download/v3.5.0
# archive | url | sha256 | files to take from it
sources=(
  "SourceCodePro.tar.xz|$nf/SourceCodePro.tar.xz|876deff02b4f21c4ba02da1dbf2c384e1d6113326ea777e7537d2a54029da3e6|SauceCodeProNerdFontMono-Regular.ttf SauceCodeProNerdFontMono-Bold.ttf SauceCodeProNerdFontMono-Italic.ttf SauceCodeProNerdFontMono-BoldItalic.ttf"
  "UbuntuMono.tar.xz|$nf/UbuntuMono.tar.xz|e90f9a753ed4ba6266dbb59c2383885b568985514060917029f90e48606bbd2c|UbuntuMonoNerdFont-Regular.ttf UbuntuMonoNerdFont-Bold.ttf UbuntuMonoNerdFont-Italic.ttf UbuntuMonoNerdFont-BoldItalic.ttf"
  "NerdFontsSymbolsOnly.tar.xz|$nf/NerdFontsSymbolsOnly.tar.xz|b7ef2283462b435f1fe91d729dc412d5dbe34269dd2c7f4e1d803e4105c8d883|SymbolsNerdFontMono-Regular.ttf"
  "Inter-4.1.zip|https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip|9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e|InterVariable.ttf InterVariable-Italic.ttf"
)

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

for s in "${sources[@]}"; do
  IFS='|' read -r name url sum files <<<"$s"
  archive="$cache/$name"
  if [ ! -f "$archive" ] || [ "$(sha256 "$archive")" != "$sum" ]; then
    echo "fetch-fonts: downloading $name" >&2
    curl -fsSL --retry 3 -o "$archive.part" "$url"
    got=$(sha256 "$archive.part")
    if [ "$got" != "$sum" ]; then
      echo "fetch-fonts: $name: sha256 $got, expected $sum" >&2
      rm -f "$archive.part"
      exit 1
    fi
    mv "$archive.part" "$archive"
  fi
  out="$work/$name.d"
  mkdir -p "$out"
  case "$name" in
    *.tar.xz) tar -xJf "$archive" -C "$out" ;;
    *.zip) unzip -q -o "$archive" -d "$out" ;;
  esac
  for f in $files; do
    src=$(find "$out" -name "$f" -not -path '*/extras/*' | head -1)
    [ -n "$src" ] || { echo "fetch-fonts: $f not in $name" >&2; exit 1; }
    install -m644 "$src" "$dest/$f"
  done
  base=${name%.tar.xz}; base=${base%.zip}
  find "$out" -maxdepth 2 \( -iname 'LICEN[CS]E*' -o -iname 'OFL*' \) -type f | while read -r lic; do
    install -m644 "$lic" "$dest/licenses/$base-$(basename "$lic")"
  done
done
echo "fetch-fonts: $(ls "$dest" | grep -c -E '\.(ttf|otf|ttc)$') fonts in $dest" >&2
