#!/usr/bin/env bash
set -Eeuo pipefail

UUID="shanti-indicator@shanti.org"
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"
SRC_DIR="$ROOT_DIR/extensions/$UUID"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
DEST_DIR="$DATA_HOME/gnome-shell/extensions/$UUID"

die() {
    printf 'Error: %s\n' "$*" >&2
    exit 1
}

[[ -d "$SRC_DIR" ]] || die "Extension source directory not found: $SRC_DIR"
command -v glib-compile-schemas >/dev/null 2>&1 || die "glib-compile-schemas is required."

mkdir -p "$(dirname -- "$DEST_DIR")"
rm -rf -- "$DEST_DIR"
cp -a -- "$SRC_DIR" "$DEST_DIR"
rm -f -- "$DEST_DIR/schemas/gschemas.compiled"

glib-compile-schemas --strict "$DEST_DIR/schemas"

printf 'Installed %s to %s\n' "$UUID" "$DEST_DIR"
printf 'Enable it with:\n  gnome-extensions enable %s\n' "$UUID"
