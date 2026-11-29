# Shanti Keyboard — Project Status and Gap Register

**Last audited:** 2026-11-29 (commit `0771e01`, tag `shanti-alpha.1.5`).
**Development branch:** `rust-rewrite`. **Release branch:** `develop`.
**Scope of this register:** GNOME + IBus only. Fcitx lives on `fcitx-support`;
Windows and macOS are out of scope.

This is the single source of truth for what is done, what is incomplete, and
what was dropped. Other documents link here instead of restating the lists.

## 1. Verified state

| Area | Fact | Evidence |
|---|---|---|
| Runtime | GNOME 51 (`org.gnome.Platform//51`), not KDE/Qt | `tools/flatpak/shanti-ibus.yml:2-3` |
| GUI | GTK4/libadwaita `shanti-gui` is the production launcher | `crates/shanti-gui/`, `CMakeLists.txt:19-21` |
| Qt | `src/frontend/` and `src/shared/` deleted; no `find_package(Qt5)`; `BUILD_FRONTEND` gone | `CMakeLists.txt:19-27`, `CHANGELOG.md:11` |
| Engine | C++ libibus shell renders `shanti-core`; still present | `src/engine/ibus/main.cpp:19-28` |
| Crates | `shanti-config`, `shanti-paths`, `shanti-keysyms`, `shanti-core`, `shanti-layout`, `shanti-desktop`, `shanti-gui` | `crates/*/Cargo.toml` |
| Distribution | Flatpak-only releases; portable archives retired | `CHANGELOG.md:15`, `tools/install.sh:21-25` |
| Release | `shanti-alpha.1.5` published; `.flatpakref` live | `release-tag.txt`, `.github/release-notes.md` |
| Fcitx | Out of branch scope; only `src/engine/fcitx/shanti.conf` remains | `docs/REWRITE-PLAN.md:8` |
| Settings | `$XDG_CONFIG_HOME/Shanti/Shanti.conf`, QSettings INI | `crates/shanti-paths/src/lib.rs:99-107` |
| Data | `~/.local/share/shanti-keyboard` | `crates/shanti-paths/src/lib.rs:63-66` |
| Binaries | `shanti-gui`, `ibus-engine-shanti` | `tools/flatpak/shanti-ibus.yml:60` |
| App ID | `org.shanti.ShantiIbus` | `tools/flatpak/shanti-ibus.yml:1` |

## 2. Gaps (incomplete / not done)

| ID | Gap | Evidence |
|---|---|---|
| G1 | No StatusNotifier/tray item. `--tray` only hides the bar where a tray exists; on GNOME "Hide this TopBar" can strand the bar with no restore path. | `crates/shanti-gui/src/main.rs:60-69,409-424` |
| G2 | Top-bar position is persisted but never re-applied (GTK4/Wayland); multi-monitor and fractional scaling unverified. | `docs/REWRITE-PLAN.md:18,235` |
| G3 | "Back up and continue" conflict flow is documented but not implemented; `backup_path*` helpers exist unused. | `crates/shanti-gui/src/settings_dialog.rs:465-471`; `crates/shanti-desktop/src/lib.rs:278-294` |
| G4 | "Five-minute health check" is documented but absent. | `docs/wiki/Troubleshooting.md` (Flatpak section) |
| G5 | `shanti-layout::xkb_spec_for_name` duplicates `shanti-core::xkb_spec_for_name` and is unused (dead code). | `crates/shanti-layout/src/lib.rs:231`; `crates/shanti-core/src/xkb.rs:17` |
| G6 | `shanti-config` C ABI is read-only; full QSettings escaping deferred. | `crates/shanti-config/src/lib.rs:124-126` |
| G7 | C++ libibus shell remains (rewrite phase 4 not done). | `src/engine/ibus/main.cpp` |
| G8 | `tools/install.sh` downloads portable archives that are no longer published; current releases are Flatpak-only. | `tools/install.sh:21-25`; `CHANGELOG.md:15` |
| G9 | `tests/flatpak/` is empty; the `package-test.yml` workflow no longer exists. | `tests/flatpak/`, `.github/workflows/` |
| G10 | Arabic→Shanti still types "random" Bangla; keyval normalization and the XKB advert exist, but the mapping is wrong. | `src/engine/ibus/main.cpp:66-114,167-192` |
| G11 | `src/engine/fcitx/` is legacy residue (one `.conf` file). | `src/engine/fcitx/` |
| G12 | Docs previously promised G1/G3/G4 behaviour that the code does not have. | §4 |

## 3. Dropped / unsupported

| ID | Dropped | Replacement / status |
|---|---|---|
| D1 | Qt5 frontend + `src/shared/` | GTK4/libadwaita `shanti-gui` |
| D2 | Fcitx5 support | `fcitx-support` branch |
| D3 | Windows/macOS | Out of scope |
| D4 | Portable release archives | Flatpak bundles only |
| D5 | Bundled Qt runtime + `qt.conf` | GNOME runtime |
| D6 | System-tray icon | Not ported (G1) |
| D7 | Absolute top-bar placement | Persisted only (G2) |
| D8 | Qt QSS light/dark themes | libadwaita + `StyleManager` |
| D9 | `BUILD_FRONTEND` CMake option | Removed |
| D10 | `Qt5::Network` / `Qt5::Svg` link deps | Dropped |
| D11 | `package-test.yml` workflow | `ci.yml` + `release.yml` |
| D12 | Prebuilt portable installer path | Source-build fallback (G8) |

## 4. Documentation-vs-code mismatches

These were corrected in the documentation rewrite; the code behaviour is
unchanged and tracked above.

| Claim | Reality | Register ID |
|---|---|---|
| "Back up and continue" when an IBus override blocks setup | No backup flow in the GTK panel; setup fails with the conflicting path | G3 |
| "Five-minute health check" monitors registration | No periodic health check exists | G4 |
| Portable installer bundles Qt | No Qt anywhere; GTK4/libadwaita runtime | D1, D5 |
| Releases include portable archives | Flatpak-only | D4, D12 |

## 5. Data files that still contradict the docs

Recorded here, **not edited** by the documentation rewrite:

| File | Stale value | Should be |
|---|---|---|
| `data/org.shanti.ShantiKeyboard.metainfo.xml:21` | `shanti-alpha.1.4` | current release tag |
| `UPDATES.json:5` | `latest-version: 3.0.0` | current release tag |

## 6. Out of scope

- Fcitx5 implementation and validation (`fcitx-support`).
- Windows and macOS.
- Rendering the exact Shanti key map inside GNOME's own layout viewer (needs a
  host-side XKB install).
- XKB variants for fixed layouts other than Probhat (none exist in
  `xkeyboard-config`).