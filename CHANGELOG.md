# Change Log
## shanti-beta.1

* **Aligned `GPL-3.0-or-later` license metadata and expanded upstream credits.** Updated all 8 `crates/*/Cargo.toml` manifests to `GPL-3.0-or-later`, expanded the About dialog with full upstream attribution (ShantiMobile, OpenBangla Keyboard, `riti`, `okkhor`, OmicronLab Avro, Abdullah Al Mahmud for Kyo, HermitDave FrequencyWords, Kalpurush, and GTK4/libadwaita/IBus/Rust crates), and synced `README.adoc` and `README.bn.adoc`.

* **Polished the desktop Layout Viewer and added fixed-layout Bangla parity tests.** Keycaps now use `Kalpurush, Sans` font fallback so Arabic glyphs render cleanly; Reph (`র্`) draws a Cairo vector stroke over a dotted circle, ZWNJ (`\u200C`) draws a left-right divider icon, and ZWJ (`\u200D`) displays a clear `ZWJ` label. Added `crates/shanti-core/tests/fixed_parity.rs` verifying `AutoVowelForm`, `AutoChandraPos`, `OldReph`, `TraditionalKar`, and `OldKarOrder` against `Probhat.json` and `UniBijoy.json`.

* **Added Arabic language support (`Kyo (Arabic)` phonetic and `Arabic Standard` PC 101 fixed layouts, disabled by default).** Bundled `data/kyo.json` (credit: Abdullah Al Mahmud) and `data/Arabic_Standard.json` (with full AltGr layer for Western digits, tashkeel/harakat, tatweel, and extended Arabic letters), added `LayoutKind::Kyo` and `enabled_by_default`/`language` metadata to `shanti-layout`, defaulted both Arabic layouts to disabled in `Shanti.conf`, ported `KyoPhonetic` and `ArabicFixedMap` into `shanti-core` backed by the offline Arabic dictionary and static bigrams, and added a Kyo phonetic rule reference view in the Layout Viewer.

* **Added offline EN/AR dictionaries and static context bigrams in `shanti-core`.** Ported `parse_dictionary_json`, `parse_wordlist`, `parse_bigrams`, case-preserving `suggest_prefix`, and `suggest_context` (zero personalization, zero network), bundled the 50k English and Arabic frequency wordlists and bigram tables (`english_dictionary.txt`, `arabic_dictionary.txt`, `english_bigrams.txt`, `arabic_bigrams.txt` from HermitDave FrequencyWords), installed them in `tools/flatpak/shanti-ibus.yml`, and wired off-mutex background loading via `DictionaryStore` so `ibus-engine-shanti` startup stays instant.

* **Added Appearance settings, Top Bar sizes, Layout Selector Unicode/ANSI switcher, and layout enable/disable toggles.** Added `Appearance` settings (`Show Floating Top Bar`, `Bar Size` Small/Medium/Large with live resizing, `Always on Top`, `Always on Visible Workspace`, `Hide from Activities Overview`, and `Indicator Icon Style`), a compact segmented `Unicode | ANSI` switcher and disabled-layout filtering in the floating top-bar Layout Selector popover, and per-layout enable/disable checkboxes in Settings backed by `Shanti.conf` (`[layout] disabled`, `[appearance] IndicatorIconStyle`, `[window] size\TopBar`, `KeepTopBarAbove`, `StickTopBar`, `HideTopBarFromOverview`).

