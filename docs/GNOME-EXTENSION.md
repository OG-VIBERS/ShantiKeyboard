# Shanti Keyboard Companion GNOME Shell Extension

Specification and developer reference for the companion GNOME Shell extension
(`shanti-indicator@shanti.org`, GNOME Shell 48–51 ESM).

## Overview and motivation

Under GNOME on Wayland, client windows such as `shanti-gui` cannot register a
StatusNotifier tray icon on a stock shell session, keep a floating toolbar
always on top, pin a window across all workspaces, or exclude themselves from
the Activities Overview. As tracked in [`STATUS.md`](STATUS.md) (see G1 and G2),
hiding the floating top bar without a shell indicator leaves no quick restore
path, and Wayland prevents GTK4 clients from enforcing window stacking and
workspace rules on their own.

The `shanti-indicator@shanti.org` extension runs inside the GNOME Shell
compositor process using native ES modules (ESM) for GNOME Shell 48–51 and
supplies:

- A persistent top-bar panel indicator for switching layouts, toggling encoding,
  restoring or hiding the floating top bar, and launching `shanti-gui` actions.
- Compositor-level window rules for the floating top bar (`shanti-gui`):
  always-on-top, sticky across workspaces, and hidden from the Activities
  Overview.
- Configurable global keyboard shortcuts to cycle layouts, toggle Unicode/ANSI
  encoding, and show or hide the floating top bar with brief OSD feedback.

## Feature specification

### Top-bar indicator (`PanelMenu.Button`)

The extension registers a `PanelMenu.Button` in the GNOME top bar supporting
three configurable icon styles:

| Style | Representation | Notes |
|---|---|---|
| `color` | Full-color Shanti icon (`icons/shanti-indicator.png`) | Default style |
| `symbolic` | Monochrome symbolic icon | Follows GNOME Shell panel theme |
| `glyph` | Text glyph (`শ`) | Minimal script indicator |

### Popup menu (`PopupMenu`)

Clicking the top-bar button opens a compact `PopupMenu` with the following
structure:

1. **Header**: Bundled Shanti app icon and `"Shanti"` label on the left, paired
   with a compact inline **UNI | ANSI** segmented pill toggle on the right (blue
   active state for `UNI`, amber active state for `ANSI`).
2. **Layout submenu**: Collapsible `Layout` submenu (collapsed by default)
   showing the active layout name; expanding lists enabled discovered layouts
   (filtered by `[layout] disabled`, always retaining the active layout or at
   least one layout) with an active indicator and writes selections directly to
   `Shanti.conf`.
3. **Floating Top Bar**: Toggle switch controlling floating bar visibility
   (`[window]` `visibility\TopBar`).
4. **Action footer**: Compact 3-button horizontal icon bar:
   - **View Keyboard Layout** (`input-keyboard-symbolic`)
   - **Settings** (`emblem-system-symbolic`)
   - **Quit** (`system-shutdown-symbolic`)

### Floating top-bar window rules

When the floating top-bar window of `shanti-gui` is mapped or present, the
extension applies compositor window behaviors according to GSettings:

- **Keep above**: calls `win.make_above()` so the floating bar remains above
  regular application windows.
- **Stick across workspaces**: calls `win.stick()` so the floating bar follows
  the user across dynamic and static workspaces.
- **Hide from Activities Overview**: excludes the floating bar window from the
  GNOME Shell Overview window previews while keeping normal windows visible.

### Global keyboard shortcuts

The extension registers three configurable GNOME Shell keybindings active in
normal and Overview modes (`Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW`):

| Action | Default shortcut | GSettings key | Behavior |
|---|---|---|---|
| Cycle keyboard layout | `<Super><Alt>l` | `shortcut-cycle-layout` | Advances to the next enabled layout from `discoverLayouts()` (filtered by `[layout] disabled`), updates `Shanti.conf`, refreshes the menu, and shows an OSD |
| Toggle Unicode / ANSI | `<Super><Alt>u` | `shortcut-toggle-encoding` | Toggles `ansiEncoding` in `Shanti.conf`, refreshes the menu, and shows an OSD (`Shanti: ANSI` or `Shanti: Unicode`) |
| Toggle floating top bar | `<Super><Alt>t` | `shortcut-toggle-topbar` | Toggles `topBarVisibility` in `Shanti.conf`, invokes `shanti-gui` (`--show-topbar` / `--hide-topbar`), refreshes the menu, and shows an OSD |

