# Fork tooling

Flatpak is the only supported build, installation and distribution format.

- `tools/build.sh` wraps `flatpak-builder`. It builds
  `dist/shanti-ibus-<arch>.flatpak` by default; `--install` also installs the
  bundle for the current user. It requires `flatpak` and `flatpak-builder` and
  uses the GNOME 51 runtime from Flathub.
- `tools/flatpak/` contains the production IBus manifest, the development GTK
  manifest and helper, repository signing material and the user guide.

The portable source-build, prebuilt-archive installer and user-local uninstaller
have been removed. Install bundles with `flatpak install` or GNOME Software and
remove them with `flatpak uninstall --user org.shanti.ShantiIbus`.