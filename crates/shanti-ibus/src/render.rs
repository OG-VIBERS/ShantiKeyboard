//! Rendering of `shanti-core` decisions through libibus.

use shanti_core::ShantiCore;

use crate::ffi;
use crate::sys::{LookupTable, Text};

pub fn preedit(engine: *mut std::ffi::c_void, core: &ShantiCore) {
    let text = Text::new(&core.preedit_text());
    // SAFETY: `engine` is a live IBusEngine for the duration of the callback.
    unsafe {
        ffi::ibus_engine_update_preedit_text_with_mode(
            engine,
            text.as_ptr(),
            text.len(),
            1,
            ffi::IBUS_ENGINE_PREEDIT_COMMIT,
        );
    }
}

pub fn lookup_table(engine: *mut std::ffi::c_void, table: &mut LookupTable, core: &ShantiCore) {
    // Lonely suggestions (for example with the preview/candidate window
    // disabled) have no candidate list. Upstream only updated the lookup
    // table for non-lonely suggestions; calling `set_cursor_pos` on an empty
    // table trips libibus's `g_assert(cursor_pos < len)` and aborts the
    // engine, so only render the preedit in this case.
    if let Some(aux) = core.auxiliary_text() {
        table.clear();
        let text = Text::new(&aux);
        // SAFETY: `engine` is live; `text` is live for the call.
        unsafe {
            ffi::ibus_engine_update_auxiliary_text(engine, text.as_ptr(), 1);
        }

        for index in 0..core.candidate_count() {
            if let Some(candidate) = core.candidate(index) {
                table.append(&candidate);
            }
        }

        if core.candidate_count() > 0 {
            table.set_orientation(core.candidates_horizontal());
            table.set_cursor_pos(core.selection() as i32);
            // Push the populated table to the IBus panel. Without this the
            // candidates are built but never displayed (the upstream shell
            // did this via `ibus_engine_update_lookup_table_fast` inside its
            // preedit update).
            // SAFETY: `engine` and `table` are live for the duration of the call.
            unsafe {
                ffi::ibus_engine_update_lookup_table(engine, table.as_ptr(), 1);
            }
        }
    }
    preedit(engine, core);
}

pub fn reset(engine: *mut std::ffi::c_void, table: &mut LookupTable) {
    table.clear();
    // SAFETY: `engine` is a live IBusEngine.
    unsafe {
        ffi::ibus_engine_hide_preedit_text(engine);
        ffi::ibus_engine_hide_auxiliary_text(engine);
        ffi::ibus_engine_hide_lookup_table(engine);
    }
}

pub fn commit(engine: *mut std::ffi::c_void, table: &mut LookupTable, text: &str) {
    let text = Text::new(text);
    // SAFETY: `engine` is live; `text` is live for the call.
    unsafe {
        ffi::ibus_engine_commit_text(engine, text.as_ptr());
    }
    reset(engine, table);
}
