# Troubleshooting

Shanti is distributed only as the GNOME IBus Flatpak
(`org.shanti.ShantiIbus`). The Flatpak uses app-managed host integration files
under `~/.local/share` and `~/.config/systemd/user`.

## Shanti missing from GNOME Input Sources

Launch the app, open its **Settings** panel and use
**GNOME IBus Integration → Set up / repair**. Confirm the action; the app writes
its managed host files, reloads the user systemd manager and restarts GNOME
IBus. Then open GNOME Settings → Keyboard → Input
Sources → **Add Input Source** and choose **Shanti**.

The app's Settings panel reports whether its registration files are present and
the GNOME IBus service is active. If an unmanaged IBus override blocks setup,
the app shows its path and refuses to overwrite it; resolve the conflict
manually or remove the unrelated override, then retry. The integration manages
files only under the user's `~/.local/share` and `~/.config/systemd/user`
directories; it does not install system-wide files. A "Back up and continue"
flow and a periodic health check are not implemented; see
[Project Status](../STATUS.md) (G3, G4).

For build, permissions, publishing and cleanup details, see
[the IBus Flatpak guide](../../tools/flatpak/README.md). A successful CI bundle
build alone does not prove that the GNOME IBus setup or Bengali text entry works.

## Flatpak install fails with a collection ID error

An install that stops with `Commit has collection ID '' in collection binding
metadata, while the remote it came from has collection ID
'org.shanti.ShantiIbus'` means the local `shanti-ibus` remote was created from a
release whose commits did not carry the repository collection binding. This
mostly affects clients that already had the remote from the pre-move repository.
Install `shanti-alpha.1.7` or newer, whose commits carry the binding, and the
same command succeeds. Fresh installs were never affected.

## Flatpak install says the GNOME runtime was not found

The Flatpak bundle does not include its GNOME runtime. Flatpak normally fetches
it from Flathub when installing the app, provided the Flathub remote and app are
in the same scope. For a per-user install, add the user Flathub remote and retry
the app install:

```bash
flatpak remote-add --user --if-not-exists flathub \
  https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./shanti-ibus-x86_64.flatpak
```

For ARM64, use `shanti-ibus-aarch64.flatpak`. If the runtime still cannot be
found, install it explicitly with
`flatpak install --user flathub org.gnome.Platform//51`. For a system-wide
install, omit `--user` from all commands and make sure Flathub is configured
system-wide. See the [Flatpak install guide](../../tools/flatpak/README.md) for
the complete flow.

## GUI reports a missing shared library

The Flatpak supplies the GTK4/libadwaita runtime and required libraries from the
GNOME 51 runtime. Reinstall the app bundle, then verify the runtime is present:

```bash
flatpak install --user --reinstall ./shanti-ibus-x86_64.flatpak
flatpak run --user org.gnome.Sdk//51 --version
```

If the host Flatpak installation is damaged, reinstall the runtime from Flathub.
Do not replace the app's runtime with host libraries.

## GUI launches but layout/data files are missing

Run the packaged data check:

```bash
flatpak run --user org.shanti.ShantiIbus --check-data
```

Confirm that the intended XDG data directory is being used before moving or
deleting data files.

## Clean rebuild

Remove only the project's Flatpak build cache, then rebuild:

```bash
rm -rf "${XDG_CACHE_HOME:-$HOME/.cache}/shanti-keyboard/build"
bash tools/build.sh
```

This does not uninstall the application or purge user data.