//! US keymap used to normalize keyvals before they reach `shanti-core`.
//!
//! IBus does not change the XKB layout when the target engine is not an xkb
//! engine, so a client on the Arabic (or any non-US) layout keeps sending
//! Arabic keyvals. Translating the physical keycode through a US keymap
//! yields the keyval the core expects.

use std::ffi::CString;

use crate::ffi;

/// IBus reports evdev keycodes (18 = E, 33 = F, 50 = M) while xkbcommon's
/// evdev keycodes file numbers keys X11-style (18 = 9, 33 = P), so the evdev
/// code needs the +8 offset.
pub const XKB_KEYCODE_OFFSET: u32 = 8;

/// Keyvals the core already understands: printable ASCII, the control range
/// and the 0xff00+ keysym block (Return, BackSpace, arrows, modifiers). Only
/// anything else — Arabic, Cyrillic, Bengali and other scripts — needs
/// translating. Modern XKB emits Unicode keysyms (`0x0100_0000` + codepoint)
/// for those scripts, so they must be covered too.
pub fn needs_normalization(keyval: u32) -> bool {
    (0x7f..0xff00).contains(&keyval) || (0x0100_0000..=0x0110_ffff).contains(&keyval)
}

pub struct UsKeymap {
    context: *mut std::ffi::c_void,
    keymap: *mut std::ffi::c_void,
    state: *mut std::ffi::c_void,
}

impl UsKeymap {
    /// Compile the explicit `evdev/pc105/us` keymap. `None` when xkbcommon
    /// cannot provide one (normalization is then disabled, as in the C++).
    pub fn new() -> Option<Self> {
        // SAFETY: xkbcommon returns new references or null.
        unsafe {
            let context = ffi::xkb_context_new(ffi::XKB_CONTEXT_NO_FLAGS);
            if context.is_null() {
                return None;
            }
            let rules = CString::new("evdev").unwrap();
            let model = CString::new("pc105").unwrap();
            let layout = CString::new("us").unwrap();
            let variant = CString::new("").unwrap();
            let names = ffi::xkb_rule_names {
                rules: rules.as_ptr(),
                model: model.as_ptr(),
                layout: layout.as_ptr(),
                variant: variant.as_ptr(),
                options: std::ptr::null(),
            };
            let keymap =
                ffi::xkb_keymap_new_from_names(context, &names, ffi::XKB_KEYMAP_COMPILE_NO_FLAGS);
            if keymap.is_null() {
                ffi::xkb_context_unref(context);
                return None;
            }
            let state = ffi::xkb_state_new(keymap);
            if state.is_null() {
                ffi::xkb_keymap_unref(keymap);
                ffi::xkb_context_unref(context);
                return None;
            }
            Some(Self {
                context,
                keymap,
                state,
            })
        }
    }

    /// The US keyval for a physical key, or `fallback` when it cannot be
    /// mapped. Modifiers are deliberately not fed into the state: the core
    /// still applies Shift/Ctrl/Alt/AltGr from the IBus state.
    pub fn normalize(&self, keyval: u32, keycode: u32) -> u32 {
        if !needs_normalization(keyval) || keycode == 0 {
            return keyval;
        }
        // SAFETY: `self.state` is a live xkb state.
        let sym = unsafe { ffi::xkb_state_key_get_one_sym(self.state, keycode) };
        if sym == ffi::XKB_KEY_NoSymbol {
            keyval
        } else {
            sym
        }
    }
}

impl Drop for UsKeymap {
    fn drop(&mut self) {
        // SAFETY: reverse creation order; each pointer is owned by this value.
        unsafe {
            ffi::xkb_state_unref(self.state);
            ffi::xkb_keymap_unref(self.keymap);
            ffi::xkb_context_unref(self.context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::needs_normalization;

    #[test]
    fn ascii_and_control_keys_are_left_alone() {
        for keyval in [0, 0x41, 0x7e, 0xff00, 0xffff] {
            assert!(!needs_normalization(keyval), "keyval {keyval:#x}");
        }
    }

    #[test]
    fn non_ascii_keys_below_the_keysym_block_are_normalized() {
        for keyval in [0x7f, 0x80, 0x627, 0x4e00, 0xfeff, 0x10009ac, 0x10009c3] {
            assert!(needs_normalization(keyval), "keyval {keyval:#x}");
        }
    }
}
