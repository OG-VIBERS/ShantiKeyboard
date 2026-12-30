//! Minimal stderr logging with the `[IM:iBus]` prefix the C++ shell used.
//! No external logging dependency is pulled in for a single binary.

#[cfg(not(debug_assertions))]
pub fn debug_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("SHANTI_DEBUG").is_some())
}

macro_rules! log_info {
    ($($arg:tt)*) => {
        eprintln!("[IM:iBus]: {}", format!($($arg)*))
    };
}

#[cfg(debug_assertions)]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        eprintln!("[IM:iBus]: {}", format!($($arg)*))
    };
}

#[cfg(not(debug_assertions))]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        if $crate::log::debug_enabled() {
            eprintln!("[IM:iBus]: {}", format!($($arg)*));
        }
    };
}

macro_rules! log_error {
    ($($arg:tt)*) => {
        eprintln!("[IM:iBus]: {}", format!($($arg)*))
    };
}
