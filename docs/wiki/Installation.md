# Install Shanti Keyboard

Flatpak bundles (`shanti-ibus-x86_64.flatpak` / `shanti-ibus-aarch64.flatpak`)
are the primary distribution format. Download the latest public beta
(`shanti-beta.1`) from
[GitHub Releases](https://github.com/OG-VIBERS/ShantiKeyboard/releases/latest),
or install from the signed hosted repository to receive updates via
`flatpak update --user`:

```bash
flatpak install --user \
  https://og-vibers.github.io/ShantiKeyboard/shanti-ibus.flatpakref
```

## GNOME: IBus Flatpak (recommended)

Flatpak needs a Flathub remote in the same scope as the app. For a per-user install, add the user remote if needed:

```bash
flatpak remote-add --user --if-not-exists flathub \
  https://flathub.org/repo/flathub.flatpakrepo
```

Install the bundle:

```bash
flatpak install --user ./shanti-ibus-x86_64.flatpak
```

Flatpak should fetch the required GNOME runtime (`org.gnome.Platform//51`) from Flathub automatically. Use the `aarch64` bundle on ARM64. Keep the scope consistent: use `--user` for both commands, or omit it for both to install system-wide. If Flatpak says the runtime was not found, install it explicitly with `flatpak install --user flathub org.gnome.Platform//51` (omit `--user` for system scope). Launch the app, open **Settings → System & IBus → GNOME IBus Integration** and select **Set up / repair**. Then add **Shanti** from **GNOME Settings → Keyboard → Input Sources → Add Input Source**.

See the [Flatpak guide](../../tools/flatpak/README.md) for step-by-step setup, verification and removal instructions.

## Build the Flatpak from source

Flatpak is the only supported build format. From a source checkout, build an
architecture-specific bundle in `dist/`:

```bash
git pull --recurse-submodules
bash tools/build.sh
```

Build and install it for the current user:

```bash
bash tools/build.sh --install
```

The wrapper requires `flatpak` and `flatpak-builder` and uses the GNOME 51
runtime from Flathub. See the [development guide](Development.md) for build
options. Flatpak removal is covered in the
[Flatpak guide](../../tools/flatpak/README.md).
