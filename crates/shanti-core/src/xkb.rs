//! Shanti layout name → XKB layout spec.
//!
//! The IBus component's `layout` field tells GNOME which XKB layout the
//! engine expects. Advertising `bd` (Bangla) makes GNOME switch the host
//! source to Bangla/Jatiya after a few keys, so Shanti stops receiving them.
//! Shanti performs its own transliteration, so the host layout must stay
//! neutral: every Shanti layout advertises `us`.
//!
//! The exact per-layout keyboard view remains the app's own View Layout,
//! which renders `data/<Layout>.json`; GNOME's host viewer cannot show a
//! Shanti-specific map from a Flatpak.

/// The XKB layout spec to advertise for a Shanti layout name.
pub fn xkb_spec_for_name(_name: &str) -> &'static str {
    "us"
}

#[cfg(test)]
mod tests {
    use super::xkb_spec_for_name;

    /// The eight layouts shipped under `data/`, as `info.layout.name` reports
    /// them.
    const SHIPPED: &[&str] = &[
        "Avro Phonetic",
        "Khipro",
        "Probhat",
        "Avro Easy",
        "Borno",
        "Munir Optima",
        "National (Jatiya)",
        "UniBijoy",
    ];

    #[test]
    fn shipped_layouts_advertise_a_neutral_host_layout() {
        for name in SHIPPED {
            assert_eq!(xkb_spec_for_name(name), "us", "layout {name}");
        }
    }

    #[test]
    fn unknown_and_empty_names_stay_neutral() {
        assert_eq!(xkb_spec_for_name(""), "us");
        assert_eq!(xkb_spec_for_name("My Custom Layout"), "us");
        assert_eq!(xkb_spec_for_name("probhat"), "us");
    }
}
