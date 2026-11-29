# Engine exit after the first keys: root cause

## Symptom

Switching to Shanti types one or two correct Bangla keys, then the engine
disappears and the host XKB source (English) continues. `ibus engine` reports
`No global engine` and no `ibus-engine-shanti` process remains.

## Root cause

`crates/shanti-ibus/src/sys.rs` wrapped `IBusText` in a Rust `Text` type with a
`Drop` that called `g_object_unref`. libibus keeps the `IBusText` pointers
passed to `ibus_engine_update_preedit_text_with_mode`,
`ibus_engine_update_auxiliary_text`, `ibus_engine_commit_text` and
`ibus_lookup_table_append_candidate`; it does not copy them. Dropping `Text`
at the end of each render call therefore left dangling pointers. The first
crash was the lookup table: a later `ibus_lookup_table_clear` double-freed a
candidate. Keeping only the candidate alive moved the crash to the next
preedit/auxiliary update.

The reproduction log ended at the third lookup or at a commit/reset, with the
process gone and no Rust panic (the process was killed by the allocator).

## What introduced it

The Rust rewrite of the IBus shell (`crates/shanti-ibus`, commit `e88f5c1`),
specifically the RAII `Text`/`LookupTable` wrappers in `sys.rs` and their use in
`render.rs`. The previous C++ shell created `IBusText` objects and never freed
them, so the dangling-pointer behaviour was hidden by a leak. This was not
caused by the Arabic keyval fix, the `bd`/`us` advert change, or component
re-registration.

## Fix

`Text` no longer implements `Drop`; the objects are intentionally leaked, which
matches the C++ shell and keeps every pointer libibus retains alive. `Text` is
still used for preedit, auxiliary, candidate and commit text.

## Validation

- `cargo test`, `cargo clippy --all-targets -- -D warnings` and the Flatpak
  build pass.
- Manual IBus test: five consecutive Latin keys produce five
  `UpdateCandidates` actions with no engine exit.
- Real GNOME typing remains a manual check.