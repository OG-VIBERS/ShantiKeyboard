Shanti Keyboard is an experimental Linux-focused fork. This alpha release is distributed as Flatpak bundles and a signed OSTree repository:

- IBus app bundle (`org.shanti.ShantiIbus`) for x86_64 and aarch64, integrating with the host's GNOME IBus setup.
- Both bundles build on the GNOME 51 runtime (`org.gnome.Platform//51`) and ship the GTK4/libadwaita settings app plus the Rust engine core; the Qt5 frontend is gone.
- SHA-256 checksums and GitHub build-provenance attestations for the published Flatpak bundles.

What is new in this alpha:

- The settings app is now the GTK4/libadwaita `shanti-gui`, with the top bar, layout viewer, settings pages, GNOME IBus integration panel, AutoCorrect editor and layout converter.
- The top bar is a fixed-size window that cannot be maximized, its buttons respond to a single click, and the layout viewer window has normal window controls.
- Fixed two long-standing upstream input bugs: the engine now advertises a real Bangla XKB layout (so GNOME's "Show Keyboard Layout" no longer reuses the previous source), and keyvals are normalized to the US basis, so switching from Arabic or another non-US layout types Bangla directly.
- Published commits now carry the `org.shanti.ShantiIbus` collection-ID binding, so installing or updating no longer fails with `Commit has collection ID '' in collection binding metadata` when an existing `shanti-ibus` remote still has the collection ID from the previous repository.

The bundle pulls its runtime from Flathub during installation when Flathub is configured in the same scope. See the [Flatpak guide](https://github.com/OG-VIBERS/ShantiKeyboard/blob/develop/tools/flatpak/README.md) for installation and GNOME setup.