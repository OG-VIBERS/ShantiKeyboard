# Shanti Project Checklist

**Status last reviewed:** 2026-12-31
**Branches:** `develop` (active development) and `beta` (public beta releases).
This checklist distinguishes repository implementation, CI evidence, real-desktop validation, and publication. A green build does not imply that the input method has been functionally tested.

**Current development scope:** bundled GNOME IBus Flatpak packaging. Fcitx-specific implementation is maintained on the separate `fcitx-support` branch.

## 1. Project scope

- [x] Linux-focused fork of OpenBangla Keyboard.
- [x] IBus Flatpak is the only supported distribution format (x86_64 and aarch64).
- [x] `tools/build.sh` wraps `flatpak-builder` for local bundle builds and `--install`.
- [x] Fork-owned release tags use `shanti-alpha.*` (prereleases) and `shanti-beta.*` (public beta / latest releases).
- [x] IBus Flatpak has its own app ID: `org.shanti.ShantiIbus` (pre-rebrand was `org.openbangla.Shanti.IBus`).

## 2. Flatpak build and runtime

- [x] Publish a Shanti beta release and test the Flatpak bundle/remote against the actual release assets. `shanti-beta.1` (full/latest release) and `shanti-alpha.1.6` through `shanti-alpha.1.9` are published from the canonical repository with x86_64/aarch64 IBus bundles, checksums and attestations.
- [ ] Test installation and removal on real x86_64 and aarch64 systems.
- [x] Test actual Bengali input through IBus on GNOME. (confirmed 2026-12-26)
- [ ] Test custom absolute `XDG_DATA_HOME` end-to-end for IBus on GNOME.

## 3. Flatpak and GNOME IBus integration

- [x] IBus-only Flatpak manifest exists at `tools/flatpak/shanti-ibus.yml`.
- [x] GitHub Actions builds architecture-specific Flatpak bundles for x86_64 and aarch64.
- [x] Flatpak build is included in the main CI workflow.
- [x] App includes a GNOME-only prompt and top bar menu action for managing host IBus registration.
- [x] Settings panel shows GNOME IBus registration status and offers setup/repair and removal actions.
- [x] Setup writes a component descriptor, Flatpak launcher and GNOME IBus user-service drop-in.
- [x] Setup checks for certain conflicting user drop-ins and refuses to overwrite unmanaged files.
- [x] Setup and GNOME input-source discovery confirmed working in a GNOME session.
- [x] Repeat setup and input-source discovery on a clean GNOME account. (confirmed 2026-12-26)
- [ ] Test existing/conflicting IBus service drop-ins.
- [ ] Test failure recovery if the systemd reload or IBus service restart fails partway through setup/removal.
- [x] Verify actual Bengali typing in host applications through the Flatpak engine. (confirmed 2026-12-26)
- [ ] Verify logout/login and reboot persistence.
- [ ] Verify cleanup before/after Flatpak removal and confirm unrelated user files remain untouched.
- [ ] Decide whether the Flatpak's host-integration permissions are appropriately scoped after real-session testing.
- [x] CI installs each Flatpak bundle, checks its app/runtime metadata, and launches the GUI offscreen for version and bundled-data checks.
- [x] Enable GitHub Pages workflow publishing, store the repository signing key as an Actions secret, and add tag-triggered OSTree publishing. The remote becomes available after this workflow is pushed and a tagged deployment succeeds. (Completed on the new canonical repository with `shanti-alpha.1.6`.)

## 4. Current CI evidence

Latest release: `shanti-beta.1` (2026-12-31, public beta / latest); `shanti-alpha.1.6` was the first release published from the canonical repository.

