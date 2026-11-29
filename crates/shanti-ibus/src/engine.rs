//! Engine state and the libibus signal callbacks.

use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr, CString};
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
    pub engine: Option<EngineState>,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

static NEXT_ID: AtomicU32 = AtomicU32::new(0);

type CreateEngineFn = unsafe extern "C" fn(*mut c_void, *const c_char, gpointer) -> *mut c_void;
type ProcessKeyFn = unsafe extern "C" fn(*mut c_void, u32, u32, u32, gpointer) -> gboolean;
type VoidFn = unsafe extern "C" fn(*mut c_void, gpointer);
type CandidateFn = unsafe extern "C" fn(*mut c_void, u32, u32, u32, gpointer);

fn with<R>(f: impl FnOnce(&mut AppState) -> R) -> R {
    STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let app = borrow
            .as_mut()
            .expect("shanti engine state is initialized before callbacks run");
        f(app)
    })
}

/// `g_signal_connect` is a GLib macro over `g_signal_connect_data`; call the
/// real function with the default flags.
unsafe fn connect(
    instance: *mut c_void,
    signal: &std::ffi::CStr,
    handler: *const c_void,
    data: gpointer,
) {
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
    _engine: *mut c_void,
    keyval: u32,
    keycode: u32,
    state: u32,
    _data: gpointer,
) -> gboolean {
    with(|app| {
        if let Some(advert) = app.advert.as_mut() {
            advert.refresh(false);
        }

        let keyval = match app.keymap.as_ref() {
            Some(keymap) => keymap.normalize(keyval, keycode + XKB_KEYCODE_OFFSET),
            None => keyval,
        };

        let engine = app
            .engine
            .as_mut()
            .expect("engine created before key events");
        let action = engine.core.key_event(keyval, state);
        match action {
            KeyAction::PassThrough => 0,
            KeyAction::Swallow => 1,
            KeyAction::UpdateCandidates => {
                render::lookup_table(engine.engine, &mut engine.table, &engine.core);
                1
            }
            KeyAction::UpdatePreedit => {
                engine.table.set_cursor_pos(engine.core.selection() as i32);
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

unsafe extern "C" fn enable_cb(_engine: *mut c_void, _data: gpointer) {
    log_info!("IM enabled");
    with(|app| {
        if let Some(engine) = app.engine.as_mut() {
            engine.core.apply_settings();
        }
        if let Some(advert) = app.advert.as_mut() {
            advert.refresh(true);
        }
    });
}

unsafe extern "C" fn focus_in_cb(_engine: *mut c_void, _data: gpointer) {
    log_debug!("IM Focus in");
    with(|app| {
        if let Some(advert) = app.advert.as_mut() {
            advert.refresh(true);
        }
    });
}

unsafe extern "C" fn disable_cb(_engine: *mut c_void, _data: gpointer) {
    log_info!("IM disabled");
}

unsafe extern "C" fn focus_out_cb(_engine: *mut c_void, _data: gpointer) {
    log_debug!("IM Focus out");
    with(|app| {
        let Some(engine) = app.engine.as_mut() else {
            return;
        };
        if engine.core.ongoing_input_session() {
            engine.core.finish_session();
            render::reset(engine.engine, &mut engine.table);
        }
    });
}

unsafe extern "C" fn reset_cb(_engine: *mut c_void, _data: gpointer) {
    log_debug!("IM Reset");
    with(|app| {
        let Some(engine) = app.engine.as_mut() else {
            return;
        };
        if engine.core.ongoing_input_session() {
            engine.core.finish_session();
            render::reset(engine.engine, &mut engine.table);
        }
    });
}

unsafe extern "C" fn candidate_clicked_cb(
    _engine: *mut c_void,
    index: u32,
    _button: u32,
    _state: u32,
    _data: gpointer,
) {
    with(|app| {
        let Some(engine) = app.engine.as_mut() else {
            return;
        };
        engine.core.candidate_clicked(index as usize);
        let text = engine.core.last_committed().to_string();
        render::commit(engine.engine, &mut engine.table, &text);
    });
}

unsafe extern "C" fn create_engine_cb(
    _factory: *mut c_void,
    engine_name: *const c_char,
    data: gpointer,
) -> *mut c_void {
    let bus = data;
    let name = if engine_name.is_null() {
        "Shanti".to_string()
    } else {
        CStr::from_ptr(engine_name).to_string_lossy().into_owned()
    };
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst) + 1;
    let path = format!("/org/freedesktop/IBus/Engine/{id}");
    let c_name = CString::new(name).unwrap();
    // libibus keeps the object path; intentionally leaked like the C++ shell.
    let c_path = CString::new(path).unwrap().into_raw();

    let connection = ffi::ibus_bus_get_connection(bus);
    let engine = ffi::ibus_engine_new(c_name.as_ptr(), c_path, connection);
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

    let table = LookupTable::new();
    let core = ShantiCore::new();
    with(|app| {
        app.engine = Some(EngineState {
            core,
            engine,
            table,
        });
    });
    engine
}

unsafe extern "C" fn disconnected_cb(_bus: *mut c_void, _data: gpointer) {
    log_info!("Bus disconnected!");
    ffi::ibus_quit();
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
        let connection = ffi::ibus_bus_get_connection(bus);
        connect(
            bus,
            c"disconnected",
            disconnected_cb as VoidFn as *const c_void,
            std::ptr::null_mut(),
        );

        let factory = ffi::ibus_factory_new(connection);
        connect(
            factory,
            c"create-engine",
            create_engine_cb as CreateEngineFn as *const c_void,
            bus,
        );

        let advertised = if ibus_mode {
            None
        } else {
            Some(active_layout_spec())
        };

        if ibus_mode {
            ffi::ibus_bus_request_name(bus, c"org.freedesktop.IBus.Shanti".as_ptr(), 0);
        } else {
            let spec = advertised.clone().unwrap_or_else(active_layout_spec);
            let component = build_component(&spec);
            ffi::ibus_bus_register_component(bus, component);
            ffi::ibus_bus_set_global_engine_async(
                bus,
                c"Shanti".as_ptr(),
                -1,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
            );
        }

        let advert = Advertiser::new(bus, advertised);
        STATE.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                keymap,
                advert: Some(advert),
                engine: None,
            });
        });

        log_debug!("Started IM facilities.");
        ffi::ibus_main();
    }
}
