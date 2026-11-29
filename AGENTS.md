# Repository Guidelines

## What this repo is

Shanti Keyboard is a Linux-only fork of OpenBangla Keyboard focused on GNOME
and IBus. It ships a GNOME IBus Flatpak (`org.shanti.ShantiIbus`) built on the
GNOME 51 runtime. Windows and macOS are out of scope. Fcitx-specific code and
workflows live on the separate `fcitx-support` branch.

Development happens on `rust-rewrite`; `develop` is the release branch. Release
tags match `shanti-alpha.*`.

## Repository map

| Path | Role |
|---|---|
| `crates/shanti-config` | QSettings INI reader/writer for `~/.config/Shanti/Shanti.conf`; C ABI is read-only. |
| `crates/shanti-paths` | XDG/data discovery, bundled-vs-user data dir, one-time legacy migration. |
| `crates/shanti-keysyms` | Single-sourced keysym → riti virtual-key table. |
| `crates/shanti-core` | Engine state machine, settings application, C ABI, XKB name table. |
| `crates/shanti-layout` | Layout JSON model, base91 + zstd image decode. |
| `crates/shanti-desktop` | Host IBus integration file actions (component, launcher, systemd drop-in). |
| `crates/shanti-gui` | GTK4/libadwaita app, installed as `shanti-gui`. |
| `src/engine/ibus/` | C++ libibus shell (`ibus-engine-shanti`) that renders `shanti-core`. |
| `src/engine/riti/` | Upstream engine submodule (Rust). |
| `src/platform/` | Small Rust platform crate; `include/platform.h` is cbindgen-generated. |
| `data/` | Layouts, dictionary, suffix, regex, icons, desktop/metainfo/IBus templates. |
| `tools/` | `build.sh`, `install.sh`, `uninstall.sh`, `portable/`, `flatpak/`. |
| `docs/` | Documentation index, rewrite plan, checklist, gap register, wiki. |
| `.github/workflows/` | `ci.yml` (build + smoke test), `release.yml` (tag release). |

The only remaining C++ is the libibus shell. The Qt frontend (`src/frontend/`)
and `src/shared/` are deleted. See `docs/STATUS.md` for the full gap register.

## Naming and invariants (do not break)

- Binaries: `shanti-gui`, `ibus-engine-shanti`.
- IBus bus/component: `org.freedesktop.IBus.Shanti`; engine name `Shanti`.
- Flatpak app: `org.shanti.ShantiIbus`.
- Settings: `~/.config/Shanti/Shanti.conf` (QSettings `("Shanti", "Shanti")` INI).
- User data: `~/.local/share/shanti-keyboard`; build cache: `~/.cache/shanti-keyboard`.
- Release bundles: `shanti-ibus-<arch>.flatpak` with checksum and provenance attestation.
- Preserve legacy `openbangla*` migration and uninstall references marked as legacy.
- The uninstall allowlist is a compatibility contract; do not change it.
- CLI affordances `shanti-gui --version` and `--check-data` must keep working.

## Submodules

`src/engine/riti` and `cmake/corrosion-rs` are build dependencies. Initialize
them after a fresh clone and update them recursively:

```bash
git pull --recurse-submodules
# or after a fresh clone:
git submodule update --init --recursive
```

## Build and verify

Flatpak is the primary build and distribution format:

```bash
flatpak-builder --user --install --force-clean \
  --default-branch=stable \
  /tmp/shanti-ibus-build tools/flatpak/shanti-ibus.yml
```

Source-build fallback (development only):

```bash
bash tools/build.sh --backend ibus
bash tools/build.sh --backend ibus --package   # ./dist, no install
```

Rust checks run inside the GNOME 51 SDK so GTK4/libadwaita pkg-config resolves:

```sh
flatpak run --user org.gnome.Sdk//51 sh -c '
  cd "$PWD" &&
  cargo fmt --check --manifest-path crates/shanti-gui/Cargo.toml &&
  cargo test --locked --manifest-path crates/shanti-gui/Cargo.toml &&
  cargo clippy --locked --manifest-path crates/shanti-gui/Cargo.toml \
    --all-targets -- -D warnings'
```

Repeat for `shanti-layout`, `shanti-core`, `shanti-desktop`; the std-only
crates (`shanti-config`, `shanti-paths`, `shanti-keysyms`) use the same
commands. GUI smoke checks use `GTK_A11Y=none` with `--version` and
`--check-data`.

Manual CMake builds are for diagnosing the build system: enable IBus, build out
of tree with Ninja, and never build from the source directory. Requirements:
Linux, CMake ≥ 3.18, Ninja, Rust/Cargo, GTK4/libadwaita, libzstd and IBus
development files. There is no Qt dependency and no `BUILD_FRONTEND` option.

## Generated headers

`src/platform/include/platform.h` is cbindgen-generated and must not be edited
by hand. Regenerate from `src/platform` with:

```bash
cbindgen --config cbindgen.toml --output include/platform.h
```

## Definition of done

- `cargo fmt --check`, `cargo test` and `cargo clippy --all-targets -- -D warnings` pass for every touched crate.
- Engine-visible changes are tested by typing Bangla through IBus in a real GNOME session; CI cannot verify input delivery.
- User-visible changes update `CHANGELOG.md` and the relevant `docs/` page.
- New gaps or dropped features are recorded in `docs/STATUS.md`, not restated per page.

## Documentation rules

- Public docs live in `docs/` (index: `docs/README.md`); user guides are in `docs/wiki/`.
- `docs/STATUS.md` is the single gap/dropped register. Link to it; do not duplicate it.
- Update docs, `CHANGELOG.md` and `docs/STATUS.md` in the same commit as the change.
- Keep `README.adoc` and `README.bn.adoc` in sync.

## Known gaps

Tracked with file references in `docs/STATUS.md` (G1–G12), including: no
StatusNotifier tray item, top-bar position not re-applied, missing
"Back up and continue" flow, missing health check, the C++ libibus shell, the
Arabic→Shanti mapping defect, and the read-only `shanti-config` C ABI.

## Do-not list

- Do not edit generated `src/platform/include/platform.h` by hand.
- Do not change the uninstall allowlist or installed contract paths.
- Do not write to system paths; keep installs under the user's home.
- Do not commit build output, credentials or machine-specific configuration.
- Do not reintroduce Qt or Fcitx into this branch.
- Do not use emojis in code or docs unless asked.

## Releases

Pushing a `shanti-alpha.*` tag builds x86_64 and aarch64 IBus Flatpak bundles
with checksums and provenance attestations, publishes the signed OSTree
repository, and attaches the bundles to a GitHub prerelease. Release
preparation updates `CHANGELOG.md` and `release-tag.txt`; `version.txt` remains
at the inherited upstream version.

## Conventions

- Use concise imperative commit subjects.
- Always commit and push the latest changes when wrapping up work in this repository.
- Keep user-local installs under the user's home; do not write to system paths.
- Do not commit build output, credentials or machine-specific configuration.