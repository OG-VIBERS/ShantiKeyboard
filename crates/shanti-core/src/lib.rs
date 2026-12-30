//! Engine core for the Shanti rewrite (see `docs/REWRITE-PLAN.md` phase 2):
//! settings application, the key-event state machine, suggestion handling
//! and the riti session, extracted from the IBus engine's `main.cpp` so the
//! the platform shell reduces to libibus plumbing.
//!
//! The Rust-side state machine lives in `engine.rs`; the GUI settings-store
//! mapping in `settings.rs`.

pub mod arabic;
pub mod dictionary;
mod engine;
pub mod kyo;
pub mod preview;
mod settings;
mod xkb;

pub use arabic::ArabicFixedMap;
pub use dictionary::{DictionaryStore, LoadedDictionaries};
pub use engine::{KeyAction, ShantiCore};
pub use kyo::KyoPhonetic;
pub use settings::Viewport;
pub use xkb::xkb_spec_for_name;
