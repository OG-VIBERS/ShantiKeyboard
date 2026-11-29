# Architecture — Shanti Linux Fork

Shanti Keyboard is a Linux-focused fork of [OpenBangla Keyboard](https://github.com/OpenBangla/OpenBangla-Keyboard). It currently targets GNOME and IBus. The GNOME IBus Flatpak (`org.shanti.ShantiIbus`) is the only supported distribution; source builds via `tools/build.sh` are a development fallback.

## Retained vs rewritten

The fork does **not** reimplement the Bangla engine. It keeps the upstream
`riti` Rust engine and the shipped data, and replaces the C++/Qt5 application,
settings/path helpers and build glue with Rust crates.

| Retained from upstream | Rewritten in this fork |
|---|---|
| `riti` engine submodule (`src/engine/riti/`) | Settings store: `shanti-config` |
| Layouts, dictionary, suffix, regex, autocorrect, font (`data/`) | Path/XDG discovery: `shanti-paths` |
| IBus component/engine names and `--ibus` contract | Keysym tables: `shanti-keysyms` |
| QSettings INI format and CLI flags | Engine state machine: `shanti-core` |
| User-local install model and uninstall allowlist | Layout model/image decode: `shanti-layout` |
| — | Host IBus integration: `shanti-desktop` |
| — | GUI: `shanti-gui` (GTK4/libadwaita, replaces Qt5) |
| — | IBus shell reduced to libibus plumbing (`src/engine/ibus/main.cpp`) |

Deleted: the Qt5 frontend (`src/frontend/`) and `src/shared/`. Moved off this
branch: Fcitx5 (`fcitx-support`). See [Project Status](../STATUS.md) for the
full gap register.

## Delivery paths

### IBus-only Flatpak (primary distribution)

The developer-built Flatpak manifest is `tools/flatpak/shanti-ibus.yml`, with app ID `org.shanti.ShantiIbus`. It includes the GUI and IBus engine. Its GUI settings and layout data live in the Flatpak's sandboxed data/config locations. Download bundles from [GitHub Releases](https://github.com/hasanmuammar/OpenBangla-Keyboard-Shanti/releases) or build locally with Flatpak Builder.

### Source-build fallback

- `tools/build.sh` builds the IBus engine from source and installs to `~/.local`; this is a source-build fallback for development and local builds, not the recommended installation path.
- `tools/portable/common.sh` defines paths and shared helpers.
- `tools/portable/environment.sh` selects the backend and build environment.
- `tools/portable/build.sh` configures, compiles and stages the application.
- `tools/portable/bundle-runtime.sh` collects runtime libraries and required modules.
- `tools/portable/install.sh` installs files and registers desktop/input-method resources.
- `tools/uninstall.sh` removes the user-local installation; user data is preserved unless the corresponding purge option is requested.

The default prefix is `~/.local`. Bundled runtime libraries are placed under `~/.local/lib/shanti`; build and staging state is kept under the XDG cache directory. The source-build installer uses IBus.

The source-build installation registers an IBus user component and configures the user service environment so the host IBus daemon can discover it.

## Build and validation boundaries

CI builds the IBus Flatpak for x86_64 and aarch64 as downloadable artifacts; tagged alpha releases attach direct-download Flatpak bundles, with checksums and provenance attestations. Passing build/package workflows do not prove real desktop input, setup recovery, reboot persistence or cross-distribution compatibility.

The IBus Flatpak is published both as a signed OSTree repository (install via `shanti-ibus.flatpakref`) and as direct-download bundles, and releases are Flatpak-only — the portable archives are no longer published as release assets (older pre-releases still carry them). Bundles and install descriptors are listed on the [GitHub Releases](https://github.com/hasanmuammar/OpenBangla-Keyboard-Shanti/releases) page. See [Installation](Installation.md), [Development](Development.md), and the [Flatpak guide](../../tools/flatpak/README.md).

## Rust crates and the C++ boundary

`crates/` holds the Rust workspace: `shanti-config` (QSettings INI store),
`shanti-paths` (XDG/data discovery and legacy migration), `shanti-keysyms`
(single-sourced keysym table), `shanti-core` (engine state machine and C ABI),
`shanti-layout` (layout JSON model and image decoding), `shanti-desktop`
(host IBus integration file actions) and `shanti-gui` (GTK4/libadwaita app).

The only remaining C++ is `src/engine/ibus/main.cpp`, a libibus shell that
renders `shanti-core` decisions. `src/engine/riti` is the upstream engine
submodule. The Qt frontend (`src/frontend/`) and `src/shared/` are retired.

See [Project Status](../STATUS.md) for what is incomplete or dropped.

## External projects

The project integrates with [IBus](https://github.com/ibus/ibus), [GTK4/libadwaita](https://github.com/GNOME/libadwaita), [CMake](https://github.com/Kitware/CMake), [Corrosion](https://github.com/corrosion-rs/corrosion), and [Zstandard](https://github.com/facebook/zstd). Toolbx, Distrobox, Podman and Docker are supported options for isolated source builds.
