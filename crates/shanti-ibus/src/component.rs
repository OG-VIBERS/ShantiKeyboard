//! IBus component descriptor and layout re-advertisement.

use std::ffi::CString;

use shanti_config::Config;
use shanti_core::xkb_spec_for_name;

use crate::ffi;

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
pub fn build_component(layout: &str) -> *mut std::ffi::c_void {
    let executable = std::fs::read_link("/proc/self/exe")
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "ibus-engine-shanti".to_string());
    let engine_command = format!("\"{executable}\" --ibus");
    let icon = shanti_paths::user_icon_file();
    let icon = icon.to_string_lossy().into_owned();

    let name = CString::new("org.freedesktop.IBus.Shanti").unwrap();
    let description = CString::new("Shanti Keyboard").unwrap();
    let version = CString::new(version()).unwrap();
    let license = CString::new("GPL 3").unwrap();
    let author = CString::new("See AboutBox").unwrap();
    let homepage =
        CString::new("https://github.com/hasanmuammar/OpenBangla-Keyboard-Shanti").unwrap();
    let command = CString::new(engine_command).unwrap();
    let textdomain = CString::new("shanti-keyboard").unwrap();

    // SAFETY: every string outlives the call; libibus copies them.
    let component = unsafe {
        ffi::ibus_component_new(
            name.as_ptr(),
            description.as_ptr(),
            version.as_ptr(),
            license.as_ptr(),
            author.as_ptr(),
            homepage.as_ptr(),
            command.as_ptr(),
            textdomain.as_ptr(),
        )
    };

    let engine_name = CString::new("Shanti").unwrap();
    let longname = CString::new("Shanti Keyboard").unwrap();
    let engine_description = CString::new("Shanti Keyboard IME for iBus").unwrap();
    let language = CString::new("bn").unwrap();
    let engine_license = CString::new("GPL 3").unwrap();
    let engine_author = CString::new("See About Dialog").unwrap();
    let icon = CString::new(icon).unwrap();
    let layout = CString::new(layout).unwrap();

    // SAFETY: `component` is a live IBusComponent; the description is owned by
    // the component after this call.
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
        ffi::ibus_component_add_engine(component, engine);
    }

    component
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
    bus: *mut std::ffi::c_void,
    advertised: Option<String>,
    last_refresh: i64,
    dynamic: bool,
}

impl Advertiser {
    /// `advertised` is `None` in default mode (the first refresh registers)
    /// and the current spec in `--ibus` mode. `dynamic` enables re-registration
    /// when the selected layout changes.
    pub fn new(bus: *mut std::ffi::c_void, advertised: Option<String>, dynamic: bool) -> Self {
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
        // SAFETY: `self.bus` is a live IBusBus; registration takes ownership
        // of the component.
        unsafe {
            ffi::ibus_bus_register_component(self.bus, component);
        }
        self.advertised = Some(spec);
    }
}
