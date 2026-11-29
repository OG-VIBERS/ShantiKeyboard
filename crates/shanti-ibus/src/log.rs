//! Minimal stderr logging with the `[IM:iBus]` prefix the C++ shell used.
//! No external logging dependency is pulled in for a single binary.

macro_rules! log_info {
    ($($arg:tt)*) => {
        eprintln!("[IM:iBus]: {}", format!($($arg)*))
    };
}

macro_rules! log_debug {
    ($($arg:tt)*) => {
        eprintln!("[IM:iBus]: {}", format!($($arg)*))
    };
}

macro_rules! log_error {
    ($($arg:tt)*) => {
        eprintln!("[IM:iBus]: {}", format!($($arg)*))
    };
}
