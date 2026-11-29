# Engine exit after the first keys: root cause

## Symptom

Switching to Shanti types one or two correct Bangla keys, then the engine
disappears and the host XKB source (English) continues. `ibus engine` reports
`No global engine` and no `ibus-engine-shanti` process remains.

## Root cause

`crates/shanti-ibus/src/sys.rs` wrapped `IBusText` in a Rust `Text` type with a
`Drop` that called `g_object_unref`. `LookupTable::append` did this:

```rust
let text = Text::new(text);
ibus_lookup_table_append_candidate(self.0, text.as_ptr());
// text dropped here -> g_object_unref
```

`ibus_lookup_table_append_candidate` keeps the `IBusText` pointer in the lookup
table; it does not copy the object. Dropping `Text` at the end of `append`
therefore left a dangling candidate pointer. The first `ibus_lookup_table_clear`
after a couple of keys could survive by allocator luck; the next clear
double-freed the candidate and killed the engine.

The reproduction log ended exactly at the third lookup:

```text
KEY ... action=UpdateCandidates
RENDER lookup start candidates=2
RENDER aux clear
<process exits; no further log>
```

After changing `append` to keep the candidate alive, the same five-key test
logged every key and the engine process stayed alive.

## What introduced it

The Rust rewrite of the IBus shell (`crates/shanti-ibus`, commit `e88f5c1`),
specifically the RAII `Text`/`LookupTable` wrappers in `sys.rs` and their use in
`render.rs`. The previous C++ shell created `IBusText` objects and never freed
them, so the dangling-pointer behaviour was hidden by a leak. This was not
caused by the Arabic keyval fix, the `bd`/`us` advert change, or component
re-registration.

## Fix

`LookupTable::append` now calls `std::mem::forget(text)` after
`ibus_lookup_table_append_candidate`, transferring the candidate reference to
the lookup table. `Text` is still RAII for preedit, auxiliary and commit text,
which libibus does not retain.

## Validation

- `cargo test`, `cargo clippy --all-targets -- -D warnings` and the Flatpak
  build pass.
- Manual IBus test: five consecutive Latin keys produce five
  `UpdateCandidates` actions with no engine exit.
- Real GNOME typing remains a manual check.