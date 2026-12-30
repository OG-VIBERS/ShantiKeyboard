//! Fixed Arabic keyboard layout loader and keyval lookup (`Arabic_Standard.json`).
//!
//! Keeps Arabic fixed typing independent of `riti` so Bangla-specific fixed
//! transforms (auto vowel form, chandra position, old reph, kar order) are
//! never applied to Arabic input.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

/// Parsed `Key_*_Normal` / `Key_*_AltGr` / `Num*` map for an Arabic fixed layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArabicFixedMap {
    keys: HashMap<String, String>,
}

impl ArabicFixedMap {
    /// Parse an Arabic fixed layout JSON document if its `language` is `"ar"`
    /// and its type is `"fixed"`. Returns `None` for non-Arabic or non-fixed
    /// documents.
    pub fn parse_if_arabic_fixed(json: &str) -> Option<Self> {
        let doc: Value = serde_json::from_str(json).ok()?;
        let lang = doc.get("language").and_then(Value::as_str).unwrap_or("");
        let type_name = doc
            .get("type")
            .and_then(Value::as_str)
            .or_else(|| {
                doc.get("info")
                    .and_then(|i| i.get("type"))
                    .and_then(Value::as_str)
            })
            .unwrap_or("");
        if lang != "ar" || type_name != "fixed" {
            return None;
        }
        let entries = doc.get("layout")?.as_object()?;
        let mut keys = HashMap::with_capacity(entries.len());
        for (k, v) in entries {
            if let Some(s) = v.as_str() {
                if !s.is_empty() {
                    keys.insert(k.clone(), s.to_string());
                }
            }
        }
        Some(Self { keys })
    }

    /// Look up the Arabic output for an X keysym event.
    pub fn lookup(&self, keyval: u32, shift: bool, altgr: bool, numpad: bool) -> Option<&str> {
        let key_name = keysym_to_layout_key(keyval, shift, numpad)?;
        if key_name.starts_with("Num") {
            return self.keys.get(key_name.as_str()).map(String::as_str);
        }
        let suffix = if altgr { "AltGr" } else { "Normal" };
        let full = format!("{key_name}_{suffix}");
        self.keys.get(&full).map(String::as_str)
    }
}

/// If `path` points to an Arabic fixed layout JSON file, load and return its map.
pub fn load_arabic_fixed_layout(path: &str) -> Option<ArabicFixedMap> {
    if path.is_empty() || !Path::new(path).is_file() {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    ArabicFixedMap::parse_if_arabic_fixed(&text)
}

/// Return true if `configured_path` refers to the bundled Kyo Arabic phonetic layout.
pub fn is_kyo_path(configured_path: &str) -> bool {
    configured_path == "kyo"
        || Path::new(configured_path)
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("kyo.json"))
}

fn keysym_to_layout_key(keyval: u32, shift: bool, numpad: bool) -> Option<String> {
    if numpad {
        let np = match keyval {
            0xffb0 => "Num0",
            0xffb1 => "Num1",
            0xffb2 => "Num2",
            0xffb3 => "Num3",
            0xffb4 => "Num4",
            0xffb5 => "Num5",
            0xffb6 => "Num6",
            0xffb7 => "Num7",
            0xffb8 => "Num8",
            0xffb9 => "Num9",
            0xffaa => "NumMultiply",
            0xffab => "NumAdd",
            0xffad => "NumSubtract",
            0xffae => "NumDecimal",
            0xffaf => "NumDivide",
            _ => "",
        };
        if !np.is_empty() {
            return Some(np.to_string());
        }
    }

    if keyval > 0x7f {
        return None;
    }
    let name = match keyval as u8 {
        b'a'..=b'z' => {
            let ch = char::from(keyval as u8);
            let mapped = if shift { ch.to_ascii_uppercase() } else { ch };
            return Some(format!("Key_{mapped}"));
        }
        b'A'..=b'Z' => {
            let ch = char::from(keyval as u8);
            return Some(format!("Key_{ch}"));
        }
        b'0' => "Key_0",
        b'1' => "Key_1",
        b'2' => "Key_2",
        b'3' => "Key_3",
        b'4' => "Key_4",
        b'5' => "Key_5",
        b'6' => "Key_6",
        b'7' => "Key_7",
        b'8' => "Key_8",
        b'9' => "Key_9",
        b'`' => "Key_Grave",
        b'~' => "Key_Tilde",
        b'!' => "Key_Exclaim",
        b'@' => "Key_At",
        b'#' => "Key_Hash",
        b'$' => "Key_Dollar",
        b'%' => "Key_Percent",
        b'^' => "Key_Circum",
        b'&' => "Key_Ampersand",
        b'*' => "Key_Asterisk",
        b'(' => "Key_ParenLeft",
        b')' => "Key_ParenRight",
        b'-' => "Key_Minus",
        b'_' => "Key_UnderScore",
        b'=' => "Key_Equals",
        b'+' => "Key_Plus",
        b'[' => "Key_BracketLeft",
        b'{' => "Key_BraceLeft",
        b']' => "Key_BracketRight",
        b'}' => "Key_BraceRight",
        b'\\' => "Key_BackSlash",
        b'|' => "Key_Bar",
        b';' => "Key_Semicolon",
        b':' => "Key_Colon",
        b'\'' => "Key_Apostrophe",
        b'"' => "Key_Quote",
        b',' => "Key_Comma",
        b'<' => "Key_Less",
        b'.' => "Key_Period",
        b'>' => "Key_Greater",
        b'/' => "Key_Slash",
        b'?' => "Key_Question",
        _ => return None,
    };
    Some(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARABIC_STANDARD: &str = include_str!("../../../data/Arabic_Standard.json");

    #[test]
    fn parses_arabic_standard_and_maps_layers() {
        let map = ArabicFixedMap::parse_if_arabic_fixed(ARABIC_STANDARD).expect("arabic fixed");
        // Normal letters and digits
        assert_eq!(map.lookup(b'a' as u32, false, false, false), Some("ش"));
        assert_eq!(map.lookup(b'1' as u32, false, false, false), Some("١"));
        // Shift layer (tashkeel / lam-alef)
        assert_eq!(
            map.lookup(b'Q' as u32, true, false, false),
            Some("\u{064E}")
        );
        assert_eq!(map.lookup(b'g' as u32, true, false, false), Some("لأ"));
        // AltGr layer (Western digits, tatweel, extended Arabic letters)
        assert_eq!(map.lookup(b'1' as u32, false, true, false), Some("1"));
        assert_eq!(map.lookup(b'o' as u32, false, true, false), Some("ـ"));
        assert_eq!(map.lookup(b'g' as u32, false, true, false), Some("چ"));
        // Numpad
        assert_eq!(map.lookup(0xffb5, false, false, true), Some("٥"));
        assert_eq!(map.lookup(0xffb5, false, false, false), None);
    }

    #[test]
    fn rejects_non_arabic_or_phonetic_layouts() {
        let kyo = include_str!("../../../data/kyo.json");
        assert!(ArabicFixedMap::parse_if_arabic_fixed(kyo).is_none());
        let probhat = include_str!("../../../data/Probhat.json");
        assert!(ArabicFixedMap::parse_if_arabic_fixed(probhat).is_none());
    }
}
