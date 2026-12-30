use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{cairo, pango, DrawingArea};
use pangocairo::functions::show_layout;

const K_BEZEL_PAD: f64 = 14.0;
const K_KEY_GAP: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal,
    AltGr,
}

/// Colour palette for one shell appearance. The light values are the retired
/// Qt `KeyboardWidget` defaults; the dark values mirror its `dark.qss`.
struct Palette {
    bezel: (f64, f64, f64),
    keycap: (f64, f64, f64),
    key_border: (f64, f64, f64),
    ascii_text: (f64, f64, f64),
    bangla_text: (f64, f64, f64),
    modifier_text: (f64, f64, f64),
    altgr_highlight: (f64, f64, f64),
    altgr_highlight_text: (f64, f64, f64),
}

const LIGHT_PALETTE: Palette = Palette {
    bezel: rgb(0x3a3f47),
    keycap: rgb(0xf5f6f7),
    key_border: rgb(0xc9ccd1),
    ascii_text: rgb(0x7c828c),
    bangla_text: rgb(0x1b3a8f),
    modifier_text: rgb(0x5a6069),
    altgr_highlight: rgb(0x16a394),
    altgr_highlight_text: rgb(0xffffff),
};

const DARK_PALETTE: Palette = Palette {
    bezel: rgb(0x1e2024),
    keycap: rgb(0x383b40),
    key_border: rgb(0x73777c),
    ascii_text: rgb(0x999ca1),
    bangla_text: rgb(0x8cb3e6),
    modifier_text: rgb(0xb3b6ba),
    altgr_highlight: rgb(0x16a394),
    altgr_highlight_text: rgb(0xffffff),
};

/// The shell appearance (`org.gnome.desktop.interface color-scheme`) that the
/// keycap palette follows. Read at paint time so a theme change repaints.
fn palette() -> Palette {
    let dark = gtk::Settings::default()
        .map(|settings| settings.is_gtk_application_prefer_dark_theme())
        .unwrap_or(false);
    if dark {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    }
}

const fn rgb(hex: u32) -> (f64, f64, f64) {
    (
        ((hex >> 16) & 0xff) as f64 / 255.0,
        ((hex >> 8) & 0xff) as f64 / 255.0,
        (hex & 0xff) as f64 / 255.0,
    )
}

struct Key {
    width: f64,
    label: Option<String>,
    ascii_top: Option<String>,
    ascii_bottom: Option<String>,
    key_top_normal: Option<String>,
    key_top_altgr: Option<String>,
    key_bottom_normal: Option<String>,
    key_bottom_altgr: Option<String>,
}

struct KeyboardState {
    rows: Vec<Vec<Key>>,
    mode: Mode,
    total_units: f64,
}

