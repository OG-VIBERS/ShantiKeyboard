#[macro_use]
mod log;
mod component;
mod engine;
mod ffi;
mod keymap;
mod render;
mod sys;

fn main() {
    // The core keeps the UserFolders side effect: the user data tree (and its
    // layouts directory) is created before libibus starts.
    shanti_paths::ensure_user_dirs();

    let ibus_mode = std::env::args()
        .nth(1)
        .map(|arg| arg == "--ibus")
        .unwrap_or(false);
    engine::run(ibus_mode);
}
