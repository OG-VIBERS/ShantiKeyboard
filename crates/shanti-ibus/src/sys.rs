//! Safe RAII wrappers over the libibus objects the shell renders with.

use std::ffi::CString;

use crate::ffi;

pub struct Text(*mut std::ffi::c_void);

impl Text {
    pub fn new(text: &str) -> Self {
        let c = CString::new(text).unwrap_or_default();
        // SAFETY: `c` is a valid NUL-terminated string; libibus copies it.
        let ptr = unsafe { ffi::ibus_text_new_from_string(c.as_ptr()) };
        Self(ptr)
    }

    pub fn as_ptr(&self) -> *mut std::ffi::c_void {
        self.0
    }

    pub fn len(&self) -> u32 {
        // SAFETY: `self.0` is a live IBusText owned by this wrapper.
        unsafe { ffi::ibus_text_get_length(self.0) }
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        // SAFETY: `self.0` was created by `ibus_text_new_from_string`.
        unsafe { ffi::g_object_unref(self.0) }
    }
}

pub struct LookupTable(*mut std::ffi::c_void);

impl LookupTable {
    /// Mirrors `ibus_lookup_table_new(10, 0, TRUE, TRUE)` plus the
    /// `g_object_ref_sink` the C++ shell performed.
    pub fn new() -> Self {
        // SAFETY: libibus returns a new floating reference; sink it.
        let ptr = unsafe { ffi::ibus_lookup_table_new(10, 0, 1, 1) };
        // SAFETY: `ptr` is a valid IBusLookupTable.
        unsafe { ffi::g_object_ref_sink(ptr) };
        Self(ptr)
    }

    pub fn clear(&mut self) {
        // SAFETY: `self.0` is a live IBusLookupTable.
        unsafe { ffi::ibus_lookup_table_clear(self.0) }
    }

    pub fn append(&mut self, text: &str) {
        let text = Text::new(text);
        // SAFETY: both pointers are live for the duration of the call.
        unsafe { ffi::ibus_lookup_table_append_candidate(self.0, text.as_ptr()) }
        // The lookup table keeps the candidate alive; do not unref it here.
        std::mem::forget(text);
    }

    pub fn set_orientation(&mut self, horizontal: bool) {
        let orientation = if horizontal {
            ffi::IBUS_ORIENTATION_HORIZONTAL
        } else {
            ffi::IBUS_ORIENTATION_VERTICAL
        };
        // SAFETY: `self.0` is a live IBusLookupTable.
        unsafe { ffi::ibus_lookup_table_set_orientation(self.0, orientation) }
    }

    pub fn set_cursor_pos(&mut self, pos: i32) {
        // SAFETY: `self.0` is a live IBusLookupTable.
        unsafe { ffi::ibus_lookup_table_set_cursor_pos(self.0, pos) }
    }
}

impl Drop for LookupTable {
    fn drop(&mut self) {
        // SAFETY: `self.0` was created by `ibus_lookup_table_new` and sunk.
        unsafe { ffi::g_object_unref(self.0) }
    }
}
