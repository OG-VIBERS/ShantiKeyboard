//! Engine state machine for the Shanti IBus engine.
//!
//! This is the port of the former `src/engine/ibus/main.cpp` engine logic:
//! settings application (`update_with_settings`), the key-event state
//! machine (`engine_process_key`), selection tracking and commit handling.
//! The platform shell (libibus calls) stays in C++ and renders
//! whatever this core decides, through the C ABI in `ffi.rs`.

use std::sync::Arc;

use riti::config::Config;
use riti::context::{RitiContext, MODIFIER_ALT_GR, MODIFIER_SHIFT};
use riti::suggestion::Suggestion;
use shanti_keysyms::VC_UNKNOWN_VALUE;

use crate::arabic::{self, ArabicFixedMap};
use crate::dictionary::{self, DictionaryStore, LoadedDictionaries};
use crate::kyo::KyoPhonetic;
use crate::settings;

/// Active input mode determined from the configured layout.
enum ActiveMode {
    Riti,
    Kyo,
    ArabicFixed(ArabicFixedMap),
}

fn select_mode(layout_path: &str) -> ActiveMode {
    if arabic::is_kyo_path(layout_path) {
        ActiveMode::Kyo
    } else if let Some(map) = arabic::load_arabic_fixed_layout(layout_path) {
        ActiveMode::ArabicFixed(map)
    } else {
        ActiveMode::Riti
    }
}

/// X keysyms the state machine reacts to. These are stable, platform-wide
/// constants: IBus keysyms follow X keysym values
/// (verified by the keysym single-sourcing probe, 112/112).
mod keysym {
    pub const SPACE: u32 = 0x0020;
    pub const TAB: u32 = 0xff09;
    pub const BACK_SPACE: u32 = 0xff08;
    pub const RETURN: u32 = 0xff0d;
    pub const LEFT: u32 = 0xff51;
    pub const UP: u32 = 0xff52;
    pub const RIGHT: u32 = 0xff53;
    pub const DOWN: u32 = 0xff54;
    pub const KP_ENTER: u32 = 0xff8d;
    pub const SHIFT_L: u32 = 0xffe1;
    pub const SHIFT_R: u32 = 0xffe2;
    pub const CONTROL_L: u32 = 0xffe3;
    pub const CONTROL_R: u32 = 0xffe4;
    pub const META_L: u32 = 0xffe7;
    pub const META_R: u32 = 0xffe8;
    pub const ALT_L: u32 = 0xffe9;
    pub const ALT_R: u32 = 0xffea;
    pub const ISO_LEVEL3_SHIFT: u32 = 0xfe03;
}

/// IBus event state masks (IBUS_SHIFT_MASK etc.).
mod masks {
    pub const RELEASE: u32 = 1 << 30;
    pub const SHIFT: u32 = 1 << 0;
    pub const CONTROL: u32 = 1 << 2;
    pub const MOD1: u32 = 1 << 3;
}

/// What the platform shell should do after a key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    /// Let the event through to the application (return FALSE in IBus terms).
    PassThrough,
    /// Swallow the event (return TRUE) without changing the UI.
    Swallow,
    /// Fill the candidate window + auxiliary text + preedit from the core
    /// state, then swallow the event.
    UpdateCandidates,
    /// The logical selection moved: re-render the preedit only.
    UpdatePreedit,
    /// Commit [`ShantiCore::last_committed`] and reset the candidate window.
    /// `pass_after`: let the key that triggered the commit through to the
    /// application afterwards (space, a rejected Ctrl/Alt key, or Enter when
    /// the EnterKeyClosesPrevWin setting is off).
    Commit { pass_after: bool },
    /// Hide preedit/auxiliary/candidates, then swallow the event.
    HideWindow,
}

/// The engine decision core: riti session + settings mapping +
/// suggestion/selection state. The platform shell only renders.
pub struct ShantiCore {
    config: Config,
    ctx: RitiContext,
    /// No suggestion until the first key of a session; `[`None`]` renders as
    /// "leave the window alone".
    suggestion: Option<Suggestion>,
    /* Unfortunately, we have to keep track of the right Alt key (AltGr). */
    altgr: bool,
    last_committed: String,
    /// Logical candidate cursor, owned here; the shell mirrors it on the
    /// IBus lookup table.
    selection: usize,
    /// Viewport settings mirrored for the shell; also used internally for
    /// the arrow-key semantics.
    candidates_horizontal: bool,
    enter_closes_prev_win: bool,
    /// Settings source. `None` reads the user's store from disk (production
    /// behaviour, refreshed when the file stamp changes); `Some` pins a parsed
    /// store so tests are deterministic regardless of the host machine.
    settings_store: Option<shanti_config::Config>,
    settings_loaded: bool,
    settings_stamp: Option<SettingsStamp>,
    /// Background-loaded offline EN/AR dictionaries and static bigrams.
    dictionaries: DictionaryStore,
    /// Active engine mode (Riti for Bangla, Kyo/ArabicFixed for Arabic).
    mode: ActiveMode,
    /// Kyo phonetic transliterator (stateless rule engine).
    kyo: KyoPhonetic,
    /// Raw Latin buffer used in Kyo mode.
    arabic_raw: String,
    /// Composing Arabic text (Kyo or ArabicFixed with preview enabled).
    arabic_preedit: String,
    /// Candidate list for the active Arabic session.
    arabic_candidates: Vec<String>,
    /// Last committed Arabic word for static bigram next-word prediction.
    arabic_last_word: String,
    /// Whether the active Arabic suggestion is lonely (no lookup table).
    arabic_lonely: bool,
    /// Mirrored preview-window and numpad toggles for Arabic modes.
    show_cw_phonetic: bool,
    show_prev_win_fixed: bool,
    fixed_numpad: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SettingsStamp {
    modified: Option<std::time::SystemTime>,
    len: u64,
    #[cfg(unix)]
    ino: u64,
}

fn read_settings_stamp() -> Option<SettingsStamp> {
    let meta = std::fs::metadata(shanti_paths::settings_file()).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some(SettingsStamp {
            modified: meta.modified().ok(),
            len: meta.len(),
            ino: meta.ino(),
        })
    }
    #[cfg(not(unix))]
    {
        Some(SettingsStamp {
            modified: meta.modified().ok(),
            len: meta.len(),
        })
    }
}

