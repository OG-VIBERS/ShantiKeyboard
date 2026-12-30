//! Fixed-layout Bangla engine parity tests driving `ShantiCore` directly
//! against the bundled `Probhat.json` and `UniBijoy.json` layouts.
//!
//! Verifies:
//! - `Settings::default()` enables `auto_vowel_form_fixed` and
//!   `auto_chandra_pos_fixed` by default.
//! - `্ + kar -> independent vowel` for all 10 kars plus `্ + ৗ -> ঔ`.
//! - Standalone `kar -> independent vowel` when `AutoVowelForm=true` vs raw
//!   kar when `AutoVowelForm=false`.
//! - `AutoChandraPos=true` moves chandrabindu after the kar (`ক + ঁ + া -> কাঁ`).
//! - `OldReph=true` moves reph before the consonant cluster (`ক + র্ -> র্ক`).
//! - `TraditionalKar=true` inserts ZWNJ before ligature-making kars (`ক + ু`).
//! - `OldKarOrder=true` moves pre-base kars behind consonants and combines
//!   `ে + ক + া -> কো`.

use shanti_config::Settings;
use shanti_core::{KeyAction, ShantiCore};

const SHIFT_MASK: u32 = 1 << 0;
const ALT_R: u32 = 0xffea;
const RELEASE_MASK: u32 = 1 << 30;

fn probhat_path() -> String {
    format!("{}/../../data/Probhat.json", env!("CARGO_MANIFEST_DIR"))
}

fn unibijoy_path() -> String {
    format!("{}/../../data/UniBijoy.json", env!("CARGO_MANIFEST_DIR"))
}

fn core_for(layout_path: &str, extra_settings: &str) -> ShantiCore {
    let ini = format!(
        "[layout]\npath={layout_path}\n[settings]\nFixedLayout\\ShowPrevWin=false\n{extra_settings}"
    );
    ShantiCore::with_settings_store(Some(shanti_config::Config::parse(&ini)))
}

fn type_probhat(c: &mut ShantiCore, keys: &[(u32, u32)]) -> String {
    for &(kv, state) in keys {
        let action = c.key_event(kv, state);
        assert!(
            matches!(action, KeyAction::UpdateCandidates | KeyAction::Swallow),
            "unexpected action for keyval {kv:#x} state {state:#x}: {action:?}"
        );
    }
    c.preedit_text()
}

#[test]
fn settings_default_enables_auto_vowel_and_auto_chandra() {
    let defaults = Settings::default();
    assert!(defaults.auto_vowel_form_fixed);
    assert!(defaults.auto_chandra_pos_fixed);
}

#[test]
fn hasanta_plus_all_ten_kars_produce_independent_vowels() {
    let p = probhat_path();
    let cases: &[(u32, u32, &str)] = &[
        (b'a' as u32, 0, "আ"),
        (b'i' as u32, 0, "ই"),
        (b'e' as u32, 0, "ঈ"),
        (b'u' as u32, 0, "উ"),
        (b'w' as u32, 0, "ঊ"),
        (b'<' as u32, SHIFT_MASK, "ঋ"),
        (b'[' as u32, 0, "এ"),
        (b'{' as u32, SHIFT_MASK, "ঐ"),
        (b']' as u32, 0, "ও"),
        (b'}' as u32, SHIFT_MASK, "ঔ"),
    ];
    for &(kv, state, expected) in cases {
        let mut c = core_for(&p, "");
        let got = type_probhat(&mut c, &[(b'/' as u32, 0), (kv, state)]);
        assert_eq!(got, expected, "্ + {kv:#x} should yield {expected}");
    }

    // Hasanta + AU length mark (AltGr + ']' on Probhat) -> ঔ.
    let mut c = core_for(&p, "");
    c.key_event(b'/' as u32, 0);
    c.key_event(ALT_R, 0);
    c.key_event(b']' as u32, 0);
    c.key_event(ALT_R, RELEASE_MASK);
    assert_eq!(c.preedit_text(), "ঔ");
}

#[test]
fn standalone_kar_respects_auto_vowel_form_setting() {
    let p = probhat_path();
    let mut auto_on = core_for(&p, "FixedLayout\\AutoVowelForm=true\n");
    assert_eq!(type_probhat(&mut auto_on, &[(b'a' as u32, 0)]), "আ");

    let mut auto_off = core_for(&p, "FixedLayout\\AutoVowelForm=false\n");
    assert_eq!(type_probhat(&mut auto_off, &[(b'a' as u32, 0)]), "া");
}

#[test]
fn auto_chandra_position_moves_chandra_after_kar() {
    let p = probhat_path();
    let mut c = core_for(&p, "FixedLayout\\AutoChandraPos=true\n");
    // ক ('k') + ঁ ('>' shifted) + া ('a') -> কাঁ
    let got = type_probhat(
        &mut c,
        &[
            (b'k' as u32, 0),
            (b'>' as u32, SHIFT_MASK),
            (b'a' as u32, 0),
        ],
    );
    assert_eq!(got, "কাঁ");
}

#[test]
fn old_reph_moves_reph_before_consonant() {
    let u = unibijoy_path();
    let mut c = core_for(&u, "FixedLayout\\OldReph=true\n");
    // UniBijoy: 'j' -> ক, 'A' -> র্ => র্ক
    let got = type_probhat(&mut c, &[(b'j' as u32, 0), (b'A' as u32, SHIFT_MASK)]);
    assert_eq!(got, "র্ক");
}

#[test]
fn traditional_kar_joining_inserts_zwnj_before_ligature_kar() {
    let u = unibijoy_path();
    let mut c = core_for(&u, "FixedLayout\\TraditionalKar=true\n");
    // UniBijoy: 'j' -> ক, 's' -> ু => ক + ZWNJ + ু
    let got = type_probhat(&mut c, &[(b'j' as u32, 0), (b's' as u32, 0)]);
    assert_eq!(got, "ক\u{200c}ু");
}

#[test]
fn old_kar_order_moves_pre_base_kar_and_joins_o_kar() {
    let p = probhat_path();
    let mut c = core_for(&p, "FixedLayout\\OldKarOrder=true\n");
    // ি ('i') + ক ('k') -> কি
    assert_eq!(
        type_probhat(&mut c, &[(b'i' as u32, 0), (b'k' as u32, 0)]),
        "কি"
    );

    // ে ('[') + ক ('k') + া ('a') -> কো
    let mut c2 = core_for(&p, "FixedLayout\\OldKarOrder=true\n");
    assert_eq!(
        type_probhat(
            &mut c2,
            &[(b'[' as u32, 0), (b'k' as u32, 0), (b'a' as u32, 0)]
        ),
        "কো"
    );
}
