//! Shanti layout name → XKB layout spec.
//!
//! GNOME's "Show Keyboard Layout" resolves the IBus engine's `layout` field
//! against the host's XKB data, so the engine must advertise a name that
//! really exists — the inherited `"default"` is not a layout, which is why the
//! viewer kept showing the previously active source.
//!
//! `xkeyboard-config` ships the Bangla layout `bd` with a single variant,
//! `probhat` (`symbols/bd` has `xkb_symbols "probhat"`). Every other Shanti
//! layout has no XKB counterpart, so it falls back to plain `bd`.
//!
//! This is a name-keyed table, not a per-kind rule: `Probhat` is the only row
//! that is not the default, and it is data rather than a special case in the
//! engine.

/// The XKB layout spec to advertise for a Shanti layout name.
pub fn xkb_spec_for_name(name: &str) -> &'static str {
    match name {
        "Probhat" => "bd(probhat)",
        _ => "bd",
    }
}

#[cfg(test)]
mod tests {
    use super::xkb_spec_for_name;

    /// The eight layouts shipped under `data/`, as `info.layout.name` reports
    /// them.
    const SHIPPED: &[(&str, &str)] = &[
        ("Avro Phonetic", "bd"),
        ("Khipro", "bd"),
        ("Probhat", "bd(probhat)"),
        ("Avro Easy", "bd"),
        ("Borno", "bd"),
        ("Munir Optima", "bd"),
        ("National (Jatiya)", "bd"),
        ("UniBijoy", "bd"),
    ];

    #[test]
    fn shipped_layouts_map_to_real_xkb_specs() {
        for (name, expected) in SHIPPED {
            assert_eq!(xkb_spec_for_name(name), *expected, "layout {name}");
        }
    }

    #[test]
    fn unknown_and_empty_names_fall_back_to_bangla() {
        assert_eq!(xkb_spec_for_name(""), "bd");
        assert_eq!(xkb_spec_for_name("My Custom Layout"), "bd");
        // Case matters: the table is keyed by the stored name.
        assert_eq!(xkb_spec_for_name("probhat"), "bd");
    }
}