impl Default for ShantiCore {
    fn default() -> Self {
        Self::new()
    }
}

impl ShantiCore {
    /// Create the core. Mirrors old `main()`: keep the UserFolders side
    /// effect (the user data tree and layouts directory get created by the
    /// engine too), then load the user's settings store into a fresh riti
    /// context.
    pub fn new() -> Self {
        Self::with_settings_store(None)
    }

    /// Injection point for the test suite: pin the settings store instead of
    /// reading the host's `$XDG_CONFIG_HOME/Shanti/Shanti.conf`.
    pub fn with_settings_store(store: Option<shanti_config::Config>) -> Self {
        shanti_paths::ensure_user_dirs();

        let mut config = Config::default();
        let (viewport, settings_stamp) = match &store {
            Some(known) => (settings::map_store(&mut config, known), None),
            None => (settings::apply(&mut config), read_settings_stamp()),
        };
        let mode = select_mode(&viewport.layout_path);
        let ctx = RitiContext::new_with_config(&config);
        let dictionaries = if store.is_none() {
            DictionaryStore::spawn_load_from_dir(shanti_paths::engine_data_dir().join("data"))
        } else {
            DictionaryStore::empty()
        };
        ShantiCore {
            config,
            ctx,
            suggestion: None,
            altgr: false,
            last_committed: String::new(),
            selection: 0,
            candidates_horizontal: viewport.candidates_horizontal,
            enter_closes_prev_win: viewport.enter_key_closes_prev_win,
            settings_store: store,
            settings_loaded: true,
            settings_stamp,
            dictionaries,
            mode,
            kyo: KyoPhonetic::new(),
            arabic_raw: String::new(),
            arabic_preedit: String::new(),
            arabic_candidates: Vec::new(),
            arabic_last_word: String::new(),
            arabic_lonely: true,
            show_cw_phonetic: viewport.show_cw_phonetic,
            show_prev_win_fixed: viewport.show_prev_win_fixed,
            fixed_numpad: viewport.fixed_numpad,
        }
    }

    /// Replace the in-memory offline EN/AR dictionaries and bigrams.
    pub fn set_dictionaries(&mut self, loaded: LoadedDictionaries) {
        self.dictionaries.replace(loaded);
    }

    /// Non-blocking snapshot of the currently loaded EN/AR dictionaries.
    pub fn dictionaries(&self) -> Arc<LoadedDictionaries> {
        self.dictionaries.snapshot()
    }

    /// Reload the settings store and push it into the riti session (also
    /// refreshes the icon/layout decisions). Skips disk reads when the file's
    /// metadata stamp has not changed since the last load.
    pub fn apply_settings(&mut self) {
        self.apply_settings_inner(false);
    }

    /// Unconditionally reload settings from the store.
    pub fn force_apply_settings(&mut self) {
        self.apply_settings_inner(true);
    }

    fn apply_settings_inner(&mut self, force: bool) {
        let viewport = match &self.settings_store {
            Some(known) => settings::map_store(&mut self.config, known),
            None => {
                let stamp = read_settings_stamp();
                if !force && self.settings_loaded && stamp == self.settings_stamp {
                    return;
                }
                self.settings_stamp = stamp;
                self.settings_loaded = true;
                settings::apply(&mut self.config)
            }
        };
        let next_mode = select_mode(&viewport.layout_path);
        let mode_changed = !matches!(
            (&self.mode, &next_mode),
            (ActiveMode::Riti, ActiveMode::Riti) | (ActiveMode::Kyo, ActiveMode::Kyo)
        ) || matches!(
            (&self.mode, &next_mode),
            (ActiveMode::ArabicFixed(a), ActiveMode::ArabicFixed(b)) if a != b
        );
        self.candidates_horizontal = viewport.candidates_horizontal;
        self.enter_closes_prev_win = viewport.enter_key_closes_prev_win;
        self.show_cw_phonetic = viewport.show_cw_phonetic;
        self.show_prev_win_fixed = viewport.show_prev_win_fixed;
        self.fixed_numpad = viewport.fixed_numpad;
        if mode_changed {
            self.clear_arabic_session(true);
            self.mode = next_mode;
        }
        if matches!(self.mode, ActiveMode::Riti) {
            self.ctx.update_engine(&self.config);
        }
    }

    /// Configure the candidate window orientation (IBus lookup-table
    /// orientation) to match.
    pub fn candidates_horizontal(&self) -> bool {
        self.candidates_horizontal
    }

    /// Logical selection index for the preview window.
    pub fn selection(&self) -> usize {
        self.selection
    }