impl KeyboardState {
    fn build_rows() -> Vec<Vec<Key>> {
        let letter = |c: char| -> Key {
            let up = c.to_uppercase().to_string();
            let lo = c.to_lowercase().to_string();
            Key {
                width: 1.0,
                label: None,
                ascii_top: Some(up.clone()),
                ascii_bottom: None,
                key_top_normal: Some(format!("Key_{up}_Normal")),
                key_top_altgr: Some(format!("Key_{up}_AltGr")),
                key_bottom_normal: Some(format!("Key_{lo}_Normal")),
                key_bottom_altgr: Some(format!("Key_{lo}_AltGr")),
            }
        };
        let sym = |bottom: &str, top: &str, key_bottom: &str, key_top: &str, width: f64| -> Key {
            Key {
                width,
                label: None,
                ascii_top: Some(top.to_string()),
                ascii_bottom: Some(bottom.to_string()),
                key_top_normal: Some(format!("{key_top}_Normal")),
                key_top_altgr: Some(format!("{key_top}_AltGr")),
                key_bottom_normal: Some(format!("{key_bottom}_Normal")),
                key_bottom_altgr: Some(format!("{key_bottom}_AltGr")),
            }
        };
        let mod_key = |width: f64, label: &str| -> Key {
            Key {
                width,
                label: Some(label.to_string()),
                ascii_top: None,
                ascii_bottom: None,
                key_top_normal: None,
                key_top_altgr: None,
                key_bottom_normal: None,
                key_bottom_altgr: None,
            }
        };

        let rows: Vec<Vec<Key>> = vec![
            vec![
                sym("`", "~", "Key_Grave", "Key_Tilde", 1.0),
                sym("1", "!", "Key_1", "Key_Exclaim", 1.0),
                sym("2", "@", "Key_2", "Key_At", 1.0),
                sym("3", "#", "Key_3", "Key_Hash", 1.0),
                sym("4", "$", "Key_4", "Key_Dollar", 1.0),
                sym("5", "%", "Key_5", "Key_Percent", 1.0),
                sym("6", "^", "Key_6", "Key_Circum", 1.0),
                sym("7", "&", "Key_7", "Key_Ampersand", 1.0),
                sym("8", "*", "Key_8", "Key_Asterisk", 1.0),
                sym("9", "(", "Key_9", "Key_ParenLeft", 1.0),
                sym("0", ")", "Key_0", "Key_ParenRight", 1.0),
                sym("-", "_", "Key_Minus", "Key_UnderScore", 1.0),
                sym("=", "+", "Key_Equals", "Key_Plus", 1.0),
                mod_key(2.0, "Backspace"),
            ],
            vec![
                mod_key(1.5, "Tab"),
                letter('Q'),
                letter('W'),
                letter('E'),
                letter('R'),
                letter('T'),
                letter('Y'),
                letter('U'),
                letter('I'),
                letter('O'),
                letter('P'),
                sym("[", "{", "Key_BracketLeft", "Key_BraceLeft", 1.0),
                sym("]", "}", "Key_BracketRight", "Key_BraceRight", 1.0),
                sym("\\", "|", "Key_BackSlash", "Key_Bar", 1.5),
            ],
            vec![
                mod_key(1.75, "Caps Lock"),
                letter('A'),
                letter('S'),
                letter('D'),
                letter('F'),
                letter('G'),
                letter('H'),
                letter('J'),
                letter('K'),
                letter('L'),
                sym(";", ":", "Key_Semicolon", "Key_Colon", 1.0),
                sym("'", "\"", "Key_Apostrophe", "Key_Quote", 1.0),
                mod_key(2.25, "Enter"),
            ],
            vec![
                mod_key(2.25, "Shift"),
                letter('Z'),
                letter('X'),
                letter('C'),
                letter('V'),
                letter('B'),
                letter('N'),
                letter('M'),
                sym(",", "<", "Key_Comma", "Key_Less", 1.0),
                sym(".", ">", "Key_Period", "Key_Greater", 1.0),
                sym("/", "?", "Key_Slash", "Key_Question", 1.0),
                mod_key(2.75, "Shift"),
            ],
            vec![
                mod_key(1.25, "Ctrl"),
                mod_key(1.25, "Win"),
                mod_key(1.25, "Alt"),
                mod_key(6.25, ""),
                mod_key(1.25, "Alt"),
                mod_key(1.25, "Menu"),
                mod_key(1.25, "Ctrl"),
            ],
        ];
        rows
    }

    fn new() -> Self {
        let rows = Self::build_rows();
        let mut total_units = 0.0;
        for row in &rows {
            let row_units: f64 = row.iter().map(|k| k.width).sum();
            if row_units > total_units {
                total_units = row_units;
            }
        }
        Self {
            rows,
            mode: Mode::Normal,
            total_units,
        }
    }

    /// Look up the precomputed layer key name without allocating per frame.
    fn glyph<'a>(&self, key_name: Option<&String>, map: &'a BTreeMap<String, String>) -> &'a str {
        match key_name {
            Some(name) => map.get(name).map(String::as_str).unwrap_or(""),
            None => "",
        }
    }
}

pub struct KeyboardWidget {
    area: DrawingArea,
    state: Rc<RefCell<KeyboardState>>,
    keymap: Rc<RefCell<BTreeMap<String, String>>>,
}

impl KeyboardWidget {
    pub fn new() -> Self {
        let state = Rc::new(RefCell::new(KeyboardState::new()));
        let keymap = Rc::new(RefCell::new(BTreeMap::new()));
        let area = DrawingArea::new();
        area.set_hexpand(true);
        area.set_vexpand(true);

        // Natural size follows the Qt widget: the minimum is 60% of the base
        // unit, and the drawing scales to whatever the container gives us.
        {
            area.set_content_width(0);
            area.set_content_height(180);
        }

        let draw_state = Rc::clone(&state);
        let draw_keymap = Rc::clone(&keymap);
        area.set_draw_func(move |area, cr, width, height| {
            draw_keyboard(
                area,
                cr,
                width,
                height,
                &draw_state.borrow(),
                &draw_keymap.borrow(),
            );
        });

        Self {
            area,
            state,
            keymap,
        }
    }