* **Added the companion GNOME Shell extension (`shanti-indicator@shanti.org`, GNOME Shell 48–51).** Provides a top-bar panel indicator (`color`, `symbolic`, and `glyph` icons) with a layout/encoding/visibility popup menu synced atomically with `Shanti.conf`, plus Wayland window rules to keep the floating top bar above windows, across workspaces, and hidden from Activities Overview (see `docs/GNOME-EXTENSION.md`).
* **Redesigned the floating top bar as a compact Adwaita rounded toolbar.** Replaced the wide `.pill` buttons with `26×26` `.flat` rounded-square symbolic icon buttons, added a 6-dot drag grip on the left, removed the extra padding/spacing (`10px` window corners, `2px 3px` margins, `1px` gap), and gave the Quit button a flat red icon with a soft hover tint.
* **Redesigned the Settings window in a sidebar-navigated libadwaita style (`AdwNavigationSplitView`).** Opening Settings from the floating top bar now shows five sections (**Layouts**, **General**, **Phonetic**, **Fixed Layouts**, and **System & IBus**) with an inline layout preview and switcher, combo-row reset-to-default buttons, an inline AutoCorrect editor sub-page with a back button, an About button in the sidebar header, and runtime diagnostics. The floating top bar remains the default startup window and stays in sync when layouts change.
* **Security, leak, and performance hardening (preserving full Avro layout compatibility).**
  * Bounded zstd layout image decompression (`MAX_IMAGE_BYTES = 16 MiB`) in `shanti-layout` and capped imported layout file reads in `shanti-gui` to prevent decompression-bomb OOM crashes.
  * Stripped control characters (`\r`, `\n`, `\0`) from layout names/paths during INI serialization and Avro import to prevent INI injection in `Shanti.conf`, while preserving spaces, punctuation, and Unicode.
  * Made `Settings::save_to`, `AutoCorrectState::save_user_entries`, and `layout_converter::save_layout` write atomically via unique sibling temp files + rename, and hardened `shanti-desktop::atomic_write` against pre-existing temp symlinks (`O_CREAT | O_EXCL`).
  * Skipped symlinks/special files during legacy `openbangla-keyboard` migration in `shanti-paths` and guarded empty/relative base directories.
  * Hardened `shanti-ibus` FFI callbacks with `catch_unwind`, `try_borrow_mut`, null checks, multi-engine tracking with `destroy` cleanup, RAII `Component` ref-sinking (fixing component leaks), removal of the `CString` leak in `create_engine_cb`, and out-of-bounds guards in `ShantiCore::candidate_clicked`.
  * Fixed `GtkPopover` leaks on top-bar clicks (`unparent()` on close) and broke strong GTK reference cycles in `AboutFile` and `AutoCorrectState`.
  * Improved hot-path and UI performance: cached `bundled_data_dir()`, `Shanti.conf` file-metadata stamp checks in `ShantiCore`, `OnceLock` integer keysym lookup table in `shanti-keysyms`, `OnceLock` key-conversion map and single-pass XML scanning in `layout_converter`, cached layout discovery and AppIndicator checks, cached `DBusProxy` in `GioSystemdService`, cached merged AutoCorrect list for O(1) row selection, single-frame `PangoLayout`/`FontDescription` reuse and precomputed layer key names in `KeyboardWidget`, and release-gated `log_debug!` in `shanti-ibus`.

## shanti-alpha.1.9

* **Fixed the IBus engine aborting when a suggestion preview window is disabled.** With `CandidateWin\Phonetic=false` or `FixedLayout\ShowPrevWin=false`, riti returns a lonely suggestion with no candidate table; the Rust shell still set the lookup-table cursor on that empty table, tripping libibus's `g_assert(cursor_pos < len)` and killing the engine, so Bangla typing stopped working. The shell now renders only the preedit for lonely suggestions, matching upstream, and typing and committing work again with the candidate/preview window off.
* **Renamed the "Previous window" setting labels to "Preview window"** in the GTK settings dialog and both READMEs, matching the original upstream wording (internal config keys are unchanged).

## shanti-alpha.1.8

* **Fixed installing Avro Keyboard 5 layouts whose values live in CDATA.** The converter only read values that sat on the same line as their tag, so a real `.avrolayout` — every value wrapped in a multi-line `<![CDATA[...]]>` block — was installed with an empty name and empty keys, and the layout picker hid the entry because its name was empty. The Avro reader now scans the whole document, unwraps CDATA, decodes entities outside CDATA, and refuses a layout with no name instead of installing an unusable file.
* **The top bar uses normal Adwaita window decorations now.** It was a frameless `gtk::Window`, so it had square, unshaded edges. The window is decorated again and its titlebar area is a `GtkWindowHandle` holding the buttons: GTK and the window manager draw the theme's rounded corners, border and shadow, the handle provides the usual drag-to-move behaviour, and no headerbar is drawn. The custom move gesture and `crates/shanti-gui/src/top_bar.css` are removed.

