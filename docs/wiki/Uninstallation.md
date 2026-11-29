# Uninstallation

Shanti is distributed only as the GNOME IBus Flatpak
(`org.shanti.ShantiIbus`). Remove the app-managed host integration first, then
uninstall the Flatpak.

## Remove the GNOME IBus integration

In the app's **Settings** panel, open **GNOME IBus Integration** and choose
**Remove integration**. Confirm the action. This removes the app-managed
component descriptor, launcher and GNOME IBus service drop-in, then reloads
systemd and restarts GNOME IBus. Remove the **Shanti** entry from GNOME
Settings → Keyboard → Input Sources if it remains in the saved list.

## Uninstall the Flatpak

```bash
flatpak uninstall --user org.shanti.ShantiIbus
```

Flatpak app data is removed with the app unless your software manager offers to
keep it. To remove the app data explicitly:

```bash
flatpak uninstall --user --delete-data org.shanti.ShantiIbus
```

## Manual cleanup if the GUI is unavailable

Inspect these paths before removing anything:

- `~/.local/share/ibus/component/shanti-flatpak.xml` (current) or `-openbangla.xml` (pre-rebrand)
- `~/.local/share/shanti-ibus/ibus-flatpak-host-wrapper.sh`
- `~/.config/systemd/user/org.freedesktop.IBus.session.GNOME.service.d/90-shanti-flatpak-ibus.conf`

Only remove files that were created by this Shanti integration. Do not delete
an unrelated user service override. After manual cleanup, reload the user
systemd manager and restart the GNOME IBus service.

Older pre-rebrand user-local installs may still have files under
`~/.local/bin`, `~/.local/libexec`, `~/.local/lib/shanti` and
`~/.local/share/ibus/component/shanti.xml`. Those predate the Flatpak-only
cleanup and must be removed manually; no uninstaller is shipped.