//! Layout converter port.
//!
//! Reached from the top bar's layout popover ("Install a layout"): v1/v2 JSON
//! and Avro Keyboard 5 XML files are converted and copied into the user
//! layouts directory, matching the retired Qt `LayoutConverter`.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use serde_json::Value;

/// Upper bound on imported layout file size (16 MiB).
const MAX_LAYOUT_FILE_BYTES: u64 = 16 * 1024 * 1024;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Strip control characters (`\r`, `\n`, `\0`) from layout metadata so an
/// imported Avro layout can never inject INI keys into `Shanti.conf`.
fn sanitize_name(value: &str) -> String {
    value
        .chars()
        .filter(|&c| c != '\r' && c != '\n' && c != '\0')
        .collect()
}

/// Result of a layout conversion operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversionResult {
    Ok,
    UnsupportedLayout,
    OpenError,
    SaveError,
}

/// Cached key conversion map from pre-v3 / Avro key names to v3 key names.
fn key_conversion_map() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = HashMap::new();
        m.insert("Key_0_AltGr", "Key_0_AltGr");
        m.insert("Key_0_Normal", "Key_0_Normal");
        m.insert("Key_0_Shift", "Key_ParenRight_Normal");
        m.insert("Key_0_ShiftAltGr", "Key_ParenRight_AltGr");
        m.insert("Key_1_AltGr", "Key_1_AltGr");
        m.insert("Key_1_Normal", "Key_1_Normal");
        m.insert("Key_1_Shift", "Key_Exclaim_Normal");
        m.insert("Key_1_ShiftAltGr", "Key_Exclaim_AltGr");
        m.insert("Key_2_AltGr", "Key_2_AltGr");
        m.insert("Key_2_Normal", "Key_2_Normal");
        m.insert("Key_2_Shift", "Key_At_Normal");
        m.insert("Key_2_ShiftAltGr", "Key_At_AltGr");
        m.insert("Key_3_AltGr", "Key_3_AltGr");
        m.insert("Key_3_Normal", "Key_3_Normal");
        m.insert("Key_3_Shift", "Key_Hash_Normal");
        m.insert("Key_3_ShiftAltGr", "Key_Hash_AltGr");
        m.insert("Key_4_AltGr", "Key_4_AltGr");
        m.insert("Key_4_Normal", "Key_4_Normal");
        m.insert("Key_4_Shift", "Key_Dollar_Normal");
        m.insert("Key_4_ShiftAltGr", "Key_Dollar_AltGr");
        m.insert("Key_5_AltGr", "Key_5_AltGr");
        m.insert("Key_5_Normal", "Key_5_Normal");
        m.insert("Key_5_Shift", "Key_Percent_Normal");
        m.insert("Key_5_ShiftAltGr", "Key_Percent_AltGr");
        m.insert("Key_6_AltGr", "Key_6_AltGr");
        m.insert("Key_6_Normal", "Key_6_Normal");
        m.insert("Key_6_Shift", "Key_Circum_Normal");
        m.insert("Key_6_ShiftAltGr", "Key_Circum_AltGr");
        m.insert("Key_7_AltGr", "Key_7_AltGr");
        m.insert("Key_7_Normal", "Key_7_Normal");
        m.insert("Key_7_Shift", "Key_Ampersand_Normal");
        m.insert("Key_7_ShiftAltGr", "Key_Ampersand_AltGr");
        m.insert("Key_8_AltGr", "Key_8_AltGr");
        m.insert("Key_8_Normal", "Key_8_Normal");
        m.insert("Key_8_Shift", "Key_Asterisk_Normal");
        m.insert("Key_8_ShiftAltGr", "Key_Asterisk_AltGr");
        m.insert("Key_9_AltGr", "Key_9_AltGr");
        m.insert("Key_9_Normal", "Key_9_Normal");
        m.insert("Key_9_Shift", "Key_ParenLeft_Normal");
        m.insert("Key_9_ShiftAltGr", "Key_ParenLeft_AltGr");
        m.insert("Key_A_AltGr", "Key_a_AltGr");
        m.insert("Key_A_Normal", "Key_a_Normal");
        m.insert("Key_A_Shift", "Key_A_Normal");
        m.insert("Key_A_ShiftAltGr", "Key_A_AltGr");
        m.insert("Key_B_AltGr", "Key_b_AltGr");
        m.insert("Key_B_Normal", "Key_b_Normal");
        m.insert("Key_B_Shift", "Key_B_Normal");
        m.insert("Key_B_ShiftAltGr", "Key_B_AltGr");
        m.insert("Key_BackQuote_AltGr", "Key_Grave_AltGr");
        m.insert("Key_BackQuote_Normal", "Key_Grave_Normal");
        m.insert("Key_BackQuote_Shift", "Key_Tilde_Normal");
        m.insert("Key_BackQuote_ShiftAltGr", "Key_Tilde_AltGr");
        m.insert("Key_BackSlash_AltGr", "Key_BackSlash_AltGr");
        m.insert("Key_BackSlash_Normal", "Key_BackSlash_Normal");
        m.insert("Key_BackSlash_Shift", "Key_Bar_Normal");
        m.insert("Key_BackSlash_ShiftAltGr", "Key_Bar_AltGr");
        m.insert("Key_C_AltGr", "Key_c_AltGr");
        m.insert("Key_C_Normal", "Key_c_Normal");
        m.insert("Key_C_Shift", "Key_C_Normal");
        m.insert("Key_C_ShiftAltGr", "Key_C_AltGr");
        m.insert("Key_CloseBracket_AltGr", "Key_BracketRight_AltGr");
        m.insert("Key_CloseBracket_Normal", "Key_BracketRight_Normal");
        m.insert("Key_CloseBracket_Shift", "Key_BraceRight_Normal");
        m.insert("Key_CloseBracket_ShiftAltGr", "Key_BraceRight_AltGr");
        m.insert("Key_Comma_AltGr", "Key_Comma_AltGr");
        m.insert("Key_Comma_Normal", "Key_Comma_Normal");
        m.insert("Key_Comma_Shift", "Key_Less_Normal");
        m.insert("Key_Comma_ShiftAltGr", "Key_Less_AltGr");
        m.insert("Key_D_AltGr", "Key_d_AltGr");
        m.insert("Key_D_Normal", "Key_d_Normal");
        m.insert("Key_D_Shift", "Key_D_Normal");
        m.insert("Key_D_ShiftAltGr", "Key_D_AltGr");
        m.insert("Key_E_AltGr", "Key_e_AltGr");
        m.insert("Key_E_Normal", "Key_e_Normal");
        m.insert("Key_E_Shift", "Key_E_Normal");
        m.insert("Key_E_ShiftAltGr", "Key_E_AltGr");
        m.insert("Key_Equals_AltGr", "Key_Equals_AltGr");
        m.insert("Key_Equals_Normal", "Key_Equals_Normal");
        m.insert("Key_Equals_Shift", "Key_Plus_Normal");
        m.insert("Key_Equals_ShiftAltGr", "Key_Plus_AltGr");
        m.insert("Key_F_AltGr", "Key_f_AltGr");
        m.insert("Key_F_Normal", "Key_f_Normal");
        m.insert("Key_F_Shift", "Key_F_Normal");
        m.insert("Key_F_ShiftAltGr", "Key_F_AltGr");
        m.insert("Key_G_AltGr", "Key_g_AltGr");
        m.insert("Key_G_Normal", "Key_g_Normal");
        m.insert("Key_G_Shift", "Key_G_Normal");
        m.insert("Key_G_ShiftAltGr", "Key_G_AltGr");
        m.insert("Key_H_AltGr", "Key_h_AltGr");
        m.insert("Key_H_Normal", "Key_h_Normal");
        m.insert("Key_H_Shift", "Key_H_Normal");
        m.insert("Key_H_ShiftAltGr", "Key_H_AltGr");
        m.insert("Key_I_AltGr", "Key_i_AltGr");
        m.insert("Key_I_Normal", "Key_i_Normal");
        m.insert("Key_I_Shift", "Key_I_Normal");
        m.insert("Key_I_ShiftAltGr", "Key_I_AltGr");
        m.insert("Key_J_AltGr", "Key_j_AltGr");
        m.insert("Key_J_Normal", "Key_j_Normal");
        m.insert("Key_J_Shift", "Key_J_Normal");
        m.insert("Key_J_ShiftAltGr", "Key_J_AltGr");
        m.insert("Key_K_AltGr", "Key_k_AltGr");
        m.insert("Key_K_Normal", "Key_k_Normal");
        m.insert("Key_K_Shift", "Key_K_Normal");
        m.insert("Key_K_ShiftAltGr", "Key_K_AltGr");
        m.insert("Key_L_AltGr", "Key_l_AltGr");
        m.insert("Key_L_Normal", "Key_l_Normal");
        m.insert("Key_L_Shift", "Key_L_Normal");
        m.insert("Key_L_ShiftAltGr", "Key_L_AltGr");
        m.insert("Key_M_AltGr", "Key_m_AltGr");
        m.insert("Key_M_Normal", "Key_m_Normal");
        m.insert("Key_M_Shift", "Key_M_Normal");
        m.insert("Key_M_ShiftAltGr", "Key_M_AltGr");
        m.insert("Key_Minus_AltGr", "Key_Minus_AltGr");
        m.insert("Key_Minus_Normal", "Key_Minus_Normal");
        m.insert("Key_Minus_Shift", "Key_UnderScore_Normal");
        m.insert("Key_Minus_ShiftAltGr", "Key_UnderScore_AltGr");
        m.insert("Key_N_AltGr", "Key_n_AltGr");
        m.insert("Key_N_Normal", "Key_n_Normal");
        m.insert("Key_N_Shift", "Key_N_Normal");
        m.insert("Key_N_ShiftAltGr", "Key_N_AltGr");
        m.insert("Key_O_AltGr", "Key_o_AltGr");
        m.insert("Key_O_Normal", "Key_o_Normal");
        m.insert("Key_O_Shift", "Key_O_Normal");
        m.insert("Key_O_ShiftAltGr", "Key_O_AltGr");
        m.insert("Key_OpenBracket_AltGr", "Key_BracketLeft_AltGr");
        m.insert("Key_OpenBracket_Normal", "Key_BracketLeft_Normal");
        m.insert("Key_OpenBracket_Shift", "Key_BraceLeft_Normal");
        m.insert("Key_OpenBracket_ShiftAltGr", "Key_BraceLeft_AltGr");
        m.insert("Key_P_AltGr", "Key_p_AltGr");
        m.insert("Key_P_Normal", "Key_p_Normal");
        m.insert("Key_P_Shift", "Key_P_Normal");
        m.insert("Key_P_ShiftAltGr", "Key_P_AltGr");
        m.insert("Key_Period_AltGr", "Key_Period_AltGr");
        m.insert("Key_Period_Normal", "Key_Period_Normal");
        m.insert("Key_Period_Shift", "Key_Greater_Normal");
        m.insert("Key_Period_ShiftAltGr", "Key_Greater_AltGr");
        m.insert("Key_Q_AltGr", "Key_q_AltGr");
        m.insert("Key_Q_Normal", "Key_q_Normal");
        m.insert("Key_Q_Shift", "Key_Q_Normal");
        m.insert("Key_Q_ShiftAltGr", "Key_Q_AltGr");
        m.insert("Key_Quote_AltGr", "Key_Apostrophe_AltGr");
        m.insert("Key_Quote_Normal", "Key_Apostrophe_Normal");
        m.insert("Key_Quote_Shift", "Key_Quote_Normal");
        m.insert("Key_Quote_ShiftAltGr", "Key_Quote_AltGr");
        m.insert("Key_R_AltGr", "Key_r_AltGr");
        m.insert("Key_R_Normal", "Key_r_Normal");
        m.insert("Key_R_Shift", "Key_R_Normal");
        m.insert("Key_R_ShiftAltGr", "Key_R_AltGr");
        m.insert("Key_S_AltGr", "Key_s_AltGr");
        m.insert("Key_S_Normal", "Key_s_Normal");
        m.insert("Key_S_Shift", "Key_S_Normal");
        m.insert("Key_S_ShiftAltGr", "Key_S_AltGr");
        m.insert("Key_Semicolon_AltGr", "Key_Semicolon_AltGr");
        m.insert("Key_Semicolon_Normal", "Key_Semicolon_Normal");
        m.insert("Key_Semicolon_Shift", "Key_Colon_Normal");
        m.insert("Key_Semicolon_ShiftAltGr", "Key_Colon_AltGr");
        m.insert("Key_Slash_AltGr", "Key_Slash_AltGr");
        m.insert("Key_Slash_Normal", "Key_Slash_Normal");
        m.insert("Key_Slash_Shift", "Key_Question_Normal");
        m.insert("Key_Slash_ShiftAltGr", "Key_Question_AltGr");
        m.insert("Key_T_AltGr", "Key_t_AltGr");
        m.insert("Key_T_Normal", "Key_t_Normal");
        m.insert("Key_T_Shift", "Key_T_Normal");
        m.insert("Key_T_ShiftAltGr", "Key_T_AltGr");
        m.insert("Key_U_AltGr", "Key_u_AltGr");
        m.insert("Key_U_Normal", "Key_u_Normal");
        m.insert("Key_U_Shift", "Key_U_Normal");
        m.insert("Key_U_ShiftAltGr", "Key_U_AltGr");
        m.insert("Key_V_AltGr", "Key_v_AltGr");
        m.insert("Key_V_Normal", "Key_v_Normal");
        m.insert("Key_V_Shift", "Key_V_Normal");
        m.insert("Key_V_ShiftAltGr", "Key_V_AltGr");
        m.insert("Key_W_AltGr", "Key_w_AltGr");
        m.insert("Key_W_Normal", "Key_w_Normal");
        m.insert("Key_W_Shift", "Key_W_Normal");
        m.insert("Key_W_ShiftAltGr", "Key_W_AltGr");
        m.insert("Key_X_AltGr", "Key_x_AltGr");
        m.insert("Key_X_Normal", "Key_x_Normal");
        m.insert("Key_X_Shift", "Key_X_Normal");
        m.insert("Key_X_ShiftAltGr", "Key_X_AltGr");
        m.insert("Key_Y_AltGr", "Key_y_AltGr");
        m.insert("Key_Y_Normal", "Key_y_Normal");
        m.insert("Key_Y_Shift", "Key_Y_Normal");
        m.insert("Key_Y_ShiftAltGr", "Key_Y_AltGr");
        m.insert("Key_Z_AltGr", "Key_z_AltGr");
        m.insert("Key_Z_Normal", "Key_z_Normal");
        m.insert("Key_Z_Shift", "Key_Z_Normal");
        m.insert("Key_Z_ShiftAltGr", "Key_Z_AltGr");
        m.insert("Num0", "Num0");
        m.insert("Num1", "Num1");
        m.insert("Num2", "Num2");
        m.insert("Num3", "Num3");
        m.insert("Num4", "Num4");
        m.insert("Num5", "Num5");
        m.insert("Num6", "Num6");
        m.insert("Num7", "Num7");
        m.insert("Num8", "Num8");
        m.insert("Num9", "Num9");
        m.insert("NumAdd", "NumAdd");
        m.insert("NumDecimal", "NumDecimal");
        m.insert("NumDivide", "NumDivide");
        m.insert("NumMultiply", "NumMultiply");
        m.insert("NumSubtract", "NumSubtract");
        // Fix the previous layout format bug. Issue #98
        m.insert("Key_BackBracket_AltGr", "Key_BackSlash_AltGr");
        m.insert("Key_BackBracket_Normal", "Key_BackSlash_Normal");
        m.insert("Key_BackBracket_Shift", "Key_Bar_Normal");
        m.insert("Key_BackBracket_ShiftAltGr", "Key_Bar_AltGr");
        m
    })
}