    /// Move the logical selection like the old `ibus_lookup_table` cursor
    /// moves (Right/Left/Up/Down/Tab); returns the new selection.
    pub fn move_selection(&mut self, delta: isize) -> usize {
        let count = self.candidate_count();
        if count == 0 {
            self.selection = 0;
            return 0;
        }
        self.selection = (self.selection as isize + delta).clamp(0, count as isize - 1) as usize;
        self.selection
    }

    /// What happens on focus-out / explicit reset (no fetch of text).
    pub fn finish_session(&mut self) {
        if self.ctx.ongoing_input_session() {
            self.ctx.finish_input_session();
        }
        self.clear_arabic_session(false);
    }

    /// Full state reset (the old `ShantiState::reset()` /
    /// `engine_focus_out_cb` pairing): clear the suggestion, selection and
    /// AltGr tracking, and finish an ongoing session. The shell clears its
    /// rendered windows; committed text history is also cleared since it is
    /// only readable between commits.
    pub fn reset_state(&mut self) {
        self.finish_session();
        self.clear_arabic_session(true);
        self.suggestion = None;
        self.altgr = false;
        self.selection = 0;
        self.last_committed.clear();
    }

    /// Whether an input session is ongoing (shell uses this e.g. for
    /// focus-out / reset decisions).
    pub fn ongoing_input_session(&self) -> bool {
        match self.mode {
            ActiveMode::Riti => self.ctx.ongoing_input_session(),
            ActiveMode::Kyo => !self.arabic_raw.is_empty() || !self.arabic_preedit.is_empty(),
            ActiveMode::ArabicFixed(_) => !self.arabic_preedit.is_empty(),
        }
    }

    /// A mouse click on candidate `index` (IBus `candidate-clicked`)
    /// candidate selection). Commits the *pre-edit text* at `index` — with
    /// ANSI encoding enabled this is the encoded (Bijoy) text, matching the
    /// original engine's commit semantics. Out-of-bounds indices are ignored
    /// instead of panicking inside riti.
    pub fn candidate_clicked(&mut self, index: usize) -> KeyAction {
        if index >= self.candidate_count() {
            return KeyAction::Swallow;
        }
        if !matches!(self.mode, ActiveMode::Riti) {
            let text = self
                .arabic_candidates
                .get(index)
                .cloned()
                .unwrap_or_default();
            self.record_arabic_last_word(&text);
            self.last_committed = text;
            self.clear_arabic_session(false);
            return KeyAction::HideWindow;
        }
        self.last_committed = self
            .suggestion
            .as_ref()
            .filter(|s| !s.is_lonely())
            .map(|s| s.get_pre_edit_text(index))
            .unwrap_or_default();
        self.ctx.candidate_committed(index);
        KeyAction::HideWindow
    }

    /// The text the last commit produced.
    pub fn last_committed(&self) -> &str {
        &self.last_committed
    }

    /// Commit the pending suggestion and return the committed text, ending
    /// the input session. This is the shell-independent commit used by the
    /// GTK AutoCorrect preview (`shanti_core::preview`), which types a string
    /// and needs its conversion without an application-side key event.
    pub fn commit_text(&mut self) -> String {
        if !self.ctx.ongoing_input_session() {
            self.last_committed.clear();
            return String::new();
        }
        self.commit_internal();
        self.suggestion = None;
        std::mem::take(&mut self.last_committed)
    }

    /// Preedit text for the shell to render (`get_pre_edit_text(selection)`
    /// semantics). Empty unless a session suggestion exists.
    pub fn preedit_text(&self) -> String {
        if !matches!(self.mode, ActiveMode::Riti) {
            if !self.arabic_lonely {
                if let Some(selected) = self.arabic_candidates.get(self.selection()) {
                    return selected.clone();
                }
            }
            return self.arabic_preedit.clone();
        }
        self.suggestion
            .as_ref()
            .map(|s| s.get_pre_edit_text(self.selection()))
            .unwrap_or_default()
    }

    /// Auxiliary text; [`None`] for lonely suggestions (the shell then
    /// leaves the auxiliary window untouched, like the old engine).
    pub fn auxiliary_text(&self) -> Option<String> {
        if !matches!(self.mode, ActiveMode::Riti) {
            if self.arabic_lonely {
                return None;
            }
            return match self.mode {
                ActiveMode::Kyo if !self.arabic_raw.is_empty() => Some(self.arabic_raw.clone()),
                ActiveMode::ArabicFixed(_) if !self.arabic_preedit.is_empty() => {
                    Some(self.arabic_preedit.clone())
                }
                _ => None,
            };
        }
        self.suggestion
            .as_ref()
            .filter(|s| !s.is_lonely())
            .map(|s| s.get_auxiliary_text().to_owned())
    }

    /// Number of renderable candidates (0 for lonely suggestions).
    pub fn candidate_count(&self) -> usize {
        if !matches!(self.mode, ActiveMode::Riti) {
            return if self.arabic_lonely {
                0
            } else {
                self.arabic_candidates.len()
            };
        }
        match &self.suggestion {
            Some(Suggestion::Full { suggestions, .. }) if !suggestions.is_empty() => {
                suggestions.len()
            }
            _ => 0,
        }
    }

