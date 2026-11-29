#!/usr/bin/env bash
set -Eeuo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"
MANIFEST="$ROOT_DIR/tools/flatpak/shanti-ibus.yml"

ACTION=package
ARCH=""
STATE_DIR=""
BUILD_DIR=""
REPO_DIR=""
DIST_DIR="$ROOT_DIR/dist"

usage() {
    cat <<'EOF'
Usage: tools/build.sh [options]

Build the GNOME IBus Flatpak from source. Flatpak is the only supported
build and installation format.

Options:
  --install            Build the bundle and install it for the current user.
  --package            Build dist/shanti-ibus-<arch>.flatpak (default).
  --arch ARCH          Target architecture: auto, x86_64 or aarch64 (default: auto).
  --state-dir DIR      flatpak-builder state directory.
  --build-dir DIR      flatpak-builder build directory.
  --repo DIR           Local OSTree repository directory (default: flatpak-repo).
  -h, --help           Show this help.
EOF
}

die() {
    printf 'Error: %s\n' "$*" >&2
    exit 1
}

normalize_arch() {
    case "$1" in
        auto|"")
            case "$(uname -m)" in
                x86_64) printf 'x86_64\n' ;;
                aarch64|arm64) printf 'aarch64\n' ;;
                *) die "Unsupported architecture: $(uname -m). Use --arch x86_64 or aarch64." ;;
            esac
            ;;
        x86_64|aarch64) printf '%s\n' "$1" ;;
        *) die "Unsupported architecture: $1. Use x86_64 or aarch64." ;;
    esac
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --install)
            ACTION=install
            shift
            ;;
        --package)
            ACTION=package
            shift
            ;;
        --arch)
            [[ $# -ge 2 ]] || die "--arch requires a value."
            ARCH="$2"
            shift 2
            ;;
        --state-dir)
            [[ $# -ge 2 ]] || die "--state-dir requires a value."
            STATE_DIR="$2"
            shift 2
            ;;
        --build-dir)
            [[ $# -ge 2 ]] || die "--build-dir requires a value."
            BUILD_DIR="$2"
            shift 2
            ;;
        --repo)
            [[ $# -ge 2 ]] || die "--repo requires a value."
            REPO_DIR="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "Unknown option: $1"
            ;;
    esac
done

ARCH="$(normalize_arch "$ARCH")"
CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/shanti-keyboard"
STATE_DIR="${STATE_DIR:-$CACHE_DIR/.flatpak-builder}"
BUILD_DIR="${BUILD_DIR:-$CACHE_DIR/build}"
REPO_DIR="${REPO_DIR:-$ROOT_DIR/flatpak-repo}"

command -v flatpak >/dev/null 2>&1 || die "flatpak is required."
command -v flatpak-builder >/dev/null 2>&1 || die "flatpak-builder is required."

mkdir -p "$STATE_DIR" "$BUILD_DIR" "$REPO_DIR" "$DIST_DIR"
STATE_DIR="$(realpath -m -- "$STATE_DIR")"
BUILD_DIR="$(realpath -m -- "$BUILD_DIR")"
REPO_DIR="$(realpath -m -- "$REPO_DIR")"
DIST_DIR="$(realpath -m -- "$DIST_DIR")"
BUNDLE="$DIST_DIR/shanti-ibus-$ARCH.flatpak"

flatpak remote-add --user --if-not-exists flathub \
    https://dl.flathub.org/repo/flathub.flatpakrepo >/dev/null

printf '==> Building %s Flatpak for %s\n' "org.shanti.ShantiIbus" "$ARCH"
flatpak-builder --user --force-clean --disable-rofiles-fuse \
    --default-branch=stable --arch="$ARCH" \
    --install-deps-from=flathub \
    --repo="$REPO_DIR" --state-dir="$STATE_DIR" \
    "$BUILD_DIR" "$MANIFEST"

rm -f "$BUNDLE"
flatpak build-bundle --arch="$ARCH" "$REPO_DIR" "$BUNDLE" \
    org.shanti.ShantiIbus stable

printf '==> Bundle: %s\n' "$BUNDLE"

if [[ "$ACTION" == install ]]; then
    flatpak install --user --noninteractive --assumeyes "$BUNDLE"
    printf '==> Installed org.shanti.ShantiIbus for the current user.\n'
fi