- [x] CI builds the GNOME IBus Flatpak for x86_64 and aarch64 on every push.
- [x] CI smoke-tests each bundle (app/runtime metadata, `--version`, `--check-data`).
- [x] CI passed on the new canonical repository for both architectures (run 2026-11-30) after the move.
- [x] The release workflow published both IBus bundles with checksums and provenance attestations, deployed the signed OSTree repository to GitHub Pages, and attached the bundles to the `shanti-alpha.1.6` prerelease.
- [x] `shanti-alpha.1.7` republished the repository with commits that carry the `org.shanti.ShantiIbus` collection binding, fixing installs from a client whose remote already had that collection ID.
- [x] End-to-end install from `https://og-vibers.github.io/ShantiKeyboard/shanti-ibus.flatpakref` succeeded, and the installed app passed `--version` and `--check-data`.
- [x] Verified `shanti-alpha.1.7` installs both in a clean Flatpak user installation and in one whose `shanti-ibus` remote already carried `org.shanti.ShantiIbus`; the deployed x86_64 commit exposes `ostree.collection-binding = org.shanti.ShantiIbus`.
- [x] `shanti-alpha.1.8` published both IBus bundles, checksums and attestations on 2026-12-06. The broken third-party Avro layout import is fixed and covered by unit and fixture tests, and the top bar uses normal Adwaita window decorations instead of a frameless window.
- [x] Verified `shanti-alpha.1.8` installs from `https://og-vibers.github.io/ShantiKeyboard/shanti-ibus.flatpakref` in a clean Flatpak user installation; the deployed x86_64 commit carries `ostree.collection-binding = org.shanti.ShantiIbus`. The same `.flatpakref` replaced an older `shanti-alpha.1.4` user installation and reported version `shanti-alpha.1.8`.
- [x] Verified `shanti-beta.1` (2026-12-31): GitHub Actions release run `52898401876` built and attested both x86_64 and aarch64 bundles, published the signed OSTree repository, and created the non-prerelease GitHub Release. In an isolated `FLATPAK_USER_DIR`, `shanti-ibus.flatpakref`, `shanti-ibus.flatpakrepo`, and `repo/summary` all returned HTTP 200; GPG-verified install reported version `shanti-beta.1` on branch `stable` (commit `ce9152217bd7`) with `ostree.collection-binding = 'org.shanti.ShantiIbus'`.
- [x] Local GNOME 51 SDK verification (2026-11-30): the full production Flatpak build ran `cargo fmt --check`, `cargo test` and `cargo clippy --all-targets -- -D warnings` for every `shanti-*` crate, built both binaries in release mode, and the resulting bundle passed the CI smoke checks.
- [ ] Real Bengali input and host-integration recovery are not covered by CI.

These statuses describe the runs observed on the review date. Check the [Actions page](https://github.com/OG-VIBERS/ShantiKeyboard/actions) for newer results.

## 5. Release and distribution

- [x] Release workflow exists for tags matching `shanti-alpha.*` and `shanti-beta.*`.
- [x] Workflow is configured to create prereleases for `shanti-alpha.*`, full/latest releases for `shanti-beta.*`, and upload Flatpak bundles/checksums.
- [x] Workflow is configured to create build-provenance attestations.
- [x] Release workflow builds x86_64 and aarch64 IBus Flatpak bundles with checksums and provenance attestations and attaches them to the prerelease.
- [x] Verify a successful tagged release run and inspect both IBus Flatpak bundles, checksums and attestations.
- [x] Publish the first Shanti GitHub Release.
- [x] Publish the Flatpak through a hosted OSTree repository before describing remote/`.flatpakref` installation as available.

**Current distribution state:** the project lives at `https://github.com/OG-VIBERS/ShantiKeyboard`; `shanti-beta.1` (2026-12-31) is the latest public beta release cut from `beta`, published as a full/latest GitHub Release with x86_64 and aarch64 IBus bundles, checksums and attestations. The signed OSTree repository and install descriptors are published at `https://og-vibers.github.io/ShantiKeyboard/`; the `FLATPAK_REPO_SIGNING_KEY` Actions secret holds the private half of the repository key whose public half is committed at `tools/flatpak/shanti-ibus-repo-signing-key.asc`. `release-tag.txt` contains the current release tag; `version.txt` remains the inherited upstream project version.

## 6. Documentation

- [x] English and Bangla README describe the fork.
- [x] Installation, development, architecture, input-method, troubleshooting and uninstallation guides exist.
- [x] Flatpak guide documents the in-app GNOME IBus setup and hosted repository installs.
- [x] Documentation distinguishes CI/build evidence from functional desktop verification.
- [x] A single gap register exists at [`STATUS.md`](STATUS.md).
- [ ] Re-review documentation whenever the host integration implementation or its permissions change.

## 7. Release readiness definition

Do not describe Shanti as generally released until:
- [x] A tagged release run passes and publishes x86_64 and aarch64 IBus Flatpak bundles, checksums and provenance.
- [x] GUI startup and actual Bengali input are verified through IBus on GNOME. (confirmed 2026-12-26)
- [ ] Uninstallation preserves unrelated files and handles the intended data/cache choices.
- [ ] Flatpak GNOME registration is tested for conflicts, recovery, session persistence and removal.
- [x] User-facing installation instructions match the actual published artifacts and supported environments.
