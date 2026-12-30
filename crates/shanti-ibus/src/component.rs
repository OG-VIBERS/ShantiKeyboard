//! IBus component descriptor and layout re-advertisement.

use std::ffi::{c_void, CString};

use shanti_config::Config;
use shanti_core::xkb_spec_for_name;

use crate::ffi;

/// RAII wrapper for an `IBusComponent` created by [`build_component`].
/// `ibus_bus_register_component` does not take ownership (it serializes over
/// D-Bus), so sinking the floating reference and unreffing on drop prevents
/// leaking a component and engine descriptor on every registration.
pub struct Component(*mut c_void);

impl Component {
    pub fn as_ptr(&self) -> *mut c_void {
        self.0
    }
}

impl Drop for Component {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was created by `ibus_component_new` and sunk.
            unsafe {
                ffi::g_object_unref(self.0);
            }
        }
    }
}

fn safe_cstring(value: &str) -> CString {
    CString::new(value).unwrap_or_else(|_| {
        let stripped: Vec<u8> = value.bytes().filter(|&b| b != 0).collect();
        CString::new(stripped).expect("NUL bytes already removed")
    })
}

/// The version written into the component descriptor. Flatpak builds export
/// `SHANTI_VERSION` from `version.txt`; a plain `cargo run` falls back to the
/// crate version.
pub fn version() -> String {
    std::env::var("SHANTI_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string())
}

/// The XKB spec for the active Shanti layout. Shanti transliterates in the
/// engine, so the host layout stays neutral (`us`).
pub fn active_layout_spec() -> String {
    let config = Config::load_file(&shanti_paths::settings_file()).unwrap_or_default();
    let name = config.get_string("layout/name", "Avro Phonetic");
    xkb_spec_for_name(&name).to_string()
}

/// Build a fresh component descriptor. A fresh component is needed on every
/// re-advertise because `ibus_component_add_engine` takes ownership of the
/// description.
pub fn build_component(layout: &str) -> Component {
    let executable = std::fs::read_link("/proc/self/exe")
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "ibus-engine-shanti".to_string());
    let engine_command = format!("\"{executable}\" --ibus");
    let icon = shanti_paths::user_icon_file();
    let icon = icon.to_string_lossy().into_owned();

    let name = safe_cstring("org.freedesktop.IBus.Shanti");
    let description = safe_cstring("Shanti Keyboard");
    let version = safe_cstring(&version());
    let license = safe_cstring("GPL 3");
    let author = safe_cstring("See AboutBox");
    let homepage = safe_cstring("https://github.com/OG-VIBERS/ShantiKeyboard");
    let command = safe_cstring(&engine_command);
    let textdomain = safe_cstring("shanti-keyboard");

    // SAFETY: every string outlives the call; libibus copies them.
    let component = unsafe {
        let ptr = ffi::ibus_component_new(
            name.as_ptr(),
            description.as_ptr(),
            version.as_ptr(),
            license.as_ptr(),
            author.as_ptr(),
            homepage.as_ptr(),
            command.as_ptr(),
            textdomain.as_ptr(),
        );
        if !ptr.is_null() {
            ffi::g_object_ref_sink(ptr);
        }
        ptr
    };

    if !component.is_null() {
        let engine_name = safe_cstring("Shanti");
        let longname = safe_cstring("Shanti Keyboard");
        let engine_description = safe_cstring("Shanti Keyboard IME for iBus");
        let language = safe_cstring("bn");
        let engine_license = safe_cstring("GPL 3");
        let engine_author = safe_cstring("See About Dialog");
        let icon = safe_cstring(&icon);
        let layout = safe_cstring(layout);

        // SAFETY: `component` is a live IBusComponent; the description is owned
        // by the component after `ibus_component_add_engine`.
        unsafe {
            let engine = ffi::ibus_engine_desc_new(
                engine_name.as_ptr(),
                longname.as_ptr(),
                engine_description.as_ptr(),
                language.as_ptr(),
                engine_license.as_ptr(),
                engine_author.as_ptr(),
                icon.as_ptr(),
                layout.as_ptr(),
            );
            if !engine.is_null() {
                ffi::ibus_component_add_engine(component, engine);
            }
        }
    }

    Component(component)
}

/// Re-advertises the component when the active Shanti layout changed, so the
/// system layout viewer follows the top bar / settings selection. Throttled:
/// the store is only re-read when a key arrives after a quiet period.
///
/// Dynamic re-registration is disabled in `--ibus` mode: re-registering the
/// component makes IBus drop the running engine back to the host source after
/// a key or two. The host descriptor written by the app's setup flow is used
/// instead.
pub struct Advertiser {
    bus: *mut c_void,
    advertised: Option<String>,
    last_refresh: i64,
    dynamic: bool,
}

impl Advertiser {
    /// `advertised` is `None` in default mode (the first refresh registers)
    /// and the current spec in `--ibus` mode. `dynamic` enables re-registration
    /// when the selected layout changes.
    pub fn new(bus: *mut c_void, advertised: Option<String>, dynamic: bool) -> Self {
        Self {
            bus,
            advertised,
            last_refresh: 0,
            dynamic,
        }
    }

    pub fn refresh(&mut self, force: bool) {
        if !self.dynamic {
            return;
        }

        // SAFETY: GLib monotonic clock is always available.
        let now = unsafe { ffi::g_get_monotonic_time() };
        if !force && now - self.last_refresh < ffi::G_USEC_PER_SEC {
            return;
        }
        self.last_refresh = now;

        let spec = active_layout_spec();
        if self.advertised.as_deref() == Some(spec.as_str()) {
            return;
        }
        log_info!("Layout changed, advertising XKB layout '{}'.", spec);
        let component = build_component(&spec);
        if component.as_ptr().is_null() {
            return;
        }
        // SAFETY: `self.bus` is a live IBusBus; `component` is unreffed when
        // dropped at the end of this scope.
        unsafe {
            ffi::ibus_bus_register_component(self.bus, component.as_ptr());
        }
        self.advertised = Some(spec);
    }
}
