//! Raw `extern "C"` declarations for the small libibus / GLib / xkbcommon
//! surface the engine uses. Everything here is `unsafe`; the safe wrappers
//! live in [`crate::sys`], [`crate::keymap`] and [`crate::component`].
#![allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    clippy::missing_safety_doc,
    clippy::not_unsafe_ptr_arg_deref
)]

use std::ffi::{c_char, c_int, c_uint, c_void};

pub type gboolean = c_int;
pub type gpointer = *mut c_void;
pub type gulong = std::ffi::c_ulong;

pub const G_USEC_PER_SEC: i64 = 1_000_000;
pub const XKB_CONTEXT_NO_FLAGS: c_int = 0;
pub const XKB_KEYMAP_COMPILE_NO_FLAGS: c_int = 0;
pub const XKB_KEY_NoSymbol: u32 = 0;
pub const IBUS_ENGINE_PREEDIT_COMMIT: c_uint = 1;
pub const IBUS_ORIENTATION_VERTICAL: c_uint = 0;
pub const IBUS_ORIENTATION_HORIZONTAL: c_uint = 1;

#[repr(C)]
pub struct xkb_rule_names {
    pub rules: *const c_char,
    pub model: *const c_char,
    pub layout: *const c_char,
    pub variant: *const c_char,
    pub options: *const c_char,
}

extern "C" {
    // libibus
    pub fn ibus_init();
    pub fn ibus_main();
    pub fn ibus_quit();

    pub fn ibus_bus_new() -> *mut c_void;
    pub fn ibus_bus_get_connection(bus: *mut c_void) -> *mut c_void;
    pub fn ibus_bus_request_name(bus: *mut c_void, name: *const c_char, flags: c_uint) -> c_int;
    pub fn ibus_bus_register_component(bus: *mut c_void, component: *mut c_void) -> gboolean;
    pub fn ibus_bus_set_global_engine_async(
        bus: *mut c_void,
        name: *const c_char,
        wait: c_int,
        cancellable: *mut c_void,
        callback: *const c_void,
        user_data: gpointer,
    );

    pub fn ibus_component_new(
        name: *const c_char,
        description: *const c_char,
        version: *const c_char,
        license: *const c_char,
        author: *const c_char,
        homepage: *const c_char,
        command: *const c_char,
        textdomain: *const c_char,
    ) -> *mut c_void;
    pub fn ibus_component_add_engine(component: *mut c_void, engine: *mut c_void);
    pub fn ibus_engine_desc_new(
        name: *const c_char,
        longname: *const c_char,
        description: *const c_char,
        language: *const c_char,
        license: *const c_char,
        author: *const c_char,
        icon: *const c_char,
        layout: *const c_char,
    ) -> *mut c_void;

    pub fn ibus_factory_new(connection: *mut c_void) -> *mut c_void;
    pub fn ibus_engine_new(
        engine_name: *const c_char,
        path: *const c_char,
        connection: *mut c_void,
    ) -> *mut c_void;

    pub fn ibus_lookup_table_new(
        page_size: c_uint,
        cursor_pos: c_int,
        round: gboolean,
        has_prev_page: gboolean,
    ) -> *mut c_void;
    pub fn ibus_lookup_table_clear(table: *mut c_void);
    pub fn ibus_lookup_table_append_candidate(table: *mut c_void, text: *mut c_void);
    pub fn ibus_lookup_table_set_orientation(table: *mut c_void, orientation: c_uint);
    pub fn ibus_lookup_table_set_cursor_pos(table: *mut c_void, cursor_pos: c_int);

    pub fn ibus_text_new_from_string(text: *const c_char) -> *mut c_void;
    pub fn ibus_text_get_length(text: *const c_void) -> c_uint;

    pub fn ibus_engine_update_preedit_text_with_mode(
        engine: *mut c_void,
        text: *mut c_void,
        length: c_uint,
        visible: gboolean,
        mode: c_uint,
    );
    pub fn ibus_engine_update_auxiliary_text(
        engine: *mut c_void,
        text: *mut c_void,
        visible: gboolean,
    );
    pub fn ibus_engine_update_lookup_table(
        engine: *mut c_void,
        lookup_table: *mut c_void,
        visible: gboolean,
    );
    pub fn ibus_engine_hide_preedit_text(engine: *mut c_void);
    pub fn ibus_engine_hide_auxiliary_text(engine: *mut c_void);
    pub fn ibus_engine_hide_lookup_table(engine: *mut c_void);
    pub fn ibus_engine_commit_text(engine: *mut c_void, text: *mut c_void);

    // GLib
    pub fn g_signal_connect_data(
        instance: gpointer,
        detailed_signal: *const c_char,
        c_handler: *const c_void,
        data: gpointer,
        destroy_data: *const c_void,
        connect_flags: c_uint,
    ) -> gulong;
    pub fn g_object_unref(object: gpointer);
    pub fn g_object_ref_sink(object: gpointer) -> gpointer;
    pub fn g_free(mem: gpointer);
    pub fn g_strdup(text: *const c_char) -> *mut c_char;
    pub fn g_get_monotonic_time() -> i64;

    // xkbcommon
    pub fn xkb_context_new(flags: c_int) -> *mut c_void;
    pub fn xkb_keymap_new_from_names(
        context: *mut c_void,
        names: *const xkb_rule_names,
        flags: c_int,
    ) -> *mut c_void;
    pub fn xkb_state_new(keymap: *mut c_void) -> *mut c_void;
    pub fn xkb_state_key_get_one_sym(state: *mut c_void, key: u32) -> u32;
    pub fn xkb_context_unref(context: *mut c_void);
    pub fn xkb_keymap_unref(keymap: *mut c_void);
    pub fn xkb_state_unref(state: *mut c_void);
}
