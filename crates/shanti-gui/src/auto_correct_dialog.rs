use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use adw::prelude::*;
use adw::{HeaderBar, NavigationPage, Toast, ToastOverlay, ToolbarView};
use gtk::{Box as GtkBox, Button, Entry, Label, ListBox, ListBoxRow, Orientation, ScrolledWindow};

use shanti_core::preview::Preview;

const BUNDLED_AUTOCORRECT: &str = include_str!("../../../src/engine/riti/data/autocorrect.json");

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
struct AutoCorrectState {
    bundled: BTreeMap<String, String>,
    user: Rc<RefCell<BTreeMap<String, String>>>,
    merged: Rc<RefCell<Vec<(String, String)>>>,
    list_box: ListBox,
    replace_entry: Entry,
    with_entry: Entry,
    user_path: std::path::PathBuf,
}

impl AutoCorrectState {
    fn bundled_entries() -> BTreeMap<String, String> {
        serde_json::from_str(BUNDLED_AUTOCORRECT).unwrap_or_default()
    }

    fn load_user_entries() -> BTreeMap<String, String> {
        std::fs::read_to_string(shanti_paths::user_data_dir().join("autocorrect.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Write `autocorrect.json` atomically so `ibus-engine-shanti` (`riti`)
    /// never reads a truncated JSON file and panics.
    fn save_user_entries(&self) {
        let parent = self
            .user_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(json) = serde_json::to_string_pretty(&*self.user.borrow()) else {
            return;
        };
        let file_name = self
            .user_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("autocorrect.json");
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = parent.join(format!(".{file_name}.tmp.{}.{seq}", std::process::id()));

        let Ok(mut file) = OpenOptions::new().write(true).create_new(true).open(&tmp) else {
            return;
        };
        let write_res = file
            .write_all(json.as_bytes())
            .and_then(|()| file.sync_all());
        drop(file);
        if write_res.is_err() || std::fs::rename(&tmp, &self.user_path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    /// Merged view: bundled entries with the user overrides applied.
    fn row_entry(&self, index: i32) -> Option<(String, String)> {
        let idx = usize::try_from(index).ok()?;
        self.merged.borrow().get(idx).cloned()
    }

    fn refresh_list(&self) {
        let mut entries: BTreeMap<String, String> = self.bundled.clone();
        for (replace, with) in self.user.borrow().iter() {
            entries.insert(replace.clone(), with.clone());
        }
        let merged: Vec<(String, String)> = entries.into_iter().collect();

        while let Some(child) = self.list_box.first_child() {
            self.list_box.remove(&child);
        }
        for (replace, with) in &merged {
            let row = ListBoxRow::new();
            let hbox = GtkBox::new(Orientation::Horizontal, 6);
            hbox.set_hexpand(true);
            hbox.set_margin_top(6);
            hbox.set_margin_bottom(6);
            hbox.set_margin_start(8);
            hbox.set_margin_end(8);
            let r_label = Label::new(Some(replace));
            r_label.set_hexpand(true);
            r_label.set_xalign(0.0);
            let w_label = Label::new(Some(with));
            w_label.set_hexpand(true);
            w_label.set_xalign(0.0);
            hbox.append(&r_label);
            hbox.append(&w_label);
            row.set_child(Some(&hbox));
            self.list_box.append(&row);
        }
        *self.merged.borrow_mut() = merged;
    }
}

/// Build an inline AutoCorrect editor `NavigationPage` that pushes onto the
/// settings window's `NavigationView` with a native back button.
///
/// Bundled entries are read-only; editing or adding writes the user override
/// file (`~/.local/share/shanti-keyboard/autocorrect.json`), which the engine
/// merges over the bundled dictionary. The previews run through the real
/// engine (`shanti_core::preview`), not a second transliteration parser.
pub fn build_autocorrect_page(overlay: &ToastOverlay) -> NavigationPage {
    let toolbar_view = ToolbarView::new();
    let header = HeaderBar::new();
    toolbar_view.add_top_bar(&header);

    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(18);
    content.set_margin_end(18);

    let form = GtkBox::new(Orientation::Horizontal, 8);
    form.set_hexpand(true);

    let fields = GtkBox::new(Orientation::Vertical, 6);
    fields.set_hexpand(true);
    let replace_entry = Entry::new();
    replace_entry.set_placeholder_text(Some("Replace"));
    replace_entry.set_hexpand(true);
    let with_entry = Entry::new();
    with_entry.set_placeholder_text(Some("With"));
    with_entry.set_hexpand(true);
    fields.append(&replace_entry);
    fields.append(&with_entry);
    form.append(&fields);

    let previews = GtkBox::new(Orientation::Vertical, 6);
    previews.set_hexpand(true);
    let preview_replace = Label::new(None);
    preview_replace.add_css_class("dim-label");
    preview_replace.set_xalign(0.0);
    let preview_with = Label::new(None);
    preview_with.add_css_class("dim-label");
    preview_with.set_xalign(0.0);
    previews.append(&preview_replace);
    previews.append(&preview_with);
    form.append(&previews);

    content.append(&form);

    let actions = GtkBox::new(Orientation::Horizontal, 6);
    actions.set_halign(gtk::Align::End);
    let clear_btn = Button::with_label("Clear");
    clear_btn.set_sensitive(false);
    let update_btn = Button::with_label("Add/Update");
    update_btn.add_css_class("suggested-action");
    update_btn.set_sensitive(false);
    actions.append(&clear_btn);
    actions.append(&update_btn);
    content.append(&actions);

    let list_scroll = ScrolledWindow::new();
    list_scroll.set_hexpand(true);
    list_scroll.set_vexpand(true);
    let list_box = ListBox::new();
    list_box.add_css_class("boxed-list");
    list_box.set_selection_mode(gtk::SelectionMode::Single);
    list_scroll.set_child(Some(&list_box));
    content.append(&list_scroll);

    toolbar_view.set_content(Some(&content));

    let state = AutoCorrectState {
        bundled: AutoCorrectState::bundled_entries(),
        user: Rc::new(RefCell::new(AutoCorrectState::load_user_entries())),
        merged: Rc::new(RefCell::new(Vec::new())),
        list_box,
        replace_entry,
        with_entry,
        user_path: shanti_paths::user_data_dir().join("autocorrect.json"),
    };
    state.refresh_list();

    let preview = Rc::new(RefCell::new(Preview::new()));

    // Previews and button sensitivity track the two entry fields.
    let replace = state.replace_entry.clone();
    let with = state.with_entry.clone();
    let preview_replace_c = preview_replace.clone();
    let update_btn_c = update_btn.clone();
    let clear_btn_c = clear_btn.clone();
    let preview_c = Rc::clone(&preview);
    replace.connect_changed(move |entry| {
        let text = entry.text().to_string();
        let converted = if text.is_empty() {
            String::new()
        } else {
            preview_c.borrow_mut().transliterate(&text)
        };
        preview_replace_c.set_text(&converted);
        update_btn_c.set_sensitive(!text.is_empty() && !with.text().is_empty());
        clear_btn_c.set_sensitive(!text.is_empty() || !with.text().is_empty());
    });

    let replace = state.replace_entry.clone();
    let with = state.with_entry.clone();
    let preview_replace_c = preview_replace;
    let preview_with_c = preview_with;
    let update_btn_c = update_btn.clone();
    let clear_btn_c = clear_btn.clone();
    let preview_c = Rc::clone(&preview);
    with.connect_changed(move |entry| {
        let text = entry.text().to_string();
        let replace_text = replace.text().to_string();
        // Smiley rule: an entry that maps a string to itself is shown
        // verbatim instead of being transliterated.
        let converted = if text.is_empty() {
            String::new()
        } else if replace_text == text {
            text.clone()
        } else {
            preview_c.borrow_mut().transliterate(&text)
        };
        if replace_text.is_empty() {
            preview_replace_c.set_text("");
        }
        preview_with_c.set_text(&converted);
        update_btn_c.set_sensitive(!text.is_empty() && !replace_text.is_empty());
        clear_btn_c.set_sensitive(!text.is_empty() || !replace_text.is_empty());
    });

    // Selecting a row fills the editor (weak refs break GTK reference cycles).
    let state_row = state.clone();
    let replace_weak = state.replace_entry.downgrade();
    let with_weak = state.with_entry.downgrade();
    state.list_box.connect_row_selected(move |_, row| {
        let Some(row) = row else { return };
        let Some((replace, with)) = state_row.row_entry(row.index()) else {
            return;
        };
        if let Some(entry) = replace_weak.upgrade() {
            entry.set_text(&replace);
        }
        if let Some(entry) = with_weak.upgrade() {
            entry.set_text(&with);
        }
    });

    let replace_weak = state.replace_entry.downgrade();
    let with_weak = state.with_entry.downgrade();
    clear_btn.connect_clicked(move |_| {
        if let Some(entry) = replace_weak.upgrade() {
            entry.set_text("");
        }
        if let Some(entry) = with_weak.upgrade() {
            entry.set_text("");
        }
    });

    let state_c = state;
    let overlay_weak = overlay.downgrade();
    update_btn.connect_clicked(move |_| {
        let replace = state_c.replace_entry.text().trim().to_string();
        let with = state_c.with_entry.text().trim().to_string();
        if replace.is_empty() || with.is_empty() {
            return;
        }
        state_c.user.borrow_mut().insert(replace, with);
        state_c.save_user_entries();
        state_c.refresh_list();
        if let Some(overlay) = overlay_weak.upgrade() {
            overlay.add_toast(Toast::builder().title("Entry saved").build());
        }
    });

    NavigationPage::builder()
        .title("AutoCorrect Entries")
        .child(&toolbar_view)
        .build()
}