    pub fn widget(&self) -> &DrawingArea {
        &self.area
    }

    pub fn set_keymap(&self, keymap: BTreeMap<String, String>) {
        *self.keymap.borrow_mut() = keymap;
        self.area.queue_draw();
    }

    pub fn set_mode(&self, mode: Mode) {
        self.state.borrow_mut().mode = mode;
        self.area.queue_draw();
    }

    pub fn has_altgr(&self) -> bool {
        let keymap = self.keymap.borrow();
        for (key, value) in keymap.iter() {
            if key.ends_with("_AltGr") && !value.is_empty() && {
                let normal_key = format!("{}_Normal", key.trim_end_matches("_AltGr"));
                keymap.get(&normal_key) != Some(value)
            } {
                return true;
            }
        }
        false
    }
}

impl Default for KeyboardWidget {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
enum HAlign {
    Left,
    #[allow(dead_code)]
    Center,
    Right,
}

#[derive(Clone, Copy)]
enum VAlign {
    Top,
    Center,
    Bottom,
}

fn draw_keyboard(
    area: &DrawingArea,
    cr: &cairo::Context,
    width: i32,
    height: i32,
    state: &KeyboardState,
    keymap: &BTreeMap<String, String>,
) {
    let width = f64::from(width);
    let height = f64::from(height);
    if width <= 0.0 || height <= 0.0 {
        return;
    }

    let palette = palette();

    let bezel_pad = (width * 0.02).clamp(6.0, K_BEZEL_PAD);

    // Bezel fills the whole widget with rounded corners.
    cr.set_source_rgb(palette.bezel.0, palette.bezel.1, palette.bezel.2);
    rounded_rect(cr, 0.0, 0.0, width, height, bezel_pad.min(14.0));
    cr.fill().ok();

    let avail_w = width - 2.0 * bezel_pad;
    let avail_h = height - 2.0 * bezel_pad;
    if avail_w <= 0.0 || avail_h <= 0.0 {
        return;
    }

    let row_count = state.rows.len() as f64;
    let unit = (avail_w / state.total_units).min(avail_h / row_count);
    if unit <= 0.0 {
        return;
    }

    let key_gap = (unit * 0.06).clamp(1.0, K_KEY_GAP);
    let board_w = unit * state.total_units;
    let board_h = unit * row_count;
    let origin_x = bezel_pad + (avail_w - board_w) / 2.0;
    let origin_y = bezel_pad + (avail_h - board_h) / 2.0;

    let ascii_px = (unit * 0.24).max(7.0);
    let bangla_px = (unit * 0.34).max(9.0);
    let mod_px = (unit * 0.22).max(7.0);
    let text_pad = unit * 0.11;

    // Reuse one PangoLayout and three FontDescriptions for the entire frame.
    let pango_layout = area.create_pango_layout(None);
    let mut ascii_font = pango::FontDescription::from_string("Sans");
    ascii_font.set_absolute_size(ascii_px * f64::from(pango::SCALE));
    let mut bangla_font = pango::FontDescription::from_string("Kalpurush, Sans");
    bangla_font.set_absolute_size(bangla_px * f64::from(pango::SCALE));
    let mut mod_font = pango::FontDescription::from_string("Sans");
    mod_font.set_absolute_size(mod_px * f64::from(pango::SCALE));

    for (row_index, row) in state.rows.iter().enumerate() {
        let row_units: f64 = row.iter().map(|key| key.width).sum();
        // Center rows narrower than the widest row (the modifier row).
        let mut x = origin_x + (board_w - row_units * unit) / 2.0;
        let y = origin_y + row_index as f64 * unit;

        for key in row {
            let cell_w = key.width * unit;
            let cap = (
                x + key_gap,
                y + key_gap,
                cell_w - 2.0 * key_gap,
                unit - 2.0 * key_gap,
            );
            x += cell_w;
            draw_cap(
                &pango_layout,
                cr,
                key,
                state,
                keymap,
                cap,
                unit,
                &ascii_font,
                &bangla_font,
                &mod_font,
                text_pad,
                &palette,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cap(
    layout: &pango::Layout,
    cr: &cairo::Context,
    key: &Key,
    state: &KeyboardState,
    keymap: &BTreeMap<String, String>,
    cap: (f64, f64, f64, f64),
    unit: f64,
    ascii_font: &pango::FontDescription,
    bangla_font: &pango::FontDescription,
    mod_font: &pango::FontDescription,
    text_pad: f64,
    palette: &Palette,
) {
    let (cap_x, cap_y, cap_w, cap_h) = cap;
    let highlight = state.mode == Mode::AltGr && is_altgr_trigger(key.label.as_deref());
    let radius = (unit * 0.12).max(3.0);

    let fill = if highlight {
        palette.altgr_highlight
    } else {
        palette.keycap
    };
    cr.set_source_rgb(fill.0, fill.1, fill.2);
    rounded_rect(cr, cap_x, cap_y, cap_w, cap_h, radius);
    cr.fill().ok();

    cr.set_source_rgb(
        palette.key_border.0,
        palette.key_border.1,
        palette.key_border.2,
    );
    cr.set_line_width(1.0);
    rounded_rect(cr, cap_x, cap_y, cap_w, cap_h, radius);
    cr.stroke().ok();

    let inner = (
        cap_x + text_pad,
        cap_y + text_pad,
        (cap_w - 2.0 * text_pad).max(1.0),
        (cap_h - 2.0 * text_pad).max(1.0),
    );

    let is_modifier = key.key_bottom_normal.is_none() && key.key_top_normal.is_none();
    if is_modifier {
        if let Some(label) = &key.label {
            let color = if highlight {
                palette.altgr_highlight_text
            } else {
                palette.modifier_text
            };
            draw_text(
                layout,
                cr,
                label,
                mod_font,
                inner,
                HAlign::Left,
                VAlign::Top,
                color,
            );
        }
        return;
    }

    // ASCII legends live in a narrow left column; the Bangla glyphs get the
    // full inner height on the right so tall matras/conjuncts aren't clipped.
    let top_left = (inner.0, inner.1, inner.2 * 0.45, inner.3 * 0.5);
    let bottom_left = (
        inner.0,
        inner.1 + inner.3 * 0.5,
        inner.2 * 0.45,
        inner.3 * 0.5,
    );
    let right_band = (inner.0 + inner.2 * 0.5, inner.1, inner.2 * 0.5, inner.3);
    let glyph_pad = unit * 0.03;
    let glyph_band = (
        inner.0 + inner.2 * 0.5,
        cap_y + glyph_pad,
        inner.2 * 0.5,
        cap_h - 2.0 * glyph_pad,
    );

    if let Some(text) = &key.ascii_top {
        draw_text(
            layout,
            cr,
            text,
            ascii_font,
            top_left,
            HAlign::Left,
            VAlign::Top,
            palette.ascii_text,
        );
    }
    if let Some(text) = &key.ascii_bottom {
        draw_text(
            layout,
            cr,
            text,
            ascii_font,
            bottom_left,
            HAlign::Left,
            VAlign::Bottom,
            palette.ascii_text,
        );
    }

    let (top_key, bottom_key) = match state.mode {
        Mode::Normal => (key.key_top_normal.as_ref(), key.key_bottom_normal.as_ref()),
        Mode::AltGr => (key.key_top_altgr.as_ref(), key.key_bottom_altgr.as_ref()),
    };
    let bangla_top = state.glyph(top_key, keymap);
    let bangla_bottom = state.glyph(bottom_key, keymap);
    let ascii_top = key.ascii_top.as_deref().unwrap_or("");
    let ascii_bottom = key.ascii_bottom.as_deref().unwrap_or("");
    let show_top = !bangla_top.is_empty() && bangla_top != ascii_top;
    let show_bottom =
        !bangla_bottom.is_empty() && bangla_bottom != ascii_bottom && bangla_bottom != ascii_top;

    if show_top && show_bottom {
        // Two layers: shifted anchored to the top, normal to the bottom.
        draw_glyph(
            layout,
            cr,
            bangla_top,
            bangla_font,
            mod_font,
            glyph_band,
            HAlign::Right,
            VAlign::Top,
            palette.bangla_text,
        );
        draw_glyph(
            layout,
            cr,
            bangla_bottom,
            bangla_font,
            mod_font,
            glyph_band,
            HAlign::Right,
            VAlign::Bottom,
            palette.bangla_text,
        );
    } else if show_top {
        draw_glyph(
            layout,
            cr,
            bangla_top,
            bangla_font,
            mod_font,
            right_band,
            HAlign::Right,
            VAlign::Center,
            palette.bangla_text,
        );
    } else if show_bottom {
        draw_glyph(
            layout,
            cr,
            bangla_bottom,
            bangla_font,
            mod_font,
            glyph_band,
            HAlign::Right,
            VAlign::Bottom,
            palette.bangla_text,
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeycapVisual<'a> {
    Reph,
    Zwnj,
    Zwj,
    Text(&'a str),
}

fn classify_keycap_visual(text: &str) -> KeycapVisual<'_> {
    match text {
        "\u{09B0}\u{09CD}" => KeycapVisual::Reph,
        "\u{200C}" => KeycapVisual::Zwnj,
        "\u{200D}" => KeycapVisual::Zwj,
        other => KeycapVisual::Text(other),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_glyph(
    layout: &pango::Layout,
    cr: &cairo::Context,
    text: &str,
    font: &pango::FontDescription,
    mod_font: &pango::FontDescription,
    rect: (f64, f64, f64, f64),
    h_align: HAlign,
    v_align: VAlign,
    color: (f64, f64, f64),
) {
    match classify_keycap_visual(text) {
        KeycapVisual::Reph => draw_reph_glyph(cr, rect, h_align, v_align, color),
        KeycapVisual::Zwnj => draw_zwnj_icon(cr, rect, h_align, v_align, color),
        KeycapVisual::Zwj => draw_text(layout, cr, "ZWJ", mod_font, rect, h_align, v_align, color),
        KeycapVisual::Text(t) => draw_text(layout, cr, t, font, rect, h_align, v_align, color),
    }
}

/// Draw a vector Bengali Reph stroke positioned above a dotted circle so the
/// Reph keycap is immediately recognizable instead of rendering bare `র্`.
fn draw_reph_glyph(
    cr: &cairo::Context,
    rect: (f64, f64, f64, f64),
    h_align: HAlign,
    v_align: VAlign,
    color: (f64, f64, f64),
) {
    use std::f64::consts::TAU;

    let (x, y, w, h) = rect;
    let size = w.min(h).clamp(10.0, 26.0);
    let r = size * 0.28;
    let cx = match h_align {
        HAlign::Left => x + size * 0.5,
        HAlign::Center => x + w * 0.5,
        HAlign::Right => x + w - size * 0.48,
    };
    let cy = match v_align {
        VAlign::Top => y + size * 0.62,
        VAlign::Center => y + h * 0.58,
        VAlign::Bottom => y + h - size * 0.36,
    };

    cr.save().ok();
    cr.set_source_rgb(color.0, color.1, color.2);
    // Dotted base circle.
    let lw = (size * 0.08).max(1.0);
    cr.set_line_width(lw);
    cr.set_dash(&[size * 0.08, size * 0.08], 0.0);
    cr.new_sub_path();
    cr.arc(cx, cy, r, 0.0, TAU);
    cr.stroke().ok();

    // Solid curved Bengali Reph stroke above-right of the dotted circle.
    cr.set_dash(&[], 0.0);
    cr.set_line_width((size * 0.11).max(1.2));
    cr.set_line_cap(cairo::LineCap::Round);
    cr.move_to(cx - r * 0.15, cy - r * 1.15);
    cr.curve_to(
        cx + r * 0.55,
        cy - r * 1.25,
        cx + r * 0.85,
        cy - r * 1.75,
        cx + r * 0.45,
        cy - r * 2.05,
    );
    cr.stroke().ok();
    cr.restore().ok();
}

/// Draw a crisp left-right divider icon (`<-|->`) representing ZWNJ (`\u200C`).
fn draw_zwnj_icon(
    cr: &cairo::Context,
    rect: (f64, f64, f64, f64),
    h_align: HAlign,
    v_align: VAlign,
    color: (f64, f64, f64),
) {
    let (x, y, w, h) = rect;
    let size = w.min(h).clamp(12.0, 28.0);
    let cx = match h_align {
        HAlign::Left => x + size * 0.5,
        HAlign::Center => x + w * 0.5,
        HAlign::Right => x + w - size * 0.52,
    };
    let cy = match v_align {
        VAlign::Top => y + size * 0.45,
        VAlign::Center => y + h * 0.5,
        VAlign::Bottom => y + h - size * 0.45,
    };

    let half_w = size * 0.44;
    let bar_h = size * 0.36;
    let head = size * 0.14;
    let lw = (size * 0.09).max(1.1);

    cr.save().ok();
    cr.set_source_rgb(color.0, color.1, color.2);
    cr.set_line_width(lw);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);

    // Center divider bar.
    cr.move_to(cx, cy - bar_h);
    cr.line_to(cx, cy + bar_h);
    cr.stroke().ok();

    // Left arrow (`<-`).
    let gap = size * 0.1;
    let lx = cx - half_w;
    cr.move_to(cx - gap, cy);
    cr.line_to(lx, cy);
    cr.move_to(lx + head, cy - head);
    cr.line_to(lx, cy);
    cr.line_to(lx + head, cy + head);
    cr.stroke().ok();

    // Right arrow (`->`).
    let rx = cx + half_w;
    cr.move_to(cx + gap, cy);
    cr.line_to(rx, cy);
    cr.move_to(rx - head, cy - head);
    cr.line_to(rx, cy);
    cr.line_to(rx - head, cy + head);
    cr.stroke().ok();
    cr.restore().ok();
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    layout: &pango::Layout,
    cr: &cairo::Context,
    text: &str,
    font: &pango::FontDescription,
    rect: (f64, f64, f64, f64),
    h_align: HAlign,
    v_align: VAlign,
    color: (f64, f64, f64),
) {
    if text.is_empty() {
        return;
    }

    layout.set_text(text);
    layout.set_font_description(Some(font));

    let (text_w, text_h) = layout.pixel_size();
    let (x, y, w, h) = rect;
    let text_x = match h_align {
        HAlign::Left => x,
        HAlign::Center => x + (w - f64::from(text_w)) / 2.0,
        HAlign::Right => x + w - f64::from(text_w),
    };
    let text_y = match v_align {
        VAlign::Top => y,
        VAlign::Center => y + (h - f64::from(text_h)) / 2.0,
        VAlign::Bottom => y + h - f64::from(text_h),
    };

    cr.set_source_rgb(color.0, color.1, color.2);
    cr.move_to(text_x, text_y);
    show_layout(cr, layout);
}

fn is_altgr_trigger(label: Option<&str>) -> bool {
    // Linux right Alt (AltGr) and Windows Ctrl+Alt both use these caps.
    matches!(label, Some("Ctrl") | Some("Alt"))
}

fn rounded_rect(cr: &cairo::Context, x: f64, y: f64, width: f64, height: f64, radius: f64) {
    use std::f64::consts::FRAC_PI_2;
    use std::f64::consts::PI;

    let radius = radius.min(width / 2.0).min(height / 2.0);
    cr.new_sub_path();
    cr.arc(x + width - radius, y + radius, radius, -FRAC_PI_2, 0.0);
    cr.arc(
        x + width - radius,
        y + height - radius,
        radius,
        0.0,
        FRAC_PI_2,
    );
    cr.arc(x + radius, y + height - radius, radius, FRAC_PI_2, PI);
    cr.arc(x + radius, y + radius, radius, PI, 1.5 * PI);
    cr.close_path();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_special_keycap_visuals() {
        assert_eq!(
            classify_keycap_visual("\u{09B0}\u{09CD}"),
            KeycapVisual::Reph
        );
        assert_eq!(classify_keycap_visual("\u{200C}"), KeycapVisual::Zwnj);
        assert_eq!(classify_keycap_visual("\u{200D}"), KeycapVisual::Zwj);
        assert_eq!(classify_keycap_visual("ক"), KeycapVisual::Text("ক"));
        assert_eq!(classify_keycap_visual("ش"), KeycapVisual::Text("ش"));
    }
}
