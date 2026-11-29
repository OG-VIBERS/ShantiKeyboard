# Input Methods — GNOME and IBus

This branch supports the IBus input-method framework on GNOME only. Fcitx
support is maintained on the separate `fcitx-support` branch. See
[Project Status](../STATUS.md) for scope and known gaps.

## IBus

Shanti is distributed as the GNOME IBus Flatpak. The app's Settings panel offers
GNOME IBus registration status, setup/repair and removal. Setup writes a user
component descriptor, launcher script and systemd user-service drop-in, then
reloads systemd and restarts GNOME IBus. See the
[Flatpak guide](../../tools/flatpak/README.md) for setup, permissions and
removal.

## Projects

- [IBus](https://github.com/ibus/ibus) provides the Linux input-method framework used on GNOME.