## shanti-alpha.1.7

* **Fixed `flatpak install` failing for clients that already have a `shanti-ibus` remote.** The release workflow exported app commits without the repository collection ID, so a remote still carrying `org.shanti.ShantiIbus` (for example after installing from the pre-move repository) rejected the pull with `Commit has collection ID '' in collection binding metadata, while the remote it came from has collection ID 'org.shanti.ShantiIbus'`. The Flatpak build now passes `--collection-id=org.shanti.ShantiIbus` to `flatpak-builder`; the binding survives bundling, import and repository signing, and was verified against a simulated pre-existing collection-aware remote.
* **Rewrote the README.** It now documents the features and workflows that actually exist in this repository (typing, layout tools, GNOME integration, settings, files, installation and uninstallation), and fork/upstream history and attribution live only under Credits. `README.bn.adoc` carries the same content in Bangla.

## shanti-alpha.1.6

* **The canonical repository moved to `https://github.com/OG-VIBERS/ShantiKeyboard`.** Source, release, Flatpak descriptor, AppStream and documentation links now point at the new organization, and CI runs there for both x86_64 and aarch64. The release workflow builds and attaches bundles even when the OSTree signing secret is not configured on a repository; it skips the signed Pages repository with a notice in that case. The new repository now carries its own Flatpak signing key (public half at `tools/flatpak/shanti-ibus-repo-signing-key.asc`, private half in the `FLATPAK_REPO_SIGNING_KEY` Actions secret), and `shanti-alpha.1.6` publishes the signed repository and install descriptors at `https://og-vibers.github.io/ShantiKeyboard/`.

* **The IBus engine is now pure Rust; no C++ remains.** The C++ libibus shell (`src/engine/ibus/main.cpp`, `Log.h`) is replaced by the new `crates/shanti-ibus` crate, which links libibus, GLib and xkbcommon through a small hand-written FFI (`src/ffi.rs`) and renders `shanti-core` directly. Dynamic component registration, the XKB layout advert, `--ibus` mode, keyval normalization and all engine callbacks keep their previous behaviour; in `--ibus` mode dynamic re-registration is disabled because it dropped the running engine.
* **Removed the CMake/Corrosion build and the C ABI layer.** The root `CMakeLists.txt`, `crates/CMakeLists.txt`, `src/engine/*/CMakeLists.txt`, the `cmake/corrosion-rs` submodule, the `src/platform` crate and the `include/*.h` + `#[no_mangle]` + `staticlib` C ABI surface are deleted. The Flatpak manifest now builds `shanti-ibus` and `shanti-gui` with Cargo and installs the same paths as before.
* **Flatpak is now the only build and installation path.** `tools/build.sh` is a `flatpak-builder` wrapper that produces `dist/shanti-ibus-<arch>.flatpak` (or installs it with `--install`). The portable source-build, runtime-bundling, prebuilt-archive installer and user-local uninstaller are removed: `tools/install.sh`, `tools/uninstall.sh` and `tools/portable/` are deleted. Users install bundles with `flatpak install` or GNOME Software and remove them with `flatpak uninstall`. This intentionally retires the old uninstall-allowlist compatibility contract; legacy user-local installs must be removed manually.
* **Fixed non-US host layouts typing the host script instead of the selected Shanti layout.** `needs_normalization()` only covered keyvals below `0xff00`, so a Bangla (Jatiya), Arabic or Cyrillic host XKB layout sent Unicode keysyms (`0x0100_0000` + codepoint) that the engine passed straight through. The guard now covers the Unicode keysym range, so those keys are translated to the US basis and reach `shanti-core`.
* **Fixed the IBus engine reading a different settings file from the GUI.** The host wrapper forced `XDG_CONFIG_HOME` to the host `~/.config`, while the Flatpak GUI writes the app's private config. The wrapper now leaves the app config alone, so layout selection in the GUI reaches the engine.
* **Fixed the IBus engine exiting after the first one or two keys.** The Rust `Text` wrapper freed `IBusText` objects that libibus retains (preedit, auxiliary, commit and lookup-table candidates), causing a later clear/update to double-free and kill the engine. `Text` is now intentionally leaked, matching the old C++ shell; see `docs/ENGINE-EXIT-ROOT-CAUSE.md`.
* **Stopped the IBus engine from dropping Shanti after the first key or two.** In `--ibus` mode the first focus-in/enable re-registered the component, which made IBus fall back to the host source. The engine now keeps the host descriptor written by the app's setup flow and does not re-register dynamically; the app's View Layout remains the exact per-layout viewer.

