fn main() {
    // The engine links the host libibus, GLib/GObject and xkbcommon through
    // the hand-written FFI in `src/ffi.rs`. Link arguments are appended after
    // the Rust objects so `--as-needed` does not discard them.
    for lib in ["ibus-1.0", "xkbcommon", "glib-2.0", "gobject-2.0"] {
        println!("cargo:rustc-link-arg-bins=-l{lib}");
    }
}