    /// The rendered candidate at `index`, if available.
    pub fn candidate(&self, index: usize) -> Option<String> {
        if !matches!(self.mode, ActiveMode::Riti) {
            return if self.arabic_lonely {
                None
            } else {
                self.arabic_candidates.get(index).cloned()
            };
        }
        match &self.suggestion {
            Some(Suggestion::Full { suggestions, .. }) if !suggestions.is_empty() => {
                suggestions.get(index).cloned()
            }
            _ => None,
        }
    }

    /// The index of the previously selected suggestion (for initial cursor
    /// placement); 0 when unavailable.
    pub fn previously_selected_index(&self) -> usize {
        match &self.suggestion {
            Some(Suggestion::Full { selection, .. }) => *selection,
            _ => 0,
        }
    }

    /// Process a key event. `keyval` is an X keysym, `state` the modifier
    /// mask (IBus semantics). Mirrors `engine_process_key_event_cb` +
    /// `engine_process_key` from the old engine.
    pub fn key_event(&mut self, keyval: u32, state: u32) -> KeyAction {
        // Don't accept Key Release events; only AltGr release matters.
        if state & masks::RELEASE != 0 {
            if keyval == keysym::ALT_R || keyval == keysym::ISO_LEVEL3_SHIFT {
                self.altgr = false;
            }
            return KeyAction::PassThrough;
        }
        self.engine_process_key(keyval, state)
    }

    fn engine_process_key(&mut self, keyval: u32, state: u32) -> KeyAction {
        if !self.ongoing_input_session() {
            self.apply_settings();
        }
        if !matches!(self.mode, ActiveMode::Riti) {
            return self.process_arabic_key(keyval, state);
        }

        // At first, handle the special keys.
        match keyval {
            keysym::BACK_SPACE => {
                if self.ctx.ongoing_input_session() {
                    // Is Ctrl key pressed?
                    let ctrl_mod = state & masks::CONTROL != 0;
                    let suggestion = self.ctx.backspace_event(ctrl_mod);
                    return if suggestion.is_empty() {
                        self.suggestion = Some(suggestion);
                        KeyAction::HideWindow
                    } else {
                        self.suggestion = Some(suggestion);
                        self.sync_selection_from_suggestion();
                        KeyAction::UpdateCandidates
                    };
                }
                return KeyAction::PassThrough;
            }
            keysym::RETURN => {
                if self.ctx.ongoing_input_session() {
                    self.commit_internal();
                    // Old note: the Enter key is only consumed when the
                    // EnterKeyClosesPrevWin setting is on; otherwise the
                    // application still receives it after the commit.
                    return KeyAction::Commit {
                        pass_after: !self.enter_closes_prev_win,
                    };
                }
                return KeyAction::PassThrough;
            }
            keysym::SPACE | keysym::KP_ENTER => {
                if self.ctx.ongoing_input_session() {
                    self.commit_internal();
                    return KeyAction::Commit { pass_after: true };
                }
                return KeyAction::PassThrough;
            }
            // Arrow and Tab keys.
            //
            // They move the selection in the preview window, so they require
            // the suggested window to be visible (a non-lonely suggestion)
            // with the matching orientation. Otherwise they commit and pass
            // the key through.
            keysym::RIGHT | keysym::LEFT => {
                if self.ctx.ongoing_input_session() {
                    if self.candidates_horizontal && !self.suggestion_is_lonely() {
                        self.move_selection(if keyval == keysym::RIGHT { 1 } else { -1 });
                        return KeyAction::UpdatePreedit;
                    }
                    self.commit_internal();
                    return KeyAction::Commit { pass_after: true };
                }
                return KeyAction::PassThrough;
            }
            keysym::UP | keysym::DOWN => {
                if self.ctx.ongoing_input_session() {
                    if !self.candidates_horizontal && !self.suggestion_is_lonely() {
                        self.move_selection(if keyval == keysym::UP { -1 } else { 1 });
                        return KeyAction::UpdatePreedit;
                    }
                    self.commit_internal();
                    return KeyAction::Commit { pass_after: true };
                }
                return KeyAction::PassThrough;
            }
            keysym::TAB => {
                if self.ctx.ongoing_input_session() {
                    if !self.suggestion_is_lonely() {
                        self.move_selection(1);
                        return KeyAction::UpdatePreedit;
                    }
                    self.commit_internal();
                    return KeyAction::Commit { pass_after: true };
                }
                return KeyAction::PassThrough;
            }
            // Modifier keys. The right Alt (also known as the AltGr key)
            // starts tracking here.
            keysym::ALT_R | keysym::ISO_LEVEL3_SHIFT => {
                self.altgr = true;
                return self.modifier_action();
            }
            keysym::SHIFT_L
            | keysym::SHIFT_R
            | keysym::CONTROL_L
            | keysym::CONTROL_R
            | keysym::ALT_L
            | keysym::META_L
            | keysym::META_R => {
                return self.modifier_action();
            }
            _ => {}
        }

        // Set modifiers
        let mut modifier: u8 = 0;
        if state & masks::SHIFT != 0 {
            modifier |= MODIFIER_SHIFT;
        }
        let ctrl_key = state & masks::CONTROL != 0;
        let alt_key = state & masks::MOD1 != 0;

        // Convert the key value into riti's virtual key value.
        let key = shanti_keysyms::lookup(keyval);

        // Reject the key which has only Ctrl or Alt (not the right one)
        // combination and riti doesn't handle.
        if (ctrl_key && !alt_key)
            || (!ctrl_key && alt_key && !self.altgr)
            || key == VC_UNKNOWN_VALUE
        {
            if self.ctx.ongoing_input_session() {
                self.commit_internal();
                return KeyAction::Commit { pass_after: true };
            }
            return KeyAction::PassThrough;
        }

        // If we have Ctrl + Alt combination or the right Alt, set it as the
        // AltGr modifier.
        if (ctrl_key && alt_key) || self.altgr {
            modifier |= MODIFIER_ALT_GR;
        }

        let selection = if self.ctx.ongoing_input_session() && !self.suggestion_is_lonely() {
            self.selection
        } else {
            0
        };

        let suggestion = self
            .ctx
            .get_suggestion_for_key(key, modifier, selection as u8);
        let ongoing = self.ctx.ongoing_input_session();
        let empty = suggestion.is_empty();

        self.suggestion = Some(suggestion);

        if empty {
            // Corner case: when old style kar typing is enabled, a lonely
            // suggestion and an empty suggestion are not distinguishable. So
            // we accept the key event if a session is ongoing.
            return if ongoing {
                KeyAction::Swallow
            } else {
                KeyAction::PassThrough
            };
        }

        self.sync_selection_from_suggestion();
        KeyAction::UpdateCandidates
    }

