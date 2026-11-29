# Contributing to this fork

This repository is an experimental Linux-focused fork of OpenBangla Keyboard, rebranded as Shanti Keyboard.

## Scope

Current work targets the GNOME IBus Flatpak and its bundled desktop integration. Flatpak is the only supported build and installation path; `tools/build.sh` wraps `flatpak-builder`. Fcitx-specific work belongs on the `fcitx-support` branch. Windows and macOS support are out of scope.

## Development branch

Use `develop` for current IBus work; it is the only branch. Fcitx-specific
work belongs on `fcitx-support`.

## Testing

For IBus registration, inspect the engine list with:

```bash
ibus list-engine | grep -i -A3 -B2 shanti
```

A manual Cargo build enables the IBus engine and GTK GUI only:

```bash
cargo build --release --manifest-path crates/shanti-ibus/Cargo.toml
cargo build --release --manifest-path crates/shanti-gui/Cargo.toml
```

For Flatpak packaging, build `tools/flatpak/shanti-ibus.yml` and test its host integration in a real GNOME session. A successful bundle build does not prove that Bengali input reaches host applications.

## Documentation

Fork-specific documentation belongs in `docs/` (see `docs/README.md`). Keep
installation and integration instructions specific to this branch's IBus
bundle. Record new gaps or dropped features in `docs/STATUS.md` rather than
restating them in each page.

## Commit messages

Keep commit messages concise and describe the actual change made in this fork.
