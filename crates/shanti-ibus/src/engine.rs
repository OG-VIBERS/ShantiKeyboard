//! Engine state and the libibus signal callbacks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU32, Ordering};

use shanti_core::{KeyAction, ShantiCore};

use crate::component::{active_layout_spec, build_component, Advertiser};
use crate::ffi::{self, gboolean, gpointer};
use crate::keymap::{UsKeymap, XKB_KEYCODE_OFFSET};
use crate::render;
use crate::sys::LookupTable;

pub struct EngineState {
    pub core: ShantiCore,
    pub engine: *mut c_void,
    pub table: LookupTable,
}

pub struct AppState {
    pub keymap: Option<UsKeymap>,
    pub advert: Option<Advertiser>,
    pub engines: HashMap<usize, EngineState>,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

static NEXT_ID: AtomicU32 = AtomicU32::new(0);

type CreateEngineFn = unsafe extern "C" fn(*mut c_void, *const c_char, gpointer) -> *mut c_void;
type ProcessKeyFn = unsafe extern "C" fn(*mut c_void, u32, u32, u32, gpointer) -> gboolean;
type VoidFn = unsafe extern "C" fn(*mut c_void, gpointer);
type CandidateFn = unsafe extern "C" fn(*mut c_void, u32, u32, u32, gpointer);

fn try_with<R: Copy>(default: R, f: impl FnOnce(&mut AppState) -> R) -> R {
    let result = catch_unwind(AssertUnwindSafe(|| {
        STATE.with(|cell| {
            let Ok(mut borrow) = cell.try_borrow_mut() else {
                log_error!("Re-entrant callback ignored while engine state is borrowed");
                return default;
            };
            let Some(app) = borrow.as_mut() else {
                log_error!("Callback received before shanti engine state was initialized");
                return default;
            };
            f(app)
        })
    }));
    match result {
        Ok(value) => value,
        Err(_) => {
            log_error!("Panic caught at IBus callback boundary");
            default
        }
    }
}

/// `g_signal_connect` is a GLib macro over `g_signal_connect_data`; call the
/// real function with the default flags.
unsafe fn connect(instance: *mut c_void, signal: &CStr, handler: *const c_void, data: gpointer) {
    ffi::g_signal_connect_data(
        instance,
        signal.as_ptr(),
        handler,
        data,
        std::ptr::null(),
        0,
    );
}

unsafe extern "C" fn process_key_event_cb(
    engine_ptr: *mut c_void,
    keyval: u32,
    keycode: u32,
    state: u32,
    _data: gpointer,
) -> gboolean {
    try_with(0, |app| {
        if let Some(advert) = app.advert.as_mut() {
            advert.refresh(false);
        }

        let keyval = match app.keymap.as_ref() {
            Some(keymap) => keymap.normalize(keyval, keycode + XKB_KEYCODE_OFFSET),
            None => keyval,
        };

        let Some(engine) = app.engines.get_mut(&(engine_ptr as usize)) else {
            return 0;
        };
        let action = engine.core.key_event(keyval, state);
        match action {
            KeyAction::PassThrough => 0,
            KeyAction::Swallow => 1,
            KeyAction::UpdateCandidates => {
                render::lookup_table(engine.engine, &mut engine.table, &engine.core);
                1
            }
            KeyAction::UpdatePreedit => {
                if engine.core.candidate_count() > 0 {
                    engine.table.set_cursor_pos(engine.core.selection() as i32);
                }
                render::preedit(engine.engine, &engine.core);
                1
            }
            KeyAction::Commit { pass_after } => {
                let text = engine.core.last_committed().to_string();
                render::commit(engine.engine, &mut engine.table, &text);
                (!pass_after) as gboolean
            }
            KeyAction::HideWindow => {
                render::reset(engine.engine, &mut engine.table);
                1
            }
        }
    })
}

unsafe extern "C" fn enable_cb(engine_ptr: *mut c_void, _data: gpointer) {
    log_info!("IM enabled");
    try_with((), |app| {
        if let Some(engine) = app.engines.get_mut(&(engine_ptr as usize)) {
            engine.core.force_apply_settings();
        }
        if let Some(advert) = app.advert.as_mut() {
            advert.refresh(false);
        }
    });
}

unsafe extern "C" fn focus_in_cb(_engine: *mut c_void, _data: gpointer) {
    log_debug!("IM Focus in");
    try_with((), |app| {
        if let Some(advert) = app.advert.as_mut() {
            advert.refresh(false);
        }
    });
}

unsafe extern "C" fn disable_cb(_engine: *mut c_void, _data: gpointer) {
    log_info!("IM disabled");
}

unsafe extern "C" fn focus_out_cb(engine_ptr: *mut c_void, _data: gpointer) {
    log_debug!("IM Focus out");
    try_with((), |app| {
        let Some(engine) = app.engines.get_mut(&(engine_ptr as usize)) else {
            return;
        };
        if engine.core.ongoing_input_session() {
            engine.core.finish_session();
            render::reset(engine.engine, &mut engine.table);
        }
    });
}

unsafe extern "C" fn reset_cb(engine_ptr: *mut c_void, _data: gpointer) {
    log_debug!("IM Reset");
    try_with((), |app| {
        let Some(engine) = app.engines.get_mut(&(engine_ptr as usize)) else {
            return;
        };
        if engine.core.ongoing_input_session() {
            engine.core.finish_session();
            render::reset(engine.engine, &mut engine.table);
        }
    });
}

unsafe extern "C" fn candidate_clicked_cb(
    engine_ptr: *mut c_void,
    index: u32,
    _button: u32,
    _state: u32,
    _data: gpointer,
) {
    try_with((), |app| {
        let Some(engine) = app.engines.get_mut(&(engine_ptr as usize)) else {
            return;
        };
        if matches!(
            engine.core.candidate_clicked(index as usize),
            KeyAction::HideWindow
        ) {
            let text = engine.core.last_committed().to_string();
            render::commit(engine.engine, &mut engine.table, &text);
        }
    });
}

unsafe extern "C" fn destroy_cb(engine_ptr: *mut c_void, _data: gpointer) {
    log_debug!("Destroying IM Engine");
    try_with((), |app| {
        app.engines.remove(&(engine_ptr as usize));
    });
}

unsafe extern "C" fn create_engine_cb(
    _factory: *mut c_void,
    engine_name: *const c_char,
    data: gpointer,
) -> *mut c_void {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let bus = data;
        let name = if engine_name.is_null() {
            "Shanti".to_string()
        } else {
            CStr::from_ptr(engine_name).to_string_lossy().into_owned()
        };
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst) + 1;
        let path = format!("/org/freedesktop/IBus/Engine/{id}");
        let c_name = CString::new(name.bytes().filter(|&b| b != 0).collect::<Vec<u8>>())
            .expect("NUL bytes removed");
        // libibus copies object-path internally; no need to leak `c_path`.
        let c_path = CString::new(path).expect("object path has no NUL bytes");