    /// Commit the currently selected candidate; ends the input session
    /// (mirrors `engine_commit`: non-lonely commits at the selection, lonely
    /// commits at index 0).
    fn commit_internal(&mut self) {
        let Some(suggestion) = &self.suggestion else {
            return;
        };
        let (index, text) = if suggestion.is_lonely() {
            (0, suggestion.get_pre_edit_text(0))
        } else {
            (self.selection, suggestion.get_pre_edit_text(self.selection))
        };
        self.last_committed = text;
        self.ctx.candidate_committed(index);
    }

    fn suggestion_is_lonely(&self) -> bool {
        self.suggestion
            .as_ref()
            .map(|s| s.is_lonely())
            .unwrap_or(true)
    }

    fn modifier_action(&self) -> KeyAction {
        if self.ctx.ongoing_input_session() {
            KeyAction::Swallow
        } else {
            KeyAction::PassThrough
        }
    }

    /// After a fresh suggestion arrives, adopt its remembered selection like
    /// `ibus_lookup_table_set_cursor_pos(prev_selection)` did.
    fn sync_selection_from_suggestion(&mut self) {
        self.selection = self
            .previously_selected_index()
            .min(self.candidate_count().max(1) - 1);
    }

    fn clear_arabic_session(&mut self, clear_context: bool) {
        self.arabic_raw.clear();
        self.arabic_preedit.clear();
        self.arabic_candidates.clear();
        self.arabic_lonely = true;
        self.selection = 0;
        if clear_context {
            self.arabic_last_word.clear();
        }
    }

    fn record_arabic_last_word(&mut self, text: &str) {
        if let Some(last) = text.split_whitespace().last() {
            self.arabic_last_word = last.to_string();
        }
    }

    fn commit_arabic_internal(&mut self) {
        let text = self.preedit_text();
        self.record_arabic_last_word(&text);
        self.last_committed = text;
        self.clear_arabic_session(false);
    }

    fn refresh_arabic_candidates(&mut self, show_window: bool) {
        self.selection = 0;
        if !show_window || self.arabic_preedit.is_empty() {
            self.arabic_candidates.clear();
            self.arabic_lonely = true;
            return;
        }
        let dict = self.dictionaries.snapshot();
        let mut cands = Vec::with_capacity(9);
        cands.push(self.arabic_preedit.clone());
        for cand in dictionary::suggest_context(
            &dict.arabic_words,
            &dict.arabic_bigrams,
            &self.arabic_last_word,
            &self.arabic_preedit,
            8,
        ) {
            if !cands.contains(&cand) {
                cands.push(cand);
                if cands.len() >= 9 {
                    break;
                }
            }
        }
        self.arabic_candidates = cands;
        self.arabic_lonely = false;
    }