fn unescape_xml(escaped: &str) -> String {
    escaped
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&apos;", "'")
        .replace("&quot;", "\"")
}

/// Text content of an element body, with CDATA unwrapped.
///
/// Avro Keyboard writes every value inside `<![CDATA[...]]>`, where entities
/// are literal, so only plain text is unescaped.
fn element_text(body: &str) -> String {
    let body = body.trim();
    if let Some(text) = body
        .strip_prefix("<![CDATA[")
        .and_then(|text| text.strip_suffix("]]>"))
    {
        return text.trim().to_string();
    }
    unescape_xml(body)
}

/// Collect `(element, text)` for every leaf element, in document order.
///
/// The Avro format is flat: each start tag is paired with the matching end tag,
/// and values may span lines or sit inside CDATA sections. Scans forward in a
/// single pass so deeply nested containers never trigger quadratic rescanning.
fn xml_elements(xml: &str) -> Vec<(String, String)> {
    let mut elements = Vec::new();
    let mut cursor = 0;

    while let Some(offset) = xml[cursor..].find('<') {
        let start = cursor + offset;
        let rest = &xml[start..];

        if rest.starts_with("<![CDATA[") {
            cursor = rest
                .find("]]>")
                .map(|end| start + end + 3)
                .unwrap_or(xml.len());
            continue;
        }
        if rest.starts_with("<!--") {
            cursor = rest
                .find("-->")
                .map(|end| start + end + 3)
                .unwrap_or(xml.len());
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") || rest.starts_with("</") {
            let terminator = if rest.starts_with("<?") { "?>" } else { ">" };
            cursor = rest
                .find(terminator)
                .map(|end| start + end + terminator.len())
                .unwrap_or(xml.len());
            continue;
        }

        let name_start = start + 1;
        let name_end = xml[name_start..]
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .map(|end| name_start + end)
            .unwrap_or(xml.len());
        if name_end == name_start {
            cursor = name_start;
            continue;
        }
        let name = &xml[name_start..name_end];
        let Some(tag_len) = xml[name_end..].find('>') else {
            break;
        };
        let content_start = name_end + tag_len + 1;
        if xml[..name_end + tag_len].trim_end().ends_with('/') {
            cursor = content_start;
            continue;
        }

        // Advance past plain text, CDATA, and comments to the next markup token.
        let mut scan = content_start;
        let close_start = loop {
            let Some(rel) = xml[scan..].find('<') else {
                break None;
            };
            let pos = scan + rel;
            let tail = &xml[pos..];
            if let Some(cdata) = tail.strip_prefix("<![CDATA[") {
                match cdata.find("]]>") {
                    Some(end) => scan = pos + "<![CDATA[".len() + end + 3,
                    None => break None,
                }
            } else if let Some(comment) = tail.strip_prefix("<!--") {
                match comment.find("-->") {
                    Some(end) => scan = pos + "<!--".len() + end + 3,
                    None => break None,
                }
            } else {
                break Some(pos);
            }
        };

        let Some(close_start) = close_start else {
            cursor = content_start;
            continue;
        };

        if let Some(after_close) = xml[close_start..]
            .strip_prefix("</")
            .and_then(|s| s.strip_prefix(name))
        {
            let next = after_close.chars().next();
            if next.is_some_and(|c| c == '>' || c.is_whitespace()) {
                let close_end = xml[close_start..]
                    .find('>')
                    .map(|end| close_start + end + 1)
                    .unwrap_or(xml.len());
                let body = &xml[content_start..close_start];
                elements.push((name.to_string(), element_text(body)));
                cursor = close_end;
                continue;
            }
        }

        // Container element: continue scanning inside it.
        cursor = content_start;
    }

    elements
}