## shanti-alpha.1.5

* **Fixed two legacy upstream input bugs (inherited, not rewrite regressions).** The IBus engine advertised the invalid XKB layout `default`, so GNOME's "Show Keyboard Layout" reused the previously active source; it now advertises `us` (a real, neutral layout) so GNOME does not switch to the host Bangla/Jatiya source. The engine also ignored the `keycode` argument, so switching from Arabic or any other non-US XKB layout kept typing that script; keyvals are now translated to the US basis with libxkbcommon before reaching the core, while pass-through still forwards the original event. Both trace to upstream `91f02d9` and remain in `upstream/develop`.
* **Fixed the top bar window and layout viewer window behaviour.** The top bar is now a fixed-size, non-resizable frameless window, so a window manager can no longer maximize it. Dragging the bar starts a compositor move only after the pointer travels a few pixels, so a single click reaches the buttons instead of being swallowed by the move (actions no longer need a double click). The layout viewer window gained a header bar, giving it a title, close/minimize/maximize controls and a drag handle.
* **Finished the GTK4/libadwaita control surface and made it the production launcher.** The top bar now honours the saved visibility and the `--tray` start flag (hiding itself only where a tray exists to bring it back, since this port has no StatusNotifier item yet), and "Hide this TopBar" persists that choice. `--setup-system` is a real CLI flag again and no longer runs on every launch, matching what the retired portable installer expected. The layout converter is wired behind the layout popover's "Install a layout" action.
* **Keyboard keycap colours follow the shell light/dark scheme.** `crates/shanti-gui/src/keyboard.rs` picks its palette from `gtk::Settings::is_gtk_application_prefer_dark_theme()` at paint time, replacing the hardcoded light-theme literals with light and dark variants of the retired Qt `light.qss`/`dark.qss` colours.
* **Cleared the remaining Rust lint debt.** `shanti-paths`, `shanti-config`, `shanti-keysyms`, `shanti-core` and `shanti-gui` are clean under `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` on the GNOME 51 SDK; the C-ABI raw-pointer functions are explicitly allowed, and `ShantiCore` gained a `Default` impl.
* **Retired the Qt5 frontend and switched the IBus Flatpak to the GTK4/libadwaita app.** The C++/Qt5 GUI (`src/frontend/`) and its Qt5::Core-linked helpers (`src/shared/`) are removed; the GTK4/libadwaita application in `crates/shanti-gui` is now the production `shanti-gui`, built by the Flatpak manifest and installed under that binary name. `CMakeLists.txt` no longer requires Qt5 (no `find_package(Qt5)`, no `BUILD_FRONTEND` option, no `src/frontend`/`src/shared` subdirectories); the IBus engine build is Qt-free by default. The IBus Flatpak manifest (`tools/flatpak/shanti-ibus.yml`) now runs on the GNOME 51 runtime (`org.gnome.Platform//51`) with `buildsystem: simple`, building the IBus engine via CMake (`-DBUILD_FRONTEND=OFF`) and the GTK GUI via cargo. CI smoke tests and package tests now use the GNOME runtime check and `GTK_A11Y=none` offscreen backend instead of `QT_QPA_PLATFORM=offscreen`. The portable build no longer bundles Qt5 libraries or writes a `qt.conf`; build dependencies drop `qtbase5-dev`/`qtbase5-dev-tools`/`libqt5svg5-dev`. The uninstall allowlist, binary names (`shanti-gui`, `ibus-engine-shanti`) and user data paths are unchanged.
* **Keyboard widget theming is now theme-aware.** `crates/shanti-gui/src/keyboard.rs` derives its keycap, border, ASCII, Bangla and modifier-text colors from a light/dark palette driven by `gtk::Settings::is_gtk_application_prefer_dark_theme()`, replacing the hardcoded Qt QSS color literals.
* **Rebranded the fork as "Shanti Keyboard".** Binaries (`shanti-gui`, `ibus-engine-shanti`), the Fcitx5 addon id, the IBus component/engine names, the desktop entry, icons, metainfo, release assets and all data paths now use Shanti names; the settings store moved to `~/.config/Shanti/Shanti.conf` (`QSettings("Shanti", "Shanti")`) and user data to `~/.local/share/shanti-keyboard`. Existing pre-rebrand installs are migrated with a one-time copy on first run; legacy files are kept and still removable by the uninstaller. The old Flatpak (`org.openbangla.Shanti.IBus`) is replaced by `org.shanti.ShantiIbus`.
* **Self-contained Fcitx5 Flatpak app** (`org.shanti.ShantiFcitx5`) replacing the earlier Fcitx5 addon Flatpak (`org.fcitx.Fcitx5.Addon.Shanti`): the addon-extension approach was broken — an addon bundle installed by itself never pulls its parent app, so users got Fcitx5's engine protocol with no Fcitx5 to run it. The new bundle builds the whole Fcitx5 stack itself on the same Qt5 runtime as the IBus app (`org.kde.Platform//5.15-25.08`; pinned `xcb-imdkit` 1.0.9, `libuv` 1.53.0, `json-c` 0.16, `fcitx5` 5.1.14 (newest fcitx5 that still supplies `stringutils.h` transitively via `standardpath.h` for configtool 5.1.x; 5.1.15+ instead requires `PlasmaWaylandProtocols` >= 1.20, absent from the Qt5 SDK), `fcitx5-qt` 5.1.16 with `-DENABLE_QT6=Off`, `fcitx5-configtool` 5.1.6 with `-DUSE_QT6=Off` (last configtool line with Qt5/KF5 support)), installing the engine at the canonical `/app` Fcitx5 paths. It also ships the **same `shanti-gui` settings GUI as the IBus bundle** — one frontend everywhere, no per-backend configuration UI; both engines read the same `~/.config/Shanti/Shanti.conf` store. It owns Fcitx5's own session bus, so it must not run alongside Flathub's own `org.fcitx.Fcitx5` app. The addon conf format mirrors upstream OpenBangla's fcitx5 conf verbatim (`[Dependencies]` group, `OnDemand=True`).
* **Releases are now Flatpak-only.** Tagged releases publish the IBus (`org.shanti.ShantiIbus`) and Fcitx5 app (`org.shanti.ShantiFcitx5`) bundles for x86_64 and aarch64 with SHA-256 checksums and provenance attestations; the portable archives are retired as release assets (older pre-releases `shanti-alpha.1`–`1.4` keep theirs, so `tools/install.sh --version` still works for them). Portable installs remain available from a source checkout (`tools/build.sh` / `tools/install.sh`).
* **Fixed a crash when the saved layout path is stale or missing.** A settings store referencing an absolute layout file that no longer exists (e.g. left over from an old install) made the riti engine `unwrap()` a failed layout load and abort the whole input method. `shanti-core` now falls back to the bundled Probhat layout with a diagnostic message instead of panicking.

