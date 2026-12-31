# Development — Shanti Keyboard

Active development happens on `develop`, and public beta releases are cut from
`beta`. Flatpak is the only
supported build and distribution format.

## Flatpak (primary build target)

The production artifact is the GNOME IBus Flatpak, built by CI for x86_64
and aarch64 and released through GitHub Releases. Build it locally with:

```sh
flatpak-builder --user --install --force-clean \
  --default-branch=stable \
  /tmp/shanti-ibus-build tools/flatpak/shanti-ibus.yml
```

See [the Flatpak guide](../../tools/flatpak/README.md) for building,
installing, upgrading and removing the Flatpak bundle.

## Flatpak build wrapper

`tools/build.sh` is the developer-facing entry point. It requires
`flatpak` and `flatpak-builder`, adds the user Flathub remote if needed, and
writes `dist/shanti-ibus-<arch>.flatpak`:

```bash
git pull --recurse-submodules
bash tools/build.sh
```

Build and install for the current user:

```bash
bash tools/build.sh --install
```

Useful options:

```bash
bash tools/build.sh --arch aarch64
bash tools/build.sh --package
bash tools/build.sh --state-dir /tmp/shanti-state --build-dir /tmp/shanti-build
```

`--package` is the default action. The wrapper always uses
`--disable-rofiles-fuse` for compatibility with sandboxed build environments.
Build state defaults to `${XDG_CACHE_HOME:-$HOME/.cache}/shanti-keyboard`; to
force a clean build, remove only that project cache directory, not the installed
application or user data:

```bash
rm -rf "${XDG_CACHE_HOME:-$HOME/.cache}/shanti-keyboard/build"
```

## Testing

CI builds the Flatpak on x86_64 and aarch64 and smoke-tests each bundle
(GUI startup, version and data checks). The workflows call `flatpak-builder`
directly; `tools/build.sh --help` is checked in CI to catch wrapper breakage.

The Rust crates are checked the same way the manifest does, inside the GNOME
SDK so the GTK4/libadwaita pkg-config files resolve:

```sh
flatpak run --user org.gnome.Sdk//51 sh -c '
  cd "$PWD" &&
  cargo fmt --check --manifest-path crates/shanti-gui/Cargo.toml &&
  cargo test --locked --manifest-path crates/shanti-gui/Cargo.toml &&
  cargo clippy --locked --manifest-path crates/shanti-gui/Cargo.toml \
    --all-targets -- -D warnings'
```

Repeat the same three commands for each crate that needs the SDK
(`crates/shanti-layout`, `crates/shanti-core`, `crates/shanti-desktop`). The
remaining crates (`shanti-config`, `shanti-paths`, `shanti-keysyms`) are
std-only and can be checked the same way. The Flatpak manifest runs the
`shanti-gui` and `shanti-layout` checks during the build.

These are build and packaging checks. They do not replace testing on a real
desktop. For input-method changes, test at minimum:
- GUI startup and settings persistence.
- IBus registration and actual Bengali typing in a host application.
- actual Bengali typing through IBus in a real GNOME session.
- Logout/login or reboot persistence where user-service configuration changes.
- Setup, conflict refusal, recovery and removal for the GNOME IBus Flatpak integration.

For Flatpak work, follow [the IBus Flatpak guide](../../tools/flatpak/README.md). Do not treat a successful bundle build as proof that host IBus integration works.

## Release workflow

The release workflow is configured for tags matching `shanti-alpha.*` and
`shanti-beta.*`. It builds signed-update-ready IBus Flatpak bundles for x86_64
and aarch64, generates checksums and provenance attestations, publishes the
signed OSTree repository, then attaches the bundles and install descriptors to a
GitHub release (`shanti-alpha.*` tags are marked as prereleases; `shanti-beta.*`
tags publish as full/latest public releases). The hosted repository is live; see
the [Flatpak guide](../../tools/flatpak/README.md).