Shanti Keyboard is a Linux-focused fork of OpenBangla Keyboard built for GNOME and IBus. This public beta release is distributed as Flatpak bundles and a signed OSTree repository:

- IBus app bundle (`org.shanti.ShantiIbus`) for x86_64 and aarch64, integrating with the host's GNOME IBus setup.
- Built on the GNOME 51 runtime (`org.gnome.Platform//51`) with the GTK4/libadwaita settings app (`shanti-gui`) and the pure-Rust IBus engine (`ibus-engine-shanti`).
- SHA-256 checksums and GitHub build-provenance attestations for the published Flatpak bundles.

What is new in `shanti-beta.1` (since `shanti-alpha.1.9`):

- **Offline English and Arabic dictionaries and static context bigrams in `shanti-core`**: bundled 50k frequency wordlists and bigram tables (from HermitDave FrequencyWords) with case-preserving prefix and context suggestions loaded in the background so engine startup stays instant.
- **Arabic language support (disabled by default)**: bundled `Kyo (Arabic)` phonetic (credit: Abdullah Al Mahmud) and `Arabic Standard` PC 101 fixed layouts with full AltGr layer, backed by the offline Arabic dictionary and static bigrams.
- **Redesigned Settings window (`AdwNavigationSplitView`)**: five sidebar sections (Layouts, General, Phonetic, Fixed Layouts, and System & IBus) with an inline layout preview and switcher, inline AutoCorrect editor, Appearance settings (Show Floating Top Bar, Bar Size, Always on Top, Always on Visible Workspace, Hide from Activities Overview, Indicator Icon Style), and per-layout enable/disable toggles.
- **Redesigned floating top bar**: compact Adwaita rounded toolbar with `26x26` flat symbolic icon buttons, a 6-dot drag grip, and a compact segmented `Unicode | ANSI` switcher that filters disabled layouts.
- **Companion GNOME Shell extension (`shanti-indicator@shanti.org`, GNOME Shell 48–51)**: top-bar panel indicator (`color`, `symbolic`, and `glyph` icons) synced atomically with `Shanti.conf`, plus Wayland window rules for the floating top bar.
- **Layout Viewer polish and fixed-layout parity tests**: `Kalpurush, Sans` font fallback for Arabic glyphs, clear Reph/ZWNJ/ZWJ indicators, a Kyo phonetic rule reference view, and `crates/shanti-core/tests/fixed_parity.rs`.
- **Security, leak, and performance hardening**: bounded zstd layout image decompression, control-character stripping to prevent INI injection, atomic file writes, hardened FFI callbacks and RAII ref management in `shanti-ibus`, popover/reference-cycle leak fixes in `shanti-gui`, and cached lookup tables/metadata checks.
- **License metadata and credits**: aligned all 8 crate manifests to `GPL-3.0-or-later` and expanded upstream attribution in the About dialog and READMEs.

The bundle pulls its runtime from Flathub during installation when Flathub is configured in the same scope. See the [Flatpak guide](https://github.com/OG-VIBERS/ShantiKeyboard/blob/beta/tools/flatpak/README.md) for installation and GNOME setup.