Shortcuts are configured in Shanti Keyboard Settings (under
**General -> Global Shortcuts**) and stored in the `[shortcuts]` section of
`Shanti.conf` (`CycleLayout`, `ToggleEncoding`, `ToggleTopBar`). The extension
syncs these keys into its GSettings store on startup and live via
`Gio.FileMonitor`; an explicit empty value disables the shortcut.

## Technical specification

### `Shanti.conf` resolution and atomic updates

The extension always resolves `$XDG_CONFIG_HOME/Shanti/Shanti.conf`
(defaulting to `~/.config/Shanti/Shanti.conf`). Because the Flatpak manifest
(`tools/flatpak/shanti-ibus.yml`) grants `--filesystem=xdg-config/Shanti:create`,
Flatpak bind-mounts host `~/.config/Shanti` into
`~/.var/app/org.shanti.ShantiIbus/config/Shanti` inside the sandbox, so host and
sandbox read and write the exact same `Shanti.conf`.

Writes use an atomic sibling temporary file followed by rename in the target
directory. Existing untouched INI sections, keys, and formatting are
preserved; the extension mutates only:

| Section | Keys mutated | Purpose |
|---|---|---|
| `[layout]` | `name`, `path` | Active keyboard layout display name and path/id |
| `[settings]` | `ANSI` | Encoding mode (`true` for ANSI, `false` for Unicode) |
| `[window]` | `visibility\TopBar` | Floating top-bar visibility state |

In addition to those mutated keys, the extension reads and syncs the following
keys from `Shanti.conf` on load and on `Gio.FileMonitor` updates:

| Section | Key | Default | Purpose / GSettings target |
|---|---|---|---|
| `[layout]` | `disabled` | `""` (empty) | Pipe-separated (`\|`) layout names/paths excluded from the Layout submenu and `shortcut-cycle-layout` (always keeping the active layout or at least one layout) |
| `[appearance]` | `IndicatorIconStyle` | `color` | Synced to `icon-style` (`color`, `symbolic`, or `glyph`) and immediately re-applied |
| `[window]` | `KeepTopBarAbove` | `true` | Synced to `keep-topbar-above` and immediately re-applied |
| `[window]` | `StickTopBar` | `true` | Synced to `stick-topbar` and immediately re-applied |
| `[window]` | `HideTopBarFromOverview` | `true` | Synced to `hide-topbar-from-overview` |
| `[shortcuts]` | `CycleLayout`, `ToggleEncoding`, `ToggleTopBar` | `<Super><Alt>l`, `<Super><Alt>u`, `<Super><Alt>t` | Synced to `shortcut-cycle-layout`, `shortcut-toggle-encoding`, `shortcut-toggle-topbar` |

### Live synchronization

The extension attaches a debounced `Gio.FileMonitor` to the resolved
`Shanti.conf` file. Changes written by `shanti-gui` or external tools trigger a
debounced reload that syncs appearance, window-rule, and shortcut keys into
GSettings (only when changed), immediately re-applies icon style and floating
top-bar window rules, and updates the inline **UNI | ANSI** segmented toggle,
active layout label and enabled submenu entries, and **Floating Top Bar**
switch.

### Layout discovery order

Layouts are discovered from the filesystem in the following precedence order
(later entries with the same display name override earlier ones):

1. `~/.local/share/flatpak/app/org.shanti.ShantiIbus/current/active/files/share/shanti-keyboard/layouts`
2. `/var/lib/flatpak/app/org.shanti.ShantiIbus/current/active/files/share/shanti-keyboard/layouts`
3. `~/.var/app/org.shanti.ShantiIbus/data/shanti-keyboard/layouts`
4. `~/.local/share/shanti-keyboard/layouts`

For bundled Flatpak layouts (sources 1 and 2), fixed layouts map their `path`
to `/app/share/shanti-keyboard/layouts/<fileName>` so `shanti-gui` and
`ibus-engine-shanti` can open them inside the Flatpak sandbox, while
transliteration layouts keep their canonical IDs (`avro_phonetic` for Avro
Phonetic and `khipro` for Khipro).