        let connection = ffi::ibus_bus_get_connection(bus);
        if connection.is_null() {
            log_error!("IBus bus connection is null");
            return std::ptr::null_mut();
        }
        let engine = ffi::ibus_engine_new(c_name.as_ptr(), c_path.as_ptr(), connection);
        if engine.is_null() {
            log_error!("Could not create IBus engine");
            return std::ptr::null_mut();
        }

        log_info!("Creating IM Engine");
        connect(
            engine,
            c"process-key-event",
            process_key_event_cb as ProcessKeyFn as *const c_void,
            std::ptr::null_mut(),
        );
        connect(
            engine,
            c"enable",
            enable_cb as VoidFn as *const c_void,
            std::ptr::null_mut(),
        );
        connect(
            engine,
            c"focus-in",
            focus_in_cb as VoidFn as *const c_void,
            std::ptr::null_mut(),
        );
        connect(
            engine,
            c"disable",
            disable_cb as VoidFn as *const c_void,
            std::ptr::null_mut(),
        );
        connect(
            engine,
            c"focus-out",
            focus_out_cb as VoidFn as *const c_void,
            std::ptr::null_mut(),
        );
        connect(
            engine,
            c"reset",
            reset_cb as VoidFn as *const c_void,
            std::ptr::null_mut(),
        );
        connect(
            engine,
            c"candidate-clicked",
            candidate_clicked_cb as CandidateFn as *const c_void,
            std::ptr::null_mut(),
        );
        connect(
            engine,
            c"destroy",
            destroy_cb as VoidFn as *const c_void,
            std::ptr::null_mut(),
        );

        let table = LookupTable::new();
        let core = ShantiCore::new();
        STATE.with(|cell| {
            if let Ok(mut borrow) = cell.try_borrow_mut() {
                if let Some(app) = borrow.as_mut() {
                    app.engines.insert(
                        engine as usize,
                        EngineState {
                            core,
                            engine,
                            table,
                        },
                    );
                }
            }
        });
        engine
    }));
    match result {
        Ok(ptr) => ptr,
        Err(_) => {
            log_error!("Panic caught in create_engine_cb");
            std::ptr::null_mut()
        }
    }
}

unsafe extern "C" fn disconnected_cb(_bus: *mut c_void, _data: gpointer) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        log_info!("Bus disconnected!");
        ffi::ibus_quit();
    }));
}

/// Start libibus and run the main loop. `ibus_mode` selects the `--ibus`
/// behaviour (request the bus name and re-advertise the component) versus the
/// default behaviour (register a component and set the global engine).
pub fn run(ibus_mode: bool) {
    // SAFETY: the whole function drives the libibus main loop; every pointer
    // created here stays alive for the duration of `ibus_main`.
    unsafe {
        ffi::ibus_init();

        let keymap = UsKeymap::new();
        if keymap.is_none() {
            log_error!("No xkb context; keyval normalization disabled.");
        }

        let bus = ffi::ibus_bus_new();
        if bus.is_null() {
            log_error!("Could not connect to IBus bus.");
            return;
        }
        let connection = ffi::ibus_bus_get_connection(bus);
        if connection.is_null() {
            log_error!("IBus bus has no D-Bus connection.");
            return;
        }
        connect(
            bus,
            c"disconnected",
            disconnected_cb as VoidFn as *const c_void,
            std::ptr::null_mut(),
        );

        let factory = ffi::ibus_factory_new(connection);
        if factory.is_null() {
            log_error!("Could not create IBus factory.");
            return;
        }
        connect(
            factory,
            c"create-engine",
            create_engine_cb as CreateEngineFn as *const c_void,
            bus,
        );

        let advertised = Some(active_layout_spec());

        if ibus_mode {
            ffi::ibus_bus_request_name(bus, c"org.freedesktop.IBus.Shanti".as_ptr(), 0);
        } else {
            let spec = advertised.clone().unwrap_or_else(active_layout_spec);
            let component = build_component(&spec);
            if !component.as_ptr().is_null() {
                ffi::ibus_bus_register_component(bus, component.as_ptr());
            }
            ffi::ibus_bus_set_global_engine_async(
                bus,
                c"Shanti".as_ptr(),
                -1,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
            );
        }

        let advert = Advertiser::new(bus, advertised, !ibus_mode);
        STATE.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                keymap,
                advert: Some(advert),
                engines: HashMap::new(),
            });
        });

        log_debug!("Started IM facilities.");
        ffi::ibus_main();
    }
}