/// Map an Avro key element name to the v3 key name.
fn normalized_avro_key(name: &str) -> String {
    let mut key = name.to_string();
    for (from, to) in [
        ("OEM1", "Semicolon"),
        ("OEM2", "Slash"),
        ("OEM3", "BackQuote"),
        ("OEM4", "OpenBracket"),
        ("OEM5", "BackSlash"),
        ("OEM6", "CloseBracket"),
        ("OEM7", "Quote"),
        ("MINUS", "Minus"),
        ("PLUS", "Equals"),
        ("PERIOD", "Period"),
        ("COMMA", "Comma"),
    ] {
        if key.contains(from) {
            key = key.replace(from, to);
        }
    }
    key_conversion_map()
        .get(key.as_str())
        .copied()
        .unwrap_or(key.as_str())
        .to_string()
}

/// Convert a v1 layout object to v3 and save to `save_path`.
fn convert_layout_format(layout: Value, save_path: &Path) -> ConversionResult {
    let old_keys = layout
        .get("layout")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or(serde_json::Map::new());

    let mut new_keys = serde_json::Map::new();
    for (k, v) in old_keys {
        let new_key = key_conversion_map()
            .get(k.as_str())
            .copied()
            .unwrap_or(k.as_str());
        new_keys.insert(new_key.to_string(), v);
    }

    let developer = layout
        .get("info")
        .and_then(|i| i.get("layout"))
        .and_then(|l| l.get("developer"))
        .cloned()
        .unwrap_or(Value::Null);
    let name = layout
        .get("info")
        .and_then(|i| i.get("layout"))
        .and_then(|l| l.get("name"))
        .cloned()
        .unwrap_or(Value::Null);
    let version = layout
        .get("info")
        .and_then(|i| i.get("layout"))
        .and_then(|l| l.get("version"))
        .cloned()
        .unwrap_or(Value::Null);

    let mut info_layout = serde_json::Map::new();
    info_layout.insert("developer".to_string(), developer);
    info_layout.insert("name".to_string(), name);
    info_layout.insert("version".to_string(), version);

    let mut info = serde_json::Map::new();
    if let Some(name) = info_layout
        .get("name")
        .and_then(Value::as_str)
        .map(sanitize_name)
    {
        info_layout.insert("name".to_string(), Value::String(name));
    }

    info.insert("layout".to_string(), Value::Object(info_layout));
    info.insert("type".to_string(), Value::String("fixed".to_string()));

    let mut out = serde_json::Map::new();
    out.insert("info".to_string(), Value::Object(info));
    out.insert("layout".to_string(), Value::Object(new_keys));

    convert_to_v3(Value::Object(out), save_path)
}