If no layout files are discovered on disk, or to guarantee baseline entries,
the extension falls back to the built-in layout list:

| Display name | Path / identifier |
|---|---|
| `Avro Phonetic` | `avro_phonetic` |
| `Probhat` | `Probhat.json` |
| `National (Jatiya)` | `National_Jatiya.json` |
| `UniBijoy` | `UniBijoy.json` |
| `Borno` | `Borno.json` |
| `Avro Easy` | `Avro_Easy.json` |
| `Munir Optima` | `Munir_Optima.json` |
| `Khipro` | `khipro.json` |

### GSettings schema

- **Schema ID**: `org.gnome.shell.extensions.shanti-indicator`
- **Path**: `/org/gnome/shell/extensions/shanti-indicator/`

| Key | Type | Default | Description |
|---|---|---|---|
| `icon-style` | `s` | `'color'` | Top-bar indicator icon style (`color`, `symbolic`, or `glyph`) |
| `keep-topbar-above` | `b` | `true` | Keep the floating top-bar window above other windows |
| `stick-topbar` | `b` | `true` | Show the floating top-bar window on all workspaces |
| `hide-topbar-from-overview` | `b` | `true` | Hide the floating top-bar window from Activities Overview |
| `shortcut-cycle-layout` | `as` | `['<Super><Alt>l']` | Global shortcut to cycle to the next keyboard layout |
| `shortcut-toggle-encoding` | `as` | `['<Super><Alt>u']` | Global shortcut to toggle Unicode / ANSI encoding |
| `shortcut-toggle-topbar` | `as` | `['<Super><Alt>t']` | Global shortcut to toggle floating top-bar visibility |

### Window matching and lifecycle

The extension identifies the floating top-bar window (as opposed to the
Settings or Layout Viewer windows) using all three conditions:

- `wm_class` (case-insensitive) contains `shanti`
- Window title equals `"Shanti Keyboard"`
- `!win.can_maximize()` (the floating top bar is non-maximizable)

On `disable()`, the extension must cleanly tear down all state:

- Disconnect all window-manager, display, overview, and `Gio.FileMonitor` signal
  handlers and cancel any pending debounce timers.
- Revert compositor modifications (`unmake_above()`, `unstick()`) or restore
  overview visibility on tracked windows where applicable.
- Destroy the `PanelMenu.Button` indicator and release GSettings references so
  the session locks cleanly without leaking objects.

## Development, installation, and testing

### Installation

Install the extension user-locally (compiling schemas and copying files into
`~/.local/share/gnome-shell/extensions/shanti-indicator@shanti.org`):

```bash
bash tools/install-extension.sh
```

### Enable and disable

```bash
gnome-extensions enable shanti-indicator@shanti.org
gnome-extensions disable shanti-indicator@shanti.org
```

To open the extension preferences window:

```bash
gnome-extensions prefs shanti-indicator@shanti.org
```

### Testing on GNOME Shell 48–51

1. **Nested Wayland shell (development loop)**:
   - Launch a nested GNOME Shell session (`dbus-run-session -- gnome-shell --nested --wayland` on GNOME 48, or `gnome-shell --devkit` on GNOME 49–51 where supported).
   - Enable `shanti-indicator@shanti.org` inside the nested session and start
     `flatpak run org.shanti.ShantiIbus`.
2. **Real session verification**:
   - After running `bash tools/install-extension.sh`, log out and back in on
     Wayland (or restart GNOME Shell on X11 if testing legacy sessions), then run
     `gnome-extensions enable shanti-indicator@shanti.org`.
   - Verify all three `icon-style` modes (`color`, `symbolic`, `glyph`) in
     Extension Preferences.
   - Switch layouts from the **Layout** submenu and toggle **UNI | ANSI** in
     the header pill; confirm `Shanti.conf` updates atomically and `shanti-gui`
     reflects the change via `Gio.FileMonitor` in both directions.
   - Toggle **Floating Top Bar** off and back on; verify the floating window
     remains above other windows, follows workspace switches, and is omitted
     from the Activities Overview.
   - Disable the extension with
     `gnome-extensions disable shanti-indicator@shanti.org` and inspect `journalctl
     /usr/bin/gnome-shell -f` for clean teardown without JS errors or warnings.