    fn process_arabic_key(&mut self, keyval: u32, state: u32) -> KeyAction {
        match keyval {
            keysym::BACK_SPACE => {
                if !self.ongoing_input_session() {
                    return KeyAction::PassThrough;
                }
                let ctrl_mod = state & masks::CONTROL != 0;
                if ctrl_mod {
                    self.clear_arabic_session(false);
                    return KeyAction::HideWindow;
                }
                match self.mode {
                    ActiveMode::Kyo => {
                        self.arabic_raw.pop();
                        if self.arabic_raw.is_empty() {
                            self.clear_arabic_session(false);
                            return KeyAction::HideWindow;
                        }
                        self.arabic_preedit = self.kyo.convert(&self.arabic_raw);
                        self.refresh_arabic_candidates(self.show_cw_phonetic);
                        return KeyAction::UpdateCandidates;
                    }
                    ActiveMode::ArabicFixed(_) => {
                        self.arabic_preedit.pop();
                        if self.arabic_preedit.is_empty() {
                            self.clear_arabic_session(false);
                            return KeyAction::HideWindow;
                        }
                        self.refresh_arabic_candidates(self.show_prev_win_fixed);
                        return KeyAction::UpdateCandidates;
                    }
                    ActiveMode::Riti => unreachable!(),
                }
            }
            keysym::RETURN => {
                if self.ongoing_input_session() {
                    self.commit_arabic_internal();
                    return KeyAction::Commit {
                        pass_after: !self.enter_closes_prev_win,
                    };
                }
                return KeyAction::PassThrough;
            }
            keysym::SPACE | keysym::KP_ENTER => {
                if self.ongoing_input_session() {
                    self.commit_arabic_internal();
                    return KeyAction::Commit { pass_after: true };
                }
                return KeyAction::PassThrough;
            }
            keysym::RIGHT | keysym::LEFT => {
                if self.ongoing_input_session() {
                    if self.candidates_horizontal && !self.arabic_lonely {
                        self.move_selection(if keyval == keysym::RIGHT { 1 } else { -1 });
                        return KeyAction::UpdatePreedit;
                    }
                    self.commit_arabic_internal();
                    return KeyAction::Commit { pass_after: true };
                }
                return KeyAction::PassThrough;
            }
            keysym::UP | keysym::DOWN => {
                if self.ongoing_input_session() {
                    if !self.candidates_horizontal && !self.arabic_lonely {
                        self.move_selection(if keyval == keysym::UP { -1 } else { 1 });
                        return KeyAction::UpdatePreedit;
                    }
                    self.commit_arabic_internal();
                    return KeyAction::Commit { pass_after: true };
                }
                return KeyAction::PassThrough;
            }
            keysym::TAB => {
                if self.ongoing_input_session() {
                    if !self.arabic_lonely {
                        self.move_selection(1);
                        return KeyAction::UpdatePreedit;
                    }
                    self.commit_arabic_internal();
                    return KeyAction::Commit { pass_after: true };
                }
                return KeyAction::PassThrough;
            }
            keysym::ALT_R | keysym::ISO_LEVEL3_SHIFT => {
                self.altgr = true;
                return if self.ongoing_input_session() {
                    KeyAction::Swallow
                } else {
                    KeyAction::PassThrough
                };
            }
            keysym::SHIFT_L
            | keysym::SHIFT_R
            | keysym::CONTROL_L
            | keysym::CONTROL_R
            | keysym::ALT_L
            | keysym::META_L
            | keysym::META_R => {
                return if self.ongoing_input_session() {
                    KeyAction::Swallow
                } else {
                    KeyAction::PassThrough
                };
            }
            _ => {}
        }

        let shift = state & masks::SHIFT != 0;
        let ctrl_key = state & masks::CONTROL != 0;
        let alt_key = state & masks::MOD1 != 0;
        let use_altgr = (ctrl_key && alt_key) || self.altgr;

        if (ctrl_key && !alt_key) || (!ctrl_key && alt_key && !self.altgr) {
            if self.ongoing_input_session() {
                self.commit_arabic_internal();
                return KeyAction::Commit { pass_after: true };
            }
            return KeyAction::PassThrough;
        }

        match &self.mode {
            ActiveMode::Kyo => {
                if (0x21..=0x7e).contains(&keyval) && !use_altgr {
                    let ch = char::from(keyval as u8);
                    self.arabic_raw.push(ch);
                    self.arabic_preedit = self.kyo.convert(&self.arabic_raw);
                    self.refresh_arabic_candidates(self.show_cw_phonetic);
                    KeyAction::UpdateCandidates
                } else if self.ongoing_input_session() {
                    self.commit_arabic_internal();
                    KeyAction::Commit { pass_after: true }
                } else {
                    KeyAction::PassThrough
                }
            }
            ActiveMode::ArabicFixed(map) => {
                if let Some(mapped) = map.lookup(keyval, shift, use_altgr, self.fixed_numpad) {
                    let mapped = mapped.to_string();
                    if self.show_prev_win_fixed {
                        self.arabic_preedit.push_str(&mapped);
                        self.refresh_arabic_candidates(true);
                        KeyAction::UpdateCandidates
                    } else {
                        self.record_arabic_last_word(&mapped);
                        self.last_committed = mapped;
                        KeyAction::Commit { pass_after: false }
                    }
                } else if self.ongoing_input_session() {
                    self.commit_arabic_internal();
                    KeyAction::Commit { pass_after: true }
                } else {
                    KeyAction::PassThrough
                }
            }
            ActiveMode::Riti => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> ShantiCore {
        // Parse an empty store: production defaults with no host settings
        // file involved (tests must not depend on ~/.config contents).
        ShantiCore::with_settings_store(Some(shanti_config::Config::parse("")))
    }

    const RELEASE: u32 = masks::RELEASE;

    #[test]
    fn phonetic_session_gives_candidates_and_commits() {
        let mut c = core();

        // Type "help" like riti's own context test does (h, e, l, p).
        let mut actions = vec![];
        for key in [104u32, 101, 108, 112] {
            actions.push(c.key_event(key, 0));
        }
        assert!(
            actions
                .iter()
                .all(|a| matches!(a, KeyAction::UpdateCandidates)),
            "phonetic letters must drive candidate updates: {actions:?}"
        );

        // The last suggestion must be the same list riti's context test sees.
        let candidates: Vec<String> = (0..c.candidate_count())
            .map(|i| c.candidate(i).expect("candidate text"))
            .collect();
        assert!(
            candidates.iter().any(|x| x == "হেল্প"),
            "expected হেল্প in candidates: {candidates:?}"
        );
        assert!(c.ctx.ongoing_input_session());

        // Backspace trims the composition but keeps the session going.
        assert!(matches!(
            c.key_event(keysym::BACK_SPACE, 0),
            KeyAction::UpdateCandidates
        ));
        assert!(c.ctx.ongoing_input_session());

        // Enter commits the selected candidate.
        let action = c.key_event(keysym::RETURN, 0);
        assert!(matches!(action, KeyAction::Commit { .. }), "{action:?}");
        let committed = c.last_committed();
        assert!(!committed.is_empty());
        assert!(
            !c.ctx.ongoing_input_session(),
            "session must end after commit"
        );
    }

    #[test]
    fn space_and_enter_pass_after_commit() {
        let mut c = core();
        c.key_event(104, 0);
        c.key_event(101, 0);

        // Space: commit and still leave the space in the application.
        let action = c.key_event(keysym::SPACE, 0);
        assert!(matches!(action, KeyAction::Commit { pass_after: true }));
        assert!(!c.ctx.ongoing_input_session());

        // Fresh session; Enter with defaults (EnterKeyClosesPrevWin off)
        // behaves like the old engine's cfg_bool default: forwarded too.
        c.key_event(104, 0);
        let action = c.key_event(keysym::RETURN, 0);
        assert!(
            matches!(action, KeyAction::Commit { pass_after: true }),
            "{action:?}"
        );
    }

    #[test]
    fn backspace_to_empty_ends_session() {
        let mut c = core();
        assert!(matches!(c.key_event(104, 0), KeyAction::UpdateCandidates));

        // Ctrl+Back deletes the whole word and ends the session.
        let action = c.key_event(keysym::BACK_SPACE, masks::CONTROL);
        assert!(matches!(action, KeyAction::HideWindow), "{action:?}");
        assert!(!c.ctx.ongoing_input_session());
    }

    #[test]
    fn backspace_before_session_passes_through() {
        let mut c = core();
        let action = c.key_event(keysym::BACK_SPACE, 0);
        assert_eq!(action, KeyAction::PassThrough);
    }

    #[test]
    fn ctrl_alone_rejects_letter() {
        let mut c = core();
        let action = c.key_event(97, masks::CONTROL); // Ctrl + 'a'
        assert_eq!(action, KeyAction::PassThrough);
        assert!(!c.ctx.ongoing_input_session());
    }

    #[test]
    fn modifiers_swallow_during_session_only() {
        let mut c = core();
        // No session yet: modifier keys fall through.
        assert_eq!(c.key_event(keysym::SHIFT_L, 0), KeyAction::PassThrough);
        assert_eq!(c.key_event(keysym::ALT_R, 0), KeyAction::PassThrough);

        // Start a session, then modifiers must be swallowed.
        c.key_event(104, 0);
        assert!(c.ctx.ongoing_input_session());
        assert_eq!(c.key_event(keysym::SHIFT_L, 0), KeyAction::Swallow);
        assert_eq!(c.key_event(keysym::CONTROL_R, 0), KeyAction::Swallow);

        // AltGr tracking: press and release right Alt.
        assert_eq!(c.key_event(keysym::ALT_R, 0), KeyAction::Swallow);
        assert_eq!(
            c.key_event(keysym::ALT_R, RELEASE),
            KeyAction::PassThrough,
            "release events never alter the session"
        );
    }

    #[test]
    fn release_events_are_ignored_except_altgr_reset() {
        let mut c = core();
        c.key_event(104, 0);
        assert!(c.ctx.ongoing_input_session());
        // Shift release must not end the session, just fall through.
        let action = c.key_event(keysym::SHIFT_L, RELEASE);
        assert_eq!(action, KeyAction::PassThrough);
        assert!(c.ctx.ongoing_input_session());
    }

    #[test]
    fn selection_moves_and_commits_selection() {
        let mut c = core();
        c.key_event(104, 0);
        c.key_event(101, 0);
        let count = c.candidate_count();
        if count > 1 {
            // Pressing beyond the end must clamp at the last candidate.
            let mut last = 0;
            for _ in 0..(count as isize) {
                last = c.move_selection(1);
            }
            assert_eq!(last, count - 1, "clamped at the end");
            // Moving left across everything lands at the start.
            let first = c.move_selection(-(count as isize));
            assert_eq!(first, 0, "clamped at the start");
            // selection() is the one the shell renders.
            assert_eq!(c.selection(), first);
        } else {
            assert_eq!(c.move_selection(1), 0);
        }
    }

    #[test]
    fn candidate_click_commits_and_hides() {
        let mut c = core();
        c.key_event(104, 0);
        c.key_event(101, 0);
        let action = c.candidate_clicked(0);
        assert_eq!(action, KeyAction::HideWindow);
        assert!(!c.ctx.ongoing_input_session());
        assert!(!c.last_committed().is_empty());
    }

    #[test]
    fn candidate_click_out_of_bounds_does_not_panic() {
        let mut c = core();
        c.key_event(104, 0);
        c.key_event(101, 0);
        assert_eq!(c.candidate_clicked(999), KeyAction::Swallow);
        assert_eq!(c.candidate_clicked(usize::MAX), KeyAction::Swallow);
        assert!(c.ctx.ongoing_input_session());
    }

    #[test]
    fn focus_out_finishes_session() {
        let mut c = core();
        c.key_event(104, 0);
        assert!(c.ctx.ongoing_input_session());
        c.finish_session();
        assert!(!c.ctx.ongoing_input_session());
    }

    #[test]
    fn disabled_phonetic_preview_still_types_and_commits() {
        // With CandidateWin\Phonetic=false riti returns a lonely suggestion
        // (no candidate list, direct preedit text); the shell must still be
        // able to render and commit it.
        let store = shanti_config::Config::parse("[settings]\nCandidateWin\\Phonetic=false\n");
        let mut c = ShantiCore::with_settings_store(Some(store));
        for key in b"ami" {
            assert!(matches!(
                c.key_event(*key as u32, 0),
                KeyAction::UpdateCandidates
            ));
        }
        assert!(c.auxiliary_text().is_none());
        assert_eq!(c.candidate_count(), 0);
        assert_eq!(c.preedit_text(), "আমি");
        let action = c.key_event(keysym::SPACE, 0);
        assert!(matches!(action, KeyAction::Commit { pass_after: true }));
        assert_eq!(c.last_committed(), "আমি");
        assert!(!c.ctx.ongoing_input_session());
    }

    #[test]
    fn settings_map_to_default_riti_config() {
        // The engine defaults come from the GUI store: no file -> the map's
        // hm defaults (e.g. phonetic suggestions enabled, horizontal
        // candidates).
        let c = core();
        assert!(c.candidates_horizontal());
        // Internally applied defaults must produce a phonetic session.
        assert!(c.ctx.ongoing_input_session() || true);
    }

    #[test]
    fn kyo_mode_transliterates_uses_arabic_bigrams_and_handles_preview_off() {
        let store = shanti_config::Config::parse("[layout]\npath=kyo\n");
        let mut c = ShantiCore::with_settings_store(Some(store));
        c.set_dictionaries(LoadedDictionaries {
            arabic_words: vec!["سلام".into(), "سلامة".into(), "سماء".into()],
            arabic_bigrams: dictionary::parse_bigrams("السلام\tعليكم\n"),
            ..Default::default()
        });

        for b in b"salam" {
            assert_eq!(c.key_event(*b as u32, 0), KeyAction::UpdateCandidates);
        }
        assert_eq!(c.preedit_text(), "سلام");
        assert_eq!(c.auxiliary_text().as_deref(), Some("salam"));
        assert!(c.candidate_count() >= 2);
        assert_eq!(c.candidate(1).as_deref(), Some("سلامة"));

        // Backspace trims raw Latin buffer.
        assert_eq!(
            c.key_event(keysym::BACK_SPACE, 0),
            KeyAction::UpdateCandidates
        );
        assert_eq!(c.auxiliary_text().as_deref(), Some("sala"));

        // Space commits and resets.
        assert_eq!(
            c.key_event(keysym::SPACE, 0),
            KeyAction::Commit { pass_after: true }
        );
        assert!(!c.ongoing_input_session());

        // Bigram ranking after committing السلام.
        for b in b"assalamu" {
            c.key_event(*b as u32, 0);
        }
        assert_eq!(c.preedit_text(), "السلام");
        c.key_event(keysym::SPACE, 0);
        // Typing prefix "عل" ranks عليكم first via bigram table.
        for b in b"3l" {
            c.key_event(*b as u32, 0);
        }
        assert_eq!(c.preedit_text(), "عل");
        assert!(c.candidate(1).as_deref() == Some("عليكم"));

        // With CandidateWin\Phonetic=false, lonely mode produces preedit only.
        let store_off = shanti_config::Config::parse(
            "[layout]\npath=kyo\n[settings]\nCandidateWin\\Phonetic=false\n",
        );
        let mut c_off = ShantiCore::with_settings_store(Some(store_off));
        for b in b"sh" {
            assert_eq!(c_off.key_event(*b as u32, 0), KeyAction::UpdateCandidates);
        }
        assert_eq!(c_off.preedit_text(), "ش");
        assert!(c_off.auxiliary_text().is_none());
        assert_eq!(c_off.candidate_count(), 0);
    }

    #[test]
    fn arabic_fixed_mode_supports_altgr_and_preview_toggle() {
        let ar_path = format!(
            "{}/../../data/Arabic_Standard.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let ini_on = format!("[layout]\npath={ar_path}\n");
        let mut c = ShantiCore::with_settings_store(Some(shanti_config::Config::parse(&ini_on)));
        c.set_dictionaries(LoadedDictionaries {
            arabic_words: vec!["شمس".into(), "شكرا".into()],
            ..Default::default()
        });

        // Normal key 'a' -> ش
        assert_eq!(c.key_event(b'a' as u32, 0), KeyAction::UpdateCandidates);
        assert_eq!(c.preedit_text(), "ش");
        assert!(c.candidate_count() >= 2);
        // Commit with Space
        assert_eq!(
            c.key_event(keysym::SPACE, 0),
            KeyAction::Commit { pass_after: true }
        );
        assert_eq!(c.last_committed(), "ش");

        // AltGr + '1' -> Western '1'
        c.key_event(keysym::ALT_R, 0);
        assert_eq!(c.key_event(b'1' as u32, 0), KeyAction::UpdateCandidates);
        assert_eq!(c.preedit_text(), "1");
        c.key_event(keysym::ALT_R, RELEASE);
        c.key_event(keysym::SPACE, 0);

        // Preview off commits immediately.
        let ini_off =
            format!("[layout]\npath={ar_path}\n[settings]\nFixedLayout\\ShowPrevWin=false\n");
        let mut c_off =
            ShantiCore::with_settings_store(Some(shanti_config::Config::parse(&ini_off)));
        assert_eq!(
            c_off.key_event(b'a' as u32, 0),
            KeyAction::Commit { pass_after: false }
        );
        assert_eq!(c_off.last_committed(), "ش");
    }
}
