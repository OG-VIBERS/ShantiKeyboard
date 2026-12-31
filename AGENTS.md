# Repository Guidelines

## What this repo is

Shanti Keyboard is a Linux-only fork of OpenBangla Keyboard focused on GNOME
and IBus. It ships a GNOME IBus Flatpak (`org.shanti.ShantiIbus`) built on the
GNOME 51 runtime. Windows and macOS are out of scope. Fcitx-specific code and
workflows live on the separate `fcitx-support` branch.

Active development happens on `develop`; public beta releases are cut from
`beta`. Release tags match `shanti-alpha.*` (prereleases) and `shanti-beta.*`
(public beta / latest releases). The canonical repository is
<https://github.com/OG-VIBERS/ShantiKeyboard>.

## Repository map

| Path | Role |
|---|---|
| `crates/shanti-config` | QSettings INI reader/writer for `~/.config/Shanti/Shanti.conf`. |
| `crates/shanti-paths` | XDG/data discovery, bundled-vs-user data dir, one-time legacy migration. |
| `crates/shanti-keysyms` | Single-sourced keysym → riti virtual-key table. |
| `crates/shanti-core` | Engine state machine, settings application, XKB name table. |
| `crates/shanti-layout` | Layout JSON model, base91 + zstd image decode. |
| `crates/shanti-desktop` | Host IBus integration file actions (component, launcher, systemd drop-in). |
| `crates/shanti-gui` | GTK4/libadwaita app, installed as `shanti-gui`. |
| `crates/shanti-ibus` | Rust libibus shell (`ibus-engine-shanti`) that renders `shanti-core`. |
| `src/engine/riti/` | Upstream engine submodule (Rust). |
| `data/` | Layouts, dictionary, suffix, regex, icons, desktop/metainfo/IBus templates. |
| `tools/` | `build.sh` (Flatpak bundle helper), `flatpak/` (manifests and guide). |
| `docs/` | Documentation index, rewrite plan, checklist, gap register, wiki. |
| `.github/workflows/` | `ci.yml` (build + smoke test), `release.yml` (tag release). |

There is no C++ left: the libibus shell is the Rust `shanti-ibus` crate. The
Qt frontend (`src/frontend/`), `src/shared/`, the CMake build and
`src/platform/` are deleted. See `docs/STATUS.md` for the full gap register.

## Naming and invariants (do not break)

- Binaries: `shanti-gui`, `ibus-engine-shanti`.
- IBus bus/component: `org.freedesktop.IBus.Shanti`; engine name `Shanti`.
- Flatpak app: `org.shanti.ShantiIbus`.
- Settings: `~/.config/Shanti/Shanti.conf` (QSettings `("Shanti", "Shanti")` INI).
- User data: `~/.local/share/shanti-keyboard`; build cache: `~/.cache/shanti-keyboard`.
- Release bundles: `shanti-ibus-<arch>.flatpak` with checksum and provenance attestation.
- Preserve legacy `openbangla*` data migration.
- Flatpak is the only supported build and installation path; do not reintroduce a portable source installer or uninstaller.
- CLI affordances `shanti-gui --version` and `--check-data` must keep working.

## Submodules

`src/engine/riti` is a build dependency. Initialize it after a fresh clone and
update it recursively:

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

Developer wrapper (builds `dist/shanti-ibus-<arch>.flatpak`; `--install` also
installs it for the current user):

```bash
bash tools/build.sh
bash tools/build.sh --install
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

Repeat for `shanti-layout`, `shanti-core`, `shanti-desktop`, `shanti-ibus`;
the std-only crates (`shanti-config`, `shanti-paths`, `shanti-keysyms`) use the
same commands. GUI smoke checks use `GTK_A11Y=none` with `--version` and
`--check-data`.

The engine is built with Cargo and links the host libibus through a
hand-written FFI shell (`crates/shanti-ibus/src/ffi.rs`); there is no CMake or
Corrosion build and no C ABI layer.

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
"Back up and continue" flow, missing health check, and the Arabic→Shanti
mapping defect.

## Do-not list

- Do not change the installed contract paths or the Flatpak app/runtime contract.
- Do not write to system paths; keep installs under the user's home.
- Do not commit build output, credentials or machine-specific configuration.
- Do not reintroduce Qt or Fcitx into this branch.
- Do not use emojis in code or docs unless asked.

## Releases

Pushing a `shanti-alpha.*` or `shanti-beta.*` tag builds x86_64 and aarch64
IBus Flatpak bundles with checksums and provenance attestations, publishes the
signed OSTree repository, and attaches the bundles to a GitHub release
(`shanti-alpha.*` as a prerelease; `shanti-beta.*` as a full/latest release).
Release preparation updates `CHANGELOG.md`, `.github/release-notes.md`,
`data/org.shanti.ShantiKeyboard.metainfo.xml`, and `release-tag.txt`;
`version.txt` remains at the inherited upstream version.

## Conventions

- Use concise imperative commit subjects.
- Always commit and push the latest changes when wrapping up work in this repository.
- Keep user-local installs under the user's home; do not write to system paths.
- Do not commit build output, credentials or machine-specific configuration.