/// Convert an Avro Keyboard 5 XML layout to v3 and save to `save_path`.
fn convert_avro_layout(xml_text: &str, save_path: &Path) -> ConversionResult {
    let elements = xml_elements(xml_text);

    // Only Avro Keyboard 5 layouts are supported.
    let version = elements
        .iter()
        .find(|(name, _)| name == "AvroKeyboardVersion")
        .map(|(_, text)| text.as_str());
    if version != Some("5") {
        return ConversionResult::UnsupportedLayout;
    }

    let mut info_layout = serde_json::Map::new();
    let mut layout_dev = serde_json::Map::new();
    let mut keys = serde_json::Map::new();

    for (name, data) in elements {
        if name == "Layout" || name == "KeyData" || name == "AvroKeyboardVersion" {
            continue;
        }

        if !name.contains("Key") && !name.contains("Num") {
            // Metadata conversion.
            match name.as_str() {
                "LayoutName" => {
                    info_layout.insert("name".to_string(), Value::String(sanitize_name(&data)));
                }
                "LayoutVersion" => {
                    info_layout.insert("version".to_string(), Value::String(data));
                }
                "DeveloperName" => {
                    layout_dev.insert("name".to_string(), Value::String(data));
                }
                "DeveloperComment" => {
                    layout_dev.insert("comment".to_string(), Value::String(data));
                }
                _ => {}
            }
        } else {
            keys.insert(normalized_avro_key(&name), Value::String(data));
        }
    }

    // An empty name would be installed but never listed in the layout picker.
    match info_layout.get("name").and_then(Value::as_str) {
        Some(name) if !name.is_empty() => {}
        _ => return ConversionResult::UnsupportedLayout,
    }

    info_layout.insert("developer".to_string(), Value::Object(layout_dev));
    let mut info = serde_json::Map::new();
    if let Some(name) = info_layout
        .get("name")
        .and_then(Value::as_str)
        .map(sanitize_name)
    {
        info_layout.insert("name".to_string(), Value::String(name));
    }

    info.insert("layout".to_string(), Value::Object(info_layout));
    info.insert("type".to_string(), Value::String("fixed".to_string()));

    let mut out = serde_json::Map::new();
    out.insert("info".to_string(), Value::Object(info));
    out.insert("layout".to_string(), Value::Object(keys));

    convert_to_v3(Value::Object(out), save_path)
}

/// Normalize a layout object into format version 3 and save it.
fn convert_to_v3(layout: Value, save_path: &Path) -> ConversionResult {
    let mut layout = layout;
    let mut info = layout
        .get_mut("info")
        .and_then(Value::as_object_mut)
        .cloned()
        .unwrap_or_default();
    let mut info_layout = info
        .get_mut("layout")
        .and_then(Value::as_object_mut)
        .cloned()
        .unwrap_or_default();

    // Legacy phonetic layouts keep their single instructional image,
    // renamed image0 -> image, and adopt the unified "transliteration" type.
    if info.get("type").and_then(Value::as_str) == Some("phonetic") {
        if info_layout.contains_key("image0") {
            let image0 = info_layout.remove("image0").unwrap();
            info_layout.insert("image".to_string(), image0);
        }
        info.insert(
            "type".to_string(),
            Value::String("transliteration".to_string()),
        );
    }
    // v3 no longer stores the Normal/AltGr instructional images for keyed layouts.
    info_layout.remove("image0");
    info_layout.remove("image1");

    if let Some(name) = info_layout
        .get("name")
        .and_then(Value::as_str)
        .map(sanitize_name)
    {
        info_layout.insert("name".to_string(), Value::String(name));
    }

    info.insert("layout".to_string(), Value::Object(info_layout));
    info.insert("version".to_string(), Value::String("3".to_string()));
    if let Some(obj) = layout.as_object_mut() {
        obj.insert("info".to_string(), Value::Object(info));
    }

    save_layout(layout, save_path)
}

/// Save a layout object as JSON to `path` atomically via a unique sibling temp file.
fn save_layout(layout: Value, path: &Path) -> ConversionResult {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    if !parent.as_os_str().is_empty() && std::fs::create_dir_all(parent).is_err() {
        return ConversionResult::SaveError;
    }
    let json = serde_json::to_string_pretty(&layout).unwrap_or_default();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("layout.json");
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".{file_name}.tmp.{}.{seq}", std::process::id()));

    let Ok(mut file) = OpenOptions::new().write(true).create_new(true).open(&tmp) else {
        return ConversionResult::SaveError;
    };
    let write_res = file
        .write_all(json.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    if write_res.is_err() || std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return ConversionResult::SaveError;
    }
    ConversionResult::Ok
}

/// Open and convert a layout file at `path`. Handles v1, v2, v3, and Avro XML.
pub fn convert_layout_format_file(path: &Path) -> ConversionResult {
    if std::fs::metadata(path)
        .map(|m| m.len() > MAX_LAYOUT_FILE_BYTES)
        .unwrap_or(true)
    {
        return ConversionResult::OpenError;
    }
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return ConversionResult::OpenError,
    };

    // Detect Avro XML layout
    if text.trim_start().starts_with("<?xml") || text.trim_start().starts_with("<Avro") {
        let mut save_path = user_save_path(path);
        save_path.set_extension("json");
        return convert_avro_layout(&text, &save_path);
    }

    let layout: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return ConversionResult::OpenError,
    };

    let version = layout
        .get("info")
        .and_then(|i| i.get("version"))
        .and_then(Value::as_str)
        .unwrap_or("");

    let mut save_path = user_save_path(path);
    save_path.set_extension("json");

    match version {
        "1" => convert_layout_format(layout, &save_path),
        "2" => convert_to_v3(layout, &save_path),
        "3" => {
            // v3: just copy to user data dir
            save_layout(layout, &save_path)
        }
        _ => ConversionResult::UnsupportedLayout,
    }
}

/// Determine the user save path for a converted layout.
fn user_save_path(path: &Path) -> PathBuf {
    let user_data_dir = shanti_paths::user_data_dir();
    let layouts_dir = user_data_dir.join("layouts");
    let _ = std::fs::create_dir_all(&layouts_dir);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("layout.json");
    layouts_dir.join(file_name)
}

pub struct LayoutConverter;

impl LayoutConverter {
    pub fn convert_layout_format(path: &Path) -> ConversionResult {
        convert_layout_format_file(path)
    }
}

impl Default for LayoutConverter {
    fn default() -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert_to_value(xml: &str, file_name: &str) -> Value {
        let dir = std::env::temp_dir().join(format!("shanti-layout-tests-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join(file_name);
        assert_eq!(convert_avro_layout(xml, &path), ConversionResult::Ok);
        let text = std::fs::read_to_string(&path).expect("converted layout");
        let _ = std::fs::remove_file(&path);
        serde_json::from_str(&text).expect("converted layout is json")
    }

    #[test]
    fn avro_layout_fixtures_keep_name_and_keys() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut fixtures: Vec<PathBuf> = std::fs::read_dir(&dir)
            .expect("fixture dir")
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("avrolayout"))
            .collect();
        fixtures.sort();
        assert!(!fixtures.is_empty(), "no avrolayout fixtures");

        for path in fixtures {
            let file_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("fixture");
            let xml = std::fs::read_to_string(&path).expect("fixture");
            let layout = convert_to_value(&xml, &format!("{file_name}.json"));

            assert!(
                layout["info"]["layout"]["name"]
                    .as_str()
                    .is_some_and(|name| !name.is_empty()),
                "{file_name}: layout name is empty"
            );
            assert!(
                layout["layout"].as_object().is_some_and(|keys| keys
                    .values()
                    .any(|value| value.as_str().is_some_and(|text| !text.is_empty()))),
                "{file_name}: every key is empty"
            );
        }
    }

    #[test]
    fn avro_cdata_values_are_decoded() {
        let xml = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/avro-cdata.avrolayout"),
        )
        .expect("fixture");
        let layout = convert_to_value(&xml, "cdata.json");

        assert_eq!(layout["info"]["layout"]["name"], "Fixture Layout");
        assert_eq!(layout["info"]["layout"]["version"], "1.0");
        assert_eq!(
            layout["info"]["layout"]["developer"]["name"],
            "Fixture Author"
        );
        assert_eq!(
            layout["info"]["layout"]["developer"]["comment"],
            "First line & second line."
        );
        assert_eq!(layout["info"]["type"], "fixed");
        assert_eq!(layout["info"]["version"], "3");
        assert_eq!(layout["layout"]["Key_a_Normal"], "ا");
        assert_eq!(layout["layout"]["Key_Less_Normal"], "<");
        assert_eq!(layout["layout"]["Key_Exclaim_Normal"], "!");
    }

    #[test]
    fn avro_layout_with_inline_values_still_parses() {
        let xml = "<?xml version=\"1.0\"?>\n\
<Layout>\n\
  <AvroKeyboardVersion>5</AvroKeyboardVersion>\n\
  <LayoutName>Inline Layout</LayoutName>\n\
  <KeyData>\n\
    <Key_A_Normal>a</Key_A_Normal>\n\
  </KeyData>\n\
</Layout>\n";
        let layout = convert_to_value(xml, "inline.json");

        assert_eq!(layout["info"]["layout"]["name"], "Inline Layout");
        assert_eq!(layout["layout"]["Key_a_Normal"], "a");
    }

    #[test]
    fn avro_layout_needs_a_name() {
        let xml = "<?xml version=\"1.0\"?>\n\
<Layout>\n\
  <AvroKeyboardVersion>5</AvroKeyboardVersion>\n\
  <LayoutName>\n    <![CDATA[]]>\n  </LayoutName>\n\
</Layout>\n";
        let dir = std::env::temp_dir().join(format!("shanti-layout-tests-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        assert_eq!(
            convert_avro_layout(xml, &dir.join("nameless.json")),
            ConversionResult::UnsupportedLayout
        );
    }

    #[test]
    fn other_avro_versions_are_unsupported() {
        let xml = "<?xml version=\"1.0\"?>\n\
<Layout>\n\
  <AvroKeyboardVersion>4</AvroKeyboardVersion>\n\
  <LayoutName>Old Layout</LayoutName>\n\
</Layout>\n";
        let dir = std::env::temp_dir().join(format!("shanti-layout-tests-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        assert_eq!(
            convert_avro_layout(xml, &dir.join("old.json")),
            ConversionResult::UnsupportedLayout
        );
    }
}