* The engines' state machine (settings application, key-event handling, suggestion/commit logic and the riti session) moved into the new `shanti-core` Rust crate behind a small C ABI; both the IBus engine and the Fcitx5 addon are now thin renderers of the same core. Engine behaviour is now covered by unit tests that drive the real riti phonetic engine. A few behaviours are intentionally unified across engines: a candidate click in ANSI mode now commits the ANSI (Bijoy) text on IBus like Fcitx always did, and arrow-key navigation works in vertical candidate windows on Fcitx. The Qt GUI is unchanged.
* The IBus engine is now Qt-free (rewrite phase 1): settings and path discovery moved to the new `shanti-config` and `shanti-paths` Rust crates, which read the settings store written by the Qt GUI (then at `~/.config/OpenBangla/Keyboard.conf`, pre-rebrand) and mirror the `FileSystem.cpp` path contracts exactly. The GUI and the Fcitx5 addon are unchanged.
* The duplicated 112-entry keysym → riti virtual-key tables in the IBus and Fcitx5 engine `keycode.h` headers are now single-sourced in the new `shanti-keysyms` Rust crate; both engines call it over a C ABI, and the table is verified identical on both platforms and against the real IBus/Fcitx keysym enums.
* `package-test.yml` now asserts the shipped IBus engine binary links no Qt libraries, locking the phase-1 contract into CI.
* Deduplicated the uninstaller: `tools/uninstall.sh` now sources the bundled `tools/portable/common.sh` helper library instead of carrying its own copies of `die`, `log`, the mount-point safety check and the XDG/HOME canonicalization logic. Unsafe XDG values now fail closed instead of silently falling back to defaults.

## shanti-alpha.1.4

* Pinned the system toolchain `PATH` for the Flatpak build steps in CI and release workflows, so a Homebrew `appstream` lacking the `appstream-compose` helper can never break the final `appstreamcli compose` step.
* Documented the `appstreamcli compose` local build failure seen on Bluefin, Bazzite and other atomic desktops, with two fixes: exposing the system compose helper to the Homebrew AppStream, or building with the sandboxed `org.flatpak.Builder` app.
* The Flatpak metadata now advertises the release version, so `flatpak list` and software centers show it instead of a blank version.

## shanti-alpha.1.3

* Include `install.sh`, `uninstall.sh`, their `portable/` helpers and `release-tag.txt` inside portable release archives, so a downloaded tarball can install or uninstall without a source checkout.
* Refresh those bundled scripts on upgrade while continuing to preserve user layouts, autocorrect data and other user-owned files.

## shanti-alpha.1.2

* Merged upstream dialog redesign (upstream PR #475): Settings, About, AutoCorrect and Layout Viewer dialogs restyled with light/dark themes, new ToggleSwitch and KeyboardWidget widgets, and layout JSON v3 `transliteration` layout support.
* The GNOME IBus integration panel survives the redesign and now renders on the General page while keeping its backup-or-remove conflict flow.

## shanti-alpha.1.1

* Offer a confirmed backup-and-update flow when an existing IBus service override blocks GNOME integration setup.
* Clarify Flatpak runtime installation and matching Flathub installation scope.

## shanti-alpha.1

Shanti fork changes (not part of the inherited upstream 3.0.0 release):

* Add an experimental IBus-only Flatpak with separate app ID `org.openbangla.Shanti.IBus` and x86_64/aarch64 CI bundles.
* Add an in-app GNOME IBus registration and management flow for the Flatpak, including Settings panel controls and managed user-level component, launcher and systemd drop-in files.
* Add CI coverage for Flatpak bundle builds alongside portable IBus/Fcitx5 builds and package validation.
* Tagged alpha prereleases are configured to publish portable archives and direct-download IBus Flatpak bundles; no OSTree Flatpak remote is configured.

## 3.0.0
* Fcitx5 engine for KDE based distributions ([#202])
* Use [okkhor] as the Avro Phonetic implementation. It is substantially faster than the previous implementation ([#15])
* Add the [Khipro](https://khiprokeyboard.github.io/) layout, a modern shift-free phonetic method for Bangla ([#426](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/426))
* Emoji input support ([#23])
* ANSI encoding support ([#33])
* Smart Quoting feature ([#35])
* Whole word deletion by <kbd>Ctrl</kbd> + <kbd>Backspace</kbd> keypress combination feature ([#36])
* Preserve user's candidate selection if the keypress was a punctuation mark in Phonetic Method ([#363])
* Old style typing in Fixed method ([#20])
* Inclusion of typed English word in Fixed method suggestions.
* Introduce System tray entry for TopBar ([#209])
* Installation support for new Fixed method layouts ([#355])
* Edit National keyboard to conform with Ekushey's National layout ([#281])
* Missing ZWJ character is added in the Borno layout
* Fix focus out behavior of preedit text in iBus engine ([#298], [#300])
* Prevent the preedit from reappearing at the new position after a mouse click in iBus engine ([#313])
* Detect Dark Mode to enable the Dark mode theme of the TopBar
* Performance optimizations ([#16], [#26])
* Add new autocorrect entries ([#48])

[okkhor]: https://github.com/gulshan/okkhor/
[#15]: https://github.com/OpenBangla/riti/pull/15
[#16]: https://github.com/OpenBangla/riti/pull/16
[#20]: https://github.com/OpenBangla/riti/pull/20
[#23]: https://github.com/OpenBangla/riti/pull/23
[#26]: https://github.com/OpenBangla/riti/pull/26
[#33]: https://github.com/OpenBangla/riti/pull/33
[#35]: https://github.com/OpenBangla/riti/pull/35
[#36]: https://github.com/OpenBangla/riti/pull/36
[#48]: https://github.com/OpenBangla/riti/pull/48
[#209]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/209
[#202]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/202
[#281]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/281
[#298]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/298
[#300]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/300
[#313]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/313
[#355]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/355
[#363]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/363

## 2.0.0
* Complete re-implementation of input method functionalities in Rust. ([#107][107]) It is [~1.2x faster in searching][3] dictionary suggestions.
* Dictionary suggestion is now available in Fixed Method Layouts(Provat, National etc.) ([#61][61], [#6][6])
* Phonetic suggestion now includes the typed English word as the last item in the suggestion list. ([#121][121], [#124][124])
* UI Refresh & Polish
    * Uses Material Design Icons. ([#165][165])
    * Merges the About button and it's menu into the Icon button which is also used to move the TopBar. This shrinks the TopBar a little. ([#165][165])
    * Redesign the Layout Viewer Dialog. ([#115][115], [#145][145])
    * Redesign the About Dialog. ([#116][116], [#155][155])
    * Redesign the Settings Dialog. This also merges all the available settings from the settings menu. ([#159][159])
    * Polish the Auto Correct entries Dialog. ([#164][164])
* Introduces a new Fixed Keyboard layout format. ([#143][143])
    * Now all of the keyboard layout we distribute are 58% smaller altogether.
    * Properly supports [other system keyboard layouts][36] instead of just the Qwerty layout.
    * Supports AltGr & ShiftAltGr layer of numerical keys.
    * Automatic conversion of old layout formats.
* Now AltGr layer can be typed with the Right Alt key in Fixed Keyboard methods. ([#152][152])
* **Bug Fix**: Handle the BackSlash key in Fixed Keyboard methods. ([#98][98])
* **Bug Fix**: Crash when using the Arrow keys in phonetic method. ([#123][123])
* **Bug Fix**: Fix writing of `Hasant` + `য` and য-ফলা(`্য`) in Fixed Keyboard methods. ([#117][117], [#163][163])
* **Bug Fix**: Fix Window Manager losing the track of the TopBar issue. ([#153][153], [#171][171])
* Follows XDG Directory Specification for storing user specific data. ([#16][16]) Automatically [migrates user specific files][143] into the new place.
* Changes binary names to be more UNIX like. ([#103][103])
* Huge infrastructural change: We now use Github Actions and Bintray for automating our testing and package deployment. ([#130][130])

[107]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/107
[3]: https://github.com/OpenBangla/riti/pull/3
[61]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/61
[6]: https://github.com/OpenBangla/riti/pull/6
[121]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/121
[124]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/124
[16]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/16
[165]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/165
[116]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/116
[155]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/155
[159]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/159
[164]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/164
[115]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/115
[145]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/145
[143]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/143
[36]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/36
[98]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/98
[123]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/123
[152]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/152
[117]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/117
[163]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/163#issuecomment-689956532
[103]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/103
[153]: https://github.com/OpenBangla/OpenBangla-Keyboard/issues/153
[171]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/171
[130]: https://github.com/OpenBangla/OpenBangla-Keyboard/pull/130
## 1.5.1
* Fixes a dictionary loading issue which was affecting in some scenarios. ([#73](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/73))
* Polished some UI dialogs. ([#66](https://github.com/OpenBangla/OpenBangla-Keyboard/pull/66))
## 1.5.0
* AutoCorrect item is shown as the first suggestion item if available when writing using Avro Phonetic method. ([#42](https://github.com/OpenBangla/OpenBangla-Keyboard/pull/42))
* Performance update for Avro Phonetic suggestion making code. ([#42](https://github.com/OpenBangla/OpenBangla-Keyboard/pull/42))
* Be less restrictive when saving users selection. ([#41](https://github.com/OpenBangla/OpenBangla-Keyboard/pull/41)) 
* Now it is possible to write using AltGr and ShiftAltGr layer when using Fixed layout methods. Fixes bug [#40](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/40).
* Auto-update checking is now configurable from settings dialog. There is now also a menu item in the TopBar for instant update checking. ([#32](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/32))
* Fixed a crash. ([#52](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/52))
## 1.4.0
* Fixes a serious bug [#26](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/26).
* OpenBangla Keyboard will check for updates automatically and notify the user if an update is available.
## 1.3.0
* OpenBangla Keyboard now features a Phonetic AutoCorrect Preference Dialog [#20](https://github.com/OpenBangla/OpenBangla-Keyboard/pull/20). User now can view/edit/add AutoCorrect entries.
* Better Topbar integration with X11 windowing system and reduce the size of TopBar [#22](https://github.com/OpenBangla/OpenBangla-Keyboard/pull/22).
* Let users turn off candidate box [#11](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/11)
* Build system improvement. There is no need to pass `CMAKE_INSTALL_PREFIX` when building.
* Now supports RPM packaging.
* Fixed issue [#17](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/17). OpenBangla Keyboard was failing to store Layout setting when using Qt 5.10 version.
* Improved Settings dialog UI.
* Rewritten Avro Layout conversion code. OpenBangla Keyboard now handles errors more gracefully and reports them to the user.

## 1.2.0
* Fixed a memory leak.
* Fixed a long standing bug [#8](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/8).
## 1.1.0
* Improve Phonetic support. Resolves issue [#2](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/2). Now Phonetic support is mostly complete!
* A new button in TopBar for easily moving it.
* User can select candidate by clicking.
* These new layouts were added: **Munir Optima (uni)**, **Avro Easy**, **National (Jatiya)** and **Probhat**. Thanks to [OmicronLab](https://www.omicronlab.com/) because these layouts were also imported from [Avro Keyboard](https://www.omicronlab.com/avro-keyboard.html)!

## 1.0.0
First release! All things are new!

**Changes after 0.1.0 beta:**
* New feature: Tab to switch between the matches in candidate window
* While typing numbers in phonetic method, pressing : should make it : not ঃ
* Old Reph feature in fixed typing method
* User can select the orientation of candidate window in Settings
* Icons for OpenBangla Keyboard by [@saaiful](https://github.com/saaiful)

**Known issues:**
* [Implement suffix phonetic suggestion](https://github.com/OpenBangla/OpenBangla-Keyboard/issues/2)

## 0.1.0
Beta release
