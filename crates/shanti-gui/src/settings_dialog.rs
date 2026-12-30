use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use adw::{
    ActionRow, AlertDialog, Breakpoint, BreakpointCondition, ComboRow, HeaderBar, NavigationPage,
    NavigationSplitView, NavigationView, PreferencesGroup, PreferencesPage, SwitchRow, Toast,
    ToastOverlay, ToolbarView, ViewStack, Window,
};
use gtk::{
    gdk, gio, glib, Box as GtkBox, Button, CheckButton, EventControllerKey, Image, Label, ListBox,
    ListBoxRow, Orientation, Overflow, ScrolledWindow, Separator, ShortcutLabel, StringList,
    Switch,
};
use shanti_config::Settings;
use shanti_desktop::{
    has_managed_files, install, is_applicable, remove, setup_needed_files, DesktopEnvironment,
    Error, Paths, ServiceControl, SERVICE_UNIT,
};
use shanti_layout::{LayoutFile, LayoutKind};

use crate::about_dialog::AboutDialog;
use crate::about_file::AboutFile;
use crate::auto_correct_dialog::build_autocorrect_page;
use crate::layout_manager;
use crate::layout_viewer::LayoutViewer;

/// Real `ServiceControl` backed by `org.freedesktop.systemd1` over the session
/// D-Bus via `gio::DBusProxy`, matching the retired Qt `FlatpakIbusIntegration`.
#[derive(Default)]
pub struct GioSystemdService {
    manager: RefCell<Option<gio::DBusProxy>>,
}

impl GioSystemdService {
    fn manager_proxy(&self) -> Result<gio::DBusProxy, Error> {
        if let Some(proxy) = self.manager.borrow().as_ref() {
            return Ok(proxy.clone());
        }
        let proxy = gio::DBusProxy::for_bus_sync(
            gio::BusType::Session,
            gio::DBusProxyFlags::NONE,
            None,
            "org.freedesktop.systemd1",
            "/org/freedesktop/systemd1",
            "org.freedesktop.systemd1.Manager",
            gio::Cancellable::NONE,
        )
        .map_err(|_| Error::ServiceUnavailable)?;
        *self.manager.borrow_mut() = Some(proxy.clone());
        Ok(proxy)
    }
}

impl ServiceControl for GioSystemdService {
    fn is_active(&self) -> Result<bool, Error> {
        let manager = self.manager_proxy()?;
        let unit_reply = manager
            .call_sync(
                "GetUnit",
                Some(&(SERVICE_UNIT,).to_variant()),
                gio::DBusCallFlags::NONE,
                -1,
                gio::Cancellable::NONE,
            )
            .map_err(|_| Error::ServiceUnavailable)?;

        let unit_path = unit_reply
            .child_value(0)
            .str()
            .ok_or(Error::ServiceUnavailable)?
            .to_string();

        let props = gio::DBusProxy::for_bus_sync(
            gio::BusType::Session,
            gio::DBusProxyFlags::NONE,
            None,
            "org.freedesktop.systemd1",
            &unit_path,
            "org.freedesktop.DBus.Properties",
            gio::Cancellable::NONE,
        )
        .map_err(|_| Error::ServiceUnavailable)?;

        let state_reply = props
            .call_sync(
                "Get",
                Some(&("org.freedesktop.systemd1.Unit", "ActiveState").to_variant()),
                gio::DBusCallFlags::NONE,
                -1,
                gio::Cancellable::NONE,
            )
            .map_err(|_| Error::ServiceUnavailable)?;

        let boxed = state_reply.child_value(0);
        let inner = boxed.as_variant().unwrap_or(boxed);
        Ok(inner.str() == Some("active"))
    }

    fn reload(&self) -> Result<(), Error> {
        let manager = self.manager_proxy()?;
        manager
            .call_sync(
                "Reload",
                None,
                gio::DBusCallFlags::NONE,
                -1,
                gio::Cancellable::NONE,
            )
            .map_err(|_| Error::ServiceUnavailable)?;
        Ok(())
    }

    fn restart_unit(&self) -> Result<(), Error> {
        let manager = self.manager_proxy()?;
        manager
            .call_sync(
                "RestartUnit",
                Some(&(SERVICE_UNIT, "replace").to_variant()),
                gio::DBusCallFlags::NONE,
                -1,
                gio::Cancellable::NONE,
            )
            .map_err(|_| Error::ServiceUnavailable)?;
        Ok(())
    }
}

/// A preferences row with a switch. Writes the store on every change.
fn add_switch(
    group: &PreferencesGroup,
    title: &str,
    subtitle: Option<&str>,
    settings: &Rc<RefCell<Settings>>,
    updating: &Rc<Cell<bool>>,
    get: fn(&Settings) -> bool,
    apply: fn(&mut Settings, bool),
) -> Switch {
    let row = ActionRow::new();
    row.set_title(title);
    if let Some(sub) = subtitle {
        row.set_subtitle(sub);
    }

    let switch = Switch::new();
    switch.set_active(get(&settings.borrow()));
    switch.set_valign(gtk::Align::Center);
    row.add_suffix(&switch);
    row.set_activatable_widget(Some(&switch));
    group.add(&row);

    let settings = Rc::clone(settings);
    let updating = Rc::clone(updating);
    switch.connect_active_notify(move |switch| {
        if updating.get() {
            return;
        }
        let mut settings = settings.borrow_mut();
        apply(&mut settings, switch.is_active());
        let _ = settings.save();
    });

    switch
}

/// A preferences row with a drop-down and a Refine-style reset-to-default
/// button separated by a vertical hairline.
#[allow(clippy::too_many_arguments)]
fn add_combo(
    group: &PreferencesGroup,
    title: &str,
    options: &[&str],
    selected: u32,
    default_index: u32,
    settings: &Rc<RefCell<Settings>>,
    updating: &Rc<Cell<bool>>,
    apply: fn(&mut Settings, u32),
) -> ComboRow {
    let row = ComboRow::new();
    row.set_title(title);
    row.set_model(Some(&StringList::new(options)));
    row.set_selected(selected);

    let sep = Separator::new(Orientation::Vertical);
    sep.set_margin_top(8);
    sep.set_margin_bottom(8);
    sep.set_margin_start(4);

    let reset_btn = Button::from_icon_name("edit-undo-symbolic");
    reset_btn.add_css_class("flat");
    reset_btn.set_valign(gtk::Align::Center);
    reset_btn.set_tooltip_text(Some("Reset to default"));
    let is_dirty = selected != default_index;
    reset_btn.set_sensitive(is_dirty);
    reset_btn.set_opacity(if is_dirty { 1.0 } else { 0.3 });

    row.add_suffix(&sep);
    row.add_suffix(&reset_btn);
    group.add(&row);

    let settings_c = Rc::clone(settings);
    let updating_c = Rc::clone(updating);
    let reset_btn_c = reset_btn.clone();
    row.connect_selected_notify(move |row| {
        let idx = row.selected();
        let dirty = idx != default_index;
        reset_btn_c.set_sensitive(dirty);
        reset_btn_c.set_opacity(if dirty { 1.0 } else { 0.3 });
        if updating_c.get() {
            return;
        }
        let mut settings = settings_c.borrow_mut();
        apply(&mut settings, idx);
        let _ = settings.save();
    });

    let row_c = row.clone();
    reset_btn.connect_clicked(move |_| {
        row_c.set_selected(default_index);
    });

    row
}

fn topbar_size_to_index(size: &str) -> u32 {
    match size {
        "medium" => 1,
        "large" => 2,
        _ => 0,
    }
}

fn index_to_topbar_size(index: u32) -> &'static str {
    match index {
        1 => "medium",
        2 => "large",
        _ => "small",
    }
}

fn indicator_style_to_index(style: &str) -> u32 {
    match style {
        "symbolic" => 1,
        "glyph" => 2,
        _ => 0,
    }
}

fn index_to_indicator_style(index: u32) -> &'static str {
    match index {
        1 => "symbolic",
        2 => "glyph",
        _ => "color",
    }
}

struct ShortcutRowHandle {
    shortcut_label: ShortcutLabel,
    disabled_label: Label,
    clear_btn: Button,
    get: fn(&Settings) -> &str,
}

fn update_shortcut_widgets(
    shortcut_label: &ShortcutLabel,
    disabled_label: &Label,
    clear_btn: &Button,
    accel: &str,
) {
    let empty = accel.is_empty();
    shortcut_label.set_accelerator(accel);
    shortcut_label.set_visible(!empty);
    disabled_label.set_visible(empty);
    clear_btn.set_sensitive(!empty);
}

fn is_modifier_keyval(key: gdk::Key) -> bool {
    matches!(
        key,
        gdk::Key::Shift_L
            | gdk::Key::Shift_R
            | gdk::Key::Control_L
            | gdk::Key::Control_R
            | gdk::Key::Alt_L
            | gdk::Key::Alt_R
            | gdk::Key::Meta_L
            | gdk::Key::Meta_R
            | gdk::Key::Super_L
            | gdk::Key::Super_R
            | gdk::Key::Hyper_L
            | gdk::Key::Hyper_R
            | gdk::Key::ISO_Level3_Shift
            | gdk::Key::ISO_Level5_Shift
            | gdk::Key::Caps_Lock
            | gdk::Key::Shift_Lock
            | gdk::Key::Num_Lock
            | gdk::Key::Scroll_Lock
            | gdk::Key::Mode_switch
    )
}

fn open_shortcut_capture_dialog(parent: &Window, title: &str, on_captured: Rc<dyn Fn(String)>) {
    let capture_win = Window::builder()
        .title(format!("Set Shortcut: {title}"))
        .transient_for(parent)
        .modal(true)
        .resizable(false)
        .default_width(360)
        .default_height(180)
        .build();

    let toolbar = ToolbarView::new();
    toolbar.add_top_bar(&HeaderBar::new());

    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);
    content.set_valign(gtk::Align::Center);
    content.set_halign(gtk::Align::Center);

    let heading = Label::new(Some("Press a new shortcut"));
    heading.add_css_class("title-3");
    let hint = Label::new(Some("Press Escape to cancel, or BackSpace to disable."));
    hint.add_css_class("dim-label");
    hint.set_wrap(true);
    hint.set_justify(gtk::Justification::Center);

    content.append(&heading);
    content.append(&hint);
    toolbar.set_content(Some(&content));
    capture_win.set_content(Some(&toolbar));

    let key_ctrl = EventControllerKey::new();
    key_ctrl.set_propagation_phase(gtk::PropagationPhase::Capture);
    let win_c = capture_win.clone();
    key_ctrl.connect_key_pressed(move |_, keyval, _keycode, state| {
        let mods = state
            & (gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::SHIFT_MASK
                | gdk::ModifierType::ALT_MASK
                | gdk::ModifierType::SUPER_MASK);

        if keyval == gdk::Key::Escape {
            win_c.close();
            return glib::Propagation::Stop;
        }

        if keyval == gdk::Key::BackSpace && mods.is_empty() {
            on_captured(String::new());
            win_c.close();
            return glib::Propagation::Stop;
        }

        if is_modifier_keyval(keyval) {
            return glib::Propagation::Stop;
        }

        let accel = gtk::accelerator_name(keyval, mods);
        if !accel.is_empty() {
            on_captured(accel.to_string());
            win_c.close();
        }
        glib::Propagation::Stop
    });
    capture_win.add_controller(key_ctrl);
    capture_win.present();
}

fn add_shortcut_row(
    group: &PreferencesGroup,
    parent: &Window,
    title: &str,
    settings: &Rc<RefCell<Settings>>,
    get: fn(&Settings) -> &str,
    apply: fn(&mut Settings, String),
) -> ShortcutRowHandle {
    let row = ActionRow::new();
    row.set_title(title);

    let accel = get(&settings.borrow()).to_string();

    let shortcut_label = ShortcutLabel::new(&accel);
    shortcut_label.set_valign(gtk::Align::Center);

    let disabled_label = Label::new(Some("Disabled"));
    disabled_label.add_css_class("dim-label");
    disabled_label.set_valign(gtk::Align::Center);

    let set_btn = Button::with_label("Set");
    set_btn.set_valign(gtk::Align::Center);

    let clear_btn = Button::from_icon_name("edit-clear-symbolic");
    clear_btn.add_css_class("flat");
    clear_btn.set_valign(gtk::Align::Center);
    clear_btn.set_tooltip_text(Some("Clear shortcut"));

    update_shortcut_widgets(&shortcut_label, &disabled_label, &clear_btn, &accel);

    row.add_suffix(&shortcut_label);
    row.add_suffix(&disabled_label);
    row.add_suffix(&set_btn);
    row.add_suffix(&clear_btn);
    group.add(&row);

    let apply_and_update: Rc<dyn Fn(String)> = {
        let settings_c = Rc::clone(settings);
        let sl = shortcut_label.clone();
        let dl = disabled_label.clone();
        let cb = clear_btn.clone();
        Rc::new(move |new_accel: String| {
            {
                let mut s = settings_c.borrow_mut();
                apply(&mut s, new_accel.clone());
                let _ = s.save();
            }
            update_shortcut_widgets(&sl, &dl, &cb, &new_accel);
        })
    };

    let parent_c = parent.clone();
    let title_owned = title.to_string();
    let apply_set = Rc::clone(&apply_and_update);
    set_btn.connect_clicked(move |_| {
        open_shortcut_capture_dialog(&parent_c, &title_owned, Rc::clone(&apply_set));
    });

    let apply_clear = apply_and_update;
    clear_btn.connect_clicked(move |_| {
        apply_clear(String::new());
    });

    ShortcutRowHandle {
        shortcut_label,
        disabled_label,
        clear_btn,
        get,
    }
}

fn show_status_dialog(parent: &Window, heading: &str, body: &str) {
    let dialog = AlertDialog::builder().heading(heading).body(body).build();
    dialog.add_response("ok", "OK");
    dialog.set_default_response(Some("ok"));
    dialog.present(Some(parent));
}

fn refresh_ibus_status(
    service: &GioSystemdService,
    status_row: &ActionRow,
    setup_button: &Button,
    remove_button: &Button,
) {
    let desktop = crate::platform_config::detect_desktop_environment();
    let desktop_name = crate::platform_config::desktop_environment_to_string(desktop);
    let desktop_kind = match desktop {
        crate::platform_config::DesktopEnvironment::Gnome => DesktopEnvironment::Gnome,
        crate::platform_config::DesktopEnvironment::Other => DesktopEnvironment::Other,
    };
    let flatpak_id = std::env::var("FLATPAK_ID").ok();
    let applicable = is_applicable(flatpak_id.as_deref(), desktop_kind);

    let Ok(paths) = Paths::from_env() else {
        status_row.set_subtitle("Failed to determine user paths");
        setup_button.set_sensitive(false);
        remove_button.set_sensitive(false);
        return;
    };

    let managed = has_managed_files(&paths).unwrap_or(false);
    let files_needed = setup_needed_files(&paths).unwrap_or(true);
    let active = service.is_active().unwrap_or(false);

    if !applicable {
        status_row.set_subtitle(&format!(
            "{desktop_name} · Only applicable inside the GNOME Flatpak"
        ));
    } else if files_needed || !active {
        status_row.set_subtitle(&format!(
            "{desktop_name} · Not configured, or GNOME IBus service is unavailable"
        ));
    } else {
        status_row.set_subtitle(&format!(
            "{desktop_name} · Configured (GNOME IBus service active)"
        ));
    }

    setup_button.set_sensitive(applicable);
    remove_button.set_sensitive(applicable && managed);
}

fn layout_kind_label(kind: LayoutKind) -> &'static str {
    match kind {
        LayoutKind::Phonetic => "Phonetic",
        LayoutKind::Fixed => "Fixed",
        LayoutKind::Khipro => "Khipro",
        LayoutKind::Kyo => "Arabic Phonetic",
    }
}

fn build_sidebar_row(title: &str, icon_name: &str) -> ListBoxRow {
    let hbox = GtkBox::new(Orientation::Horizontal, 12);
    hbox.set_margin_top(6);
    hbox.set_margin_bottom(6);
    hbox.set_margin_start(6);
    hbox.set_margin_end(6);

    let icon = Image::from_icon_name(icon_name);
    let label = Label::new(Some(title));
    label.set_xalign(0.0);
    label.set_hexpand(true);

    hbox.append(&icon);
    hbox.append(&label);

    let row = ListBoxRow::new();
    row.set_child(Some(&hbox));
    row
}

fn load_preview_layout(viewer: &Rc<RefCell<LayoutViewer>>, settings: &Settings) {
    let layouts = layout_manager::discover_layouts();
    if let Some(path) = layout_manager::resolve_active_layout_file(settings, &layouts) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            viewer.borrow_mut().set_layout(&text);
        }
    }
}

fn rebuild_layout_rows(
    group: &PreferencesGroup,
    rows_slot: &Rc<RefCell<Vec<ActionRow>>>,
    viewer: &Rc<RefCell<LayoutViewer>>,
    settings: &Rc<RefCell<Settings>>,
    overlay: &ToastOverlay,
    on_layout_changed: &Rc<dyn Fn()>,
) {
    for old_row in rows_slot.borrow_mut().drain(..) {
        group.remove(&old_row);
    }

    let (current_name, disabled_snapshot) = {
        let s = settings.borrow();
        (s.layout_name.clone(), s.disabled_layouts.clone())
    };
    let layouts = layout_manager::discover_layouts();
    let enabled_count = layouts
        .iter()
        .filter(|l| !disabled_snapshot.iter().any(|d| d == &l.name))
        .count();

    for entry in &layouts {
        let is_enabled = !disabled_snapshot.iter().any(|d| d == &entry.name);
        let is_active = entry.name == current_name;

        let row = ActionRow::new();
        row.set_title(&entry.name);
        row.set_subtitle(layout_kind_label(entry.kind));
        row.set_activatable(is_enabled);

        let enable_cb = CheckButton::new();
        enable_cb.set_valign(gtk::Align::Center);
        enable_cb.set_active(is_enabled);
        if is_enabled && enabled_count <= 1 {
            enable_cb.set_sensitive(false);
            enable_cb.set_tooltip_text(Some("At least one layout must remain enabled"));
        } else {
            enable_cb.set_tooltip_text(Some("Enable or disable this layout"));
        }
        row.add_prefix(&enable_cb);

        let check = Image::from_icon_name("object-select-symbolic");
        check.set_valign(gtk::Align::Center);
        check.set_opacity(if is_active { 1.0 } else { 0.0 });
        row.add_prefix(&check);

        let toggling_guard = Rc::new(Cell::new(false));
        let entry_t = entry.clone();
        let layouts_t = layouts.clone();
        let group_t = group.clone();
        let rows_slot_t = Rc::clone(rows_slot);
        let viewer_t = Rc::clone(viewer);
        let settings_t = Rc::clone(settings);
        let overlay_t = overlay.clone();
        let on_changed_t = Rc::clone(on_layout_changed);
        enable_cb.connect_toggled(move |cb| {
            if toggling_guard.get() {
                return;
            }
            let want_enabled = cb.is_active();
            let mut switched_to: Option<String> = None;

            {
                let mut s = settings_t.borrow_mut();
                if want_enabled {
                    s.disabled_layouts.retain(|d| d != &entry_t.name);
                    let _ = s.save();
                } else {
                    let remaining_enabled = layouts_t
                        .iter()
                        .filter(|l| {
                            l.name != entry_t.name
                                && !s.disabled_layouts.iter().any(|d| d == &l.name)
                        })
                        .collect::<Vec<_>>();
                    if remaining_enabled.is_empty() {
                        toggling_guard.set(true);
                        cb.set_active(true);
                        toggling_guard.set(false);
                        overlay_t.add_toast(
                            Toast::builder()
                                .title("At least one layout must remain enabled")
                                .build(),
                        );
                        return;
                    }
                    if !s.disabled_layouts.iter().any(|d| d == &entry_t.name) {
                        s.disabled_layouts.push(entry_t.name.clone());
                    }
                    if s.layout_name == entry_t.name {
                        let next = remaining_enabled[0];
                        layout_manager::apply_layout_selection(&mut s, next);
                        load_preview_layout(&viewer_t, &s);
                        switched_to = Some(next.name.clone());
                    } else {
                        let _ = s.save();
                    }
                }
            }

            if let Some(new_name) = switched_to {
                overlay_t.add_toast(
                    Toast::builder()
                        .title(format!("Active layout switched to {new_name}"))
                        .build(),
                );
                on_changed_t();
            }

            rebuild_layout_rows(
                &group_t,
                &rows_slot_t,
                &viewer_t,
                &settings_t,
                &overlay_t,
                &on_changed_t,
            );
        });

        let info_btn = Button::from_icon_name("dialog-information-symbolic");
        info_btn.add_css_class("flat");
        info_btn.set_valign(gtk::Align::Center);
        info_btn.set_tooltip_text(Some("About this layout"));
        let entry_info = entry.clone();
        info_btn.connect_clicked(move |_| {
            if let Ok(text) = std::fs::read_to_string(&entry_info.file_path) {
                if let Ok(parsed) = LayoutFile::parse(&text) {
                    AboutFile::new(parsed.desc());
                }
            }
        });
        row.add_suffix(&info_btn);

        let entry_c = entry.clone();
        let group_c = group.clone();
        let rows_slot_c = Rc::clone(rows_slot);
        let viewer_c = Rc::clone(viewer);
        let settings_c = Rc::clone(settings);
        let overlay_c = overlay.clone();
        let on_changed_c = Rc::clone(on_layout_changed);
        row.connect_activated(move |_| {
            {
                let mut s = settings_c.borrow_mut();
                layout_manager::apply_layout_selection(&mut s, &entry_c);
                load_preview_layout(&viewer_c, &s);
            }
            overlay_c.add_toast(
                Toast::builder()
                    .title(format!("Active layout: {}", entry_c.name))
                    .build(),
            );
            on_changed_c();
            rebuild_layout_rows(
                &group_c,
                &rows_slot_c,
                &viewer_c,
                &settings_c,
                &overlay_c,
                &on_changed_c,
            );
        });

        group.add(&row);
        rows_slot.borrow_mut().push(row);
    }
}

pub struct SettingsDialog {
    pub window: Window,
    settings: Rc<RefCell<Settings>>,
    updating: Rc<Cell<bool>>,
    topbar_switch_row: SwitchRow,
    topbar_size_row: ComboRow,
    keep_topbar_above_switch: Switch,
    stick_topbar_switch: Switch,
    hide_topbar_overview_switch: Switch,
    indicator_style_row: ComboRow,
    encoding_row: ComboRow,
    shortcut_rows: Vec<ShortcutRowHandle>,
    active_layout_group: PreferencesGroup,
    layout_rows: Rc<RefCell<Vec<ActionRow>>>,
    preview_viewer: Rc<RefCell<LayoutViewer>>,
    toast_overlay: ToastOverlay,
    on_layout_changed: Rc<dyn Fn()>,
    service: Rc<GioSystemdService>,
    status_row: ActionRow,
    setup_button: Button,
    remove_button: Button,
}

impl SettingsDialog {
    pub fn new(on_layout_changed: Rc<dyn Fn()>) -> Self {
        let settings = Rc::new(RefCell::new(Settings::load().unwrap_or_default()));
        let updating = Rc::new(Cell::new(false));

        let window = Window::builder()
            .title("Shanti Keyboard Settings")
            .default_width(880)
            .default_height(600)
            .build();

        let toast_overlay = ToastOverlay::new();

        // ---- Sidebar ----
        let sidebar_toolbar = ToolbarView::new();
        let sidebar_header = HeaderBar::new();
        sidebar_header.set_show_end_title_buttons(false);

        let about_btn = Button::from_icon_name("dialog-information-symbolic");
        about_btn.add_css_class("flat");
        about_btn.set_tooltip_text(Some("About Shanti Keyboard"));
        let window_for_about = window.clone();
        about_btn.connect_clicked(move |_| {
            AboutDialog::new().present(Some(&window_for_about));
        });
        sidebar_header.pack_end(&about_btn);
        sidebar_toolbar.add_top_bar(&sidebar_header);

        let nav_sections: &[(&str, &str, &str)] = &[
            ("layouts", "Layouts", "input-keyboard-symbolic"),
            ("appearance", "Appearance", "applications-graphics-symbolic"),
            ("general", "General", "preferences-system-symbolic"),
            ("phonetic", "Phonetic", "accessories-character-map-symbolic"),
            ("fixed", "Fixed Layouts", "accessories-text-editor-symbolic"),
            ("system", "System & IBus", "emblem-system-symbolic"),
        ];

        let sidebar_list = ListBox::new();
        sidebar_list.add_css_class("navigation-sidebar");
        sidebar_list.set_selection_mode(gtk::SelectionMode::Single);
        for (_, title, icon) in nav_sections {
            sidebar_list.append(&build_sidebar_row(title, icon));
        }

        let sidebar_scroll = ScrolledWindow::new();
        sidebar_scroll.set_vexpand(true);
        sidebar_scroll.set_child(Some(&sidebar_list));
        sidebar_toolbar.set_content(Some(&sidebar_scroll));

        let sidebar_page = NavigationPage::builder()
            .title("Shanti")
            .child(&sidebar_toolbar)
            .build();

        // ---- Content stack & pages ----
        let view_stack = ViewStack::new();
        view_stack.set_hhomogeneous(false);
        view_stack.set_vhomogeneous(false);
        view_stack.set_vexpand(true);
        view_stack.set_hexpand(true);

        // 1. Layouts page
        let layouts_page = PreferencesPage::new();

        let preview_group = PreferencesGroup::new();
        preview_group.set_title("Layout Preview");
        let preview_viewer = Rc::new(RefCell::new(LayoutViewer::new()));
        load_preview_layout(&preview_viewer, &settings.borrow());
        let viewer_for_about = Rc::clone(&preview_viewer);
        preview_viewer
            .borrow()
            .about_button()
            .connect_clicked(move |_| {
                if let Some(desc) = viewer_for_about.borrow().desc() {
                    AboutFile::new(desc);
                }
            });
        let preview_card = GtkBox::new(Orientation::Vertical, 0);
        preview_card.add_css_class("card");
        preview_card.set_overflow(Overflow::Hidden);
        preview_card.set_size_request(-1, 230);
        preview_card.append(preview_viewer.borrow().content());
        preview_group.add(&preview_card);
        layouts_page.add(&preview_group);

        let active_layout_group = PreferencesGroup::new();
        active_layout_group.set_title("Active Layout");
        let layout_rows: Rc<RefCell<Vec<ActionRow>>> = Rc::new(RefCell::new(Vec::new()));
        rebuild_layout_rows(
            &active_layout_group,
            &layout_rows,
            &preview_viewer,
            &settings,
            &toast_overlay,
            &on_layout_changed,
        );
        layouts_page.add(&active_layout_group);

        let custom_group = PreferencesGroup::new();
        custom_group.set_title("Custom Layouts");
        let install_row = ActionRow::new();
        install_row.set_title("Install a Layout…");
        install_row.set_subtitle("Import Avro Keyboard 5 (.avrolayout) or Shanti (.json) files");
        install_row.set_activatable(true);
        install_row.add_suffix(&Image::from_icon_name("go-next-symbolic"));
        let window_for_install = window.clone();
        let active_group_c = active_layout_group.clone();
        let layout_rows_c = Rc::clone(&layout_rows);
        let viewer_c = Rc::clone(&preview_viewer);
        let settings_c = Rc::clone(&settings);
        let overlay_c = toast_overlay.clone();
        let on_changed_c = Rc::clone(&on_layout_changed);
        install_row.connect_activated(move |_| {
            let active_group_cb = active_group_c.clone();
            let layout_rows_cb = Rc::clone(&layout_rows_c);
            let viewer_cb = Rc::clone(&viewer_c);
            let settings_cb = Rc::clone(&settings_c);
            let overlay_cb = overlay_c.clone();
            let on_changed_cb = Rc::clone(&on_changed_c);
            let cb: Rc<dyn Fn()> = Rc::new(move || {
                rebuild_layout_rows(
                    &active_group_cb,
                    &layout_rows_cb,
                    &viewer_cb,
                    &settings_cb,
                    &overlay_cb,
                    &on_changed_cb,
                );
                on_changed_cb();
            });
            crate::run_install_layout_dialog(window_for_install.upcast_ref(), Some(cb));
        });
        custom_group.add(&install_row);
        layouts_page.add(&custom_group);

        view_stack.add_named(&layouts_page, Some("layouts"));

        // 2. Appearance page
        let appearance_page = PreferencesPage::new();

        let floating_topbar_group = PreferencesGroup::new();
        floating_topbar_group.set_title("Floating Top Bar");
        let topbar_switch_row = SwitchRow::new();
        topbar_switch_row.set_title("Show Floating Top Bar");
        topbar_switch_row.set_active(settings.borrow().top_bar_visibility);
        floating_topbar_group.add(&topbar_switch_row);
        {
            let settings_c = Rc::clone(&settings);
            let updating_c = Rc::clone(&updating);
            topbar_switch_row.connect_active_notify(move |row| {
                if updating_c.get() {
                    return;
                }
                let state = row.is_active();
                {
                    let mut s = settings_c.borrow_mut();
                    s.top_bar_visibility = state;
                    let _ = s.save();
                }
                if let Some(app) = gio::Application::default() {
                    app.activate_action("set-topbar-visible", Some(&state.to_variant()));
                }
            });
        }

        let topbar_size_row = add_combo(
            &floating_topbar_group,
            "Bar Size",
            &["Small", "Medium", "Large"],
            topbar_size_to_index(&settings.borrow().top_bar_size),
            0,
            &settings,
            &updating,
            |s, index| s.top_bar_size = index_to_topbar_size(index).to_string(),
        );
        {
            let updating_c = Rc::clone(&updating);
            topbar_size_row.connect_selected_notify(move |row| {
                if updating_c.get() {
                    return;
                }
                let size = index_to_topbar_size(row.selected());
                if let Some(app) = gio::Application::default() {
                    app.activate_action("set-topbar-size", Some(&size.to_variant()));
                }
            });
        }

        let keep_topbar_above_switch = add_switch(
            &floating_topbar_group,
            "Always on Top",
            None,
            &settings,
            &updating,
            |s| s.keep_topbar_above,
            |s, on| s.keep_topbar_above = on,
        );
        let stick_topbar_switch = add_switch(
            &floating_topbar_group,
            "Always on Visible Workspace",
            None,
            &settings,
            &updating,
            |s| s.stick_topbar,
            |s, on| s.stick_topbar = on,
        );
        let hide_topbar_overview_switch = add_switch(
            &floating_topbar_group,
            "Hide from Activities Overview",
            None,
            &settings,
            &updating,
            |s| s.hide_topbar_from_overview,
            |s, on| s.hide_topbar_from_overview = on,
        );
        appearance_page.add(&floating_topbar_group);

        let indicator_group = PreferencesGroup::new();
        indicator_group.set_title("GNOME Top Bar Indicator");
        indicator_group
            .set_description(Some("Requires the Shanti Keyboard GNOME Shell extension."));
        let indicator_style_row = add_combo(
            &indicator_group,
            "Indicator Icon Style",
            &["Color Icon", "Symbolic", "Glyph"],
            indicator_style_to_index(&settings.borrow().indicator_icon_style),
            0,
            &settings,
            &updating,
            |s, index| s.indicator_icon_style = index_to_indicator_style(index).to_string(),
        );
        appearance_page.add(&indicator_group);

        view_stack.add_named(&appearance_page, Some("appearance"));

        // 3. General page
        let general_page = PreferencesPage::new();

        let typing_group = PreferencesGroup::new();
        typing_group.set_title("Typing Behavior");
        add_switch(
            &typing_group,
            "Smart quoting",
            None,
            &settings,
            &updating,
            |s| s.smart_quoting,
            |s, on| s.smart_quoting = on,
        );
        add_switch(
            &typing_group,
            "Enter key closes preview window",
            None,
            &settings,
            &updating,
            |s| s.enter_key_closes_prev_win,
            |s, on| s.enter_key_closes_prev_win = on,
        );
        let encoding_row = add_combo(
            &typing_group,
            "Encoding",
            &["Unicode", "ANSI"],
            if settings.borrow().ansi_encoding {
                1
            } else {
                0
            },
            0,
            &settings,
            &updating,
            |s, index| s.ansi_encoding = index == 1,
        );
        general_page.add(&typing_group);

        let candidate_group = PreferencesGroup::new();
        candidate_group.set_title("Candidate Window");
        add_combo(
            &candidate_group,
            "Candidate window orientation",
            &["Horizontal", "Vertical"],
            if settings.borrow().candidate_win_horizontal {
                0
            } else {
                1
            },
            0,
            &settings,
            &updating,
            |s, index| s.candidate_win_horizontal = index == 0,
        );
        add_switch(
            &candidate_group,
            "Include English in candidate window",
            None,
            &settings,
            &updating,
            |s| s.suggestion_include_english,
            |s, on| s.suggestion_include_english = on,
        );
        general_page.add(&candidate_group);

        let shortcuts_group = PreferencesGroup::new();
        shortcuts_group.set_title("Global Shortcuts");
        shortcuts_group
            .set_description(Some("Requires the Shanti Keyboard GNOME Shell extension."));
        let shortcut_rows = vec![
            add_shortcut_row(
                &shortcuts_group,
                &window,
                "Cycle Keyboard Layout",
                &settings,
                |s| s.shortcut_cycle_layout.as_str(),
                |s, val| s.shortcut_cycle_layout = val,
            ),
            add_shortcut_row(
                &shortcuts_group,
                &window,
                "Toggle Unicode / ANSI",
                &settings,
                |s| s.shortcut_toggle_encoding.as_str(),
                |s, val| s.shortcut_toggle_encoding = val,
            ),
            add_shortcut_row(
                &shortcuts_group,
                &window,
                "Toggle Floating Top Bar",
                &settings,
                |s| s.shortcut_toggle_topbar.as_str(),
                |s, val| s.shortcut_toggle_topbar = val,
            ),
        ];
        general_page.add(&shortcuts_group);

        view_stack.add_named(&general_page, Some("general"));

        // 4. Phonetic page
        let phonetic_page = PreferencesPage::new();

        let phonetic_group = PreferencesGroup::new();
        phonetic_group.set_title("Phonetic Keyboard Layout");
        add_switch(
            &phonetic_group,
            "Show candidate window",
            None,
            &settings,
            &updating,
            |s| s.show_cw_phonetic,
            |s, on| s.show_cw_phonetic = on,
        );
        phonetic_page.add(&phonetic_group);

        let autocorrect_group = PreferencesGroup::new();
        autocorrect_group.set_title("AutoCorrect");
        let autocorrect_row = ActionRow::new();
        autocorrect_row.set_title("Manage AutoCorrect entries");
        autocorrect_row.set_subtitle("Customize phonetic word replacements");
        autocorrect_row.set_activatable(true);
        autocorrect_row.add_suffix(&Image::from_icon_name("go-next-symbolic"));
        autocorrect_group.add(&autocorrect_row);
        phonetic_page.add(&autocorrect_group);

        view_stack.add_named(&phonetic_page, Some("phonetic"));

        // 5. Fixed Layouts page
        let fixed_page = PreferencesPage::new();

        let preview_keypad_group = PreferencesGroup::new();
        preview_keypad_group.set_title("Preview & Keypad");
        add_switch(
            &preview_keypad_group,
            "Show preview window",
            None,
            &settings,
            &updating,
            |s| s.show_prev_win_fixed,
            |s, on| s.show_prev_win_fixed = on,
        );
        add_switch(
            &preview_keypad_group,
            "Number pad",
            Some("Type Bangla digits from the numeric keypad"),
            &settings,
            &updating,
            |s| s.number_pad_fixed,
            |s, on| s.number_pad_fixed = on,
        );
        fixed_page.add(&preview_keypad_group);

        let ortho_group = PreferencesGroup::new();
        ortho_group.set_title("Orthography & Kar Behavior");
        add_combo(
            &ortho_group,
            "Kar order",
            &["Modern", "Old"],
            if settings.borrow().fixed_old_kar_order {
                1
            } else {
                0
            },
            0,
            &settings,
            &updating,
            |s, index| s.fixed_old_kar_order = index == 1,
        );
        add_switch(
            &ortho_group,
            "Auto vowel form",
            None,
            &settings,
            &updating,
            |s| s.auto_vowel_form_fixed,
            |s, on| s.auto_vowel_form_fixed = on,
        );
        add_switch(
            &ortho_group,
            "Auto chandra position",
            None,
            &settings,
            &updating,
            |s| s.auto_chandra_pos_fixed,
            |s, on| s.auto_chandra_pos_fixed = on,
        );
        add_switch(
            &ortho_group,
            "Old reph",
            None,
            &settings,
            &updating,
            |s| s.old_reph,
            |s, on| s.old_reph = on,
        );
        add_switch(
            &ortho_group,
            "Traditional kar joining",
            None,
            &settings,
            &updating,
            |s| s.traditional_kar_fixed,
            |s, on| s.traditional_kar_fixed = on,
        );
        fixed_page.add(&ortho_group);

        view_stack.add_named(&fixed_page, Some("fixed"));

        // 6. System & IBus page
        let system_page = PreferencesPage::new();

        let ibus_group = PreferencesGroup::new();
        ibus_group.set_title("GNOME IBus Integration");

        let status_row = ActionRow::new();
        status_row.set_title("Integration status");
        ibus_group.add(&status_row);

        let setup_row = ActionRow::new();
        setup_row.set_title("Set up / repair");
        setup_row.set_subtitle("Write user-level IBus component and restart service");
        let setup_button = Button::with_label("Set Up");
        setup_button.set_valign(gtk::Align::Center);
        setup_row.add_suffix(&setup_button);
        ibus_group.add(&setup_row);

        let remove_row = ActionRow::new();
        remove_row.set_title("Remove integration");
        remove_row.set_subtitle("Delete managed IBus registration files from your home directory");
        let remove_button = Button::with_label("Remove");
        remove_button.add_css_class("destructive-action");
        remove_button.set_valign(gtk::Align::Center);
        remove_row.add_suffix(&remove_button);
        ibus_group.add(&remove_row);

        system_page.add(&ibus_group);

        let diag_group = PreferencesGroup::new();
        diag_group.set_title("Diagnostics");

        let data_row = ActionRow::new();
        data_row.set_title("Runtime data check");
        match crate::check_data(&shanti_paths::engine_data_dir()) {
            Ok(()) => {
                data_row.set_subtitle(
                    "Layouts, dictionary, suffix, regex, and autocorrect files present",
                );
            }
            Err(missing) => {
                data_row.set_subtitle(&format!("{} required file(s) missing", missing.len()));
            }
        }
        diag_group.add(&data_row);

        let config_row = ActionRow::new();
        config_row.set_title("Configuration file");
        config_row.set_subtitle("~/.config/Shanti/Shanti.conf");
        diag_group.add(&config_row);

        system_page.add(&diag_group);

        view_stack.add_named(&system_page, Some("system"));

        // ---- Content NavigationView & SplitView ----
        let content_toolbar = ToolbarView::new();
        let content_header = HeaderBar::new();
        content_toolbar.add_top_bar(&content_header);
        content_toolbar.set_content(Some(&view_stack));

        let root_content_page = NavigationPage::builder()
            .title("Layouts")
            .child(&content_toolbar)
            .build();

        let content_nav_view = NavigationView::new();
        content_nav_view.add(&root_content_page);

        let content_page = NavigationPage::builder()
            .title("Shanti Keyboard Settings")
            .child(&content_nav_view)
            .build();

        let split_view = NavigationSplitView::builder()
            .min_sidebar_width(220.0)
            .max_sidebar_width(260.0)
            .sidebar(&sidebar_page)
            .content(&content_page)
            .build();

        toast_overlay.set_child(Some(&split_view));
        window.set_content(Some(&toast_overlay));

        // Collapse split view on narrow windows.
        if let Ok(condition) = BreakpointCondition::parse("max-width: 600sp") {
            let breakpoint = Breakpoint::new(condition);
            breakpoint.add_setter(&split_view, "collapsed", Some(&true.to_value()));
            window.add_breakpoint(breakpoint);
        }

        // Push inline AutoCorrect page onto the content NavigationView.
        let nav_for_ac = content_nav_view.clone();
        let overlay_for_ac = toast_overlay.clone();
        autocorrect_row.connect_activated(move |_| {
            let ac_page = build_autocorrect_page(&overlay_for_ac);
            nav_for_ac.push(&ac_page);
        });

        // Wire sidebar selection.
        let stack_c = view_stack.clone();
        let root_page_c = root_content_page.clone();
        let nav_view_c = content_nav_view.clone();
        let split_c = split_view.clone();
        sidebar_list.connect_row_selected(move |_, row| {
            let Some(row) = row else { return };
            let idx = row.index();
            if idx < 0 {
                return;
            }
            let Some(&(id, title, _)) = nav_sections.get(idx as usize) else {
                return;
            };
            if nav_view_c.navigation_stack().n_items() > 1 {
                nav_view_c.pop_to_page(&root_page_c);
            }
            stack_c.set_visible_child_name(id);
            root_page_c.set_title(title);
            split_c.set_show_content(true);
        });

        // Default to the first page ("Layouts").
        if let Some(first) = sidebar_list.row_at_index(0) {
            sidebar_list.select_row(Some(&first));
        }

        let service = Rc::new(GioSystemdService::default());
        refresh_ibus_status(&service, &status_row, &setup_button, &remove_button);

        let status_row_c = status_row.clone();
        let setup_button_c = setup_button.clone();
        let remove_button_c = remove_button.clone();
        let service_c = Rc::clone(&service);
        let window_c = window.clone();
        setup_button.connect_clicked(move |_| {
            Self::do_setup(
                &window_c,
                &service_c,
                &status_row_c,
                &setup_button_c,
                &remove_button_c,
            );
        });

        let status_row_c2 = status_row.clone();
        let setup_button_c2 = setup_button.clone();
        let remove_button_c2 = remove_button.clone();
        let service_c2 = Rc::clone(&service);
        let window_c2 = window.clone();
        remove_button.connect_clicked(move |_| {
            Self::do_remove(
                &window_c2,
                &service_c2,
                &status_row_c2,
                &setup_button_c2,
                &remove_button_c2,
            );
        });

        Self {
            window,
            settings,
            updating,
            topbar_switch_row,
            topbar_size_row,
            keep_topbar_above_switch,
            stick_topbar_switch,
            hide_topbar_overview_switch,
            indicator_style_row,
            encoding_row,
            shortcut_rows,
            active_layout_group,
            layout_rows,
            preview_viewer,
            toast_overlay,
            on_layout_changed,
            service,
            status_row,
            setup_button,
            remove_button,
        }
    }

    pub fn refresh(&self) {
        *self.settings.borrow_mut() = Settings::load().unwrap_or_default();
        self.updating.set(true);
        {
            let s = self.settings.borrow();
            self.topbar_switch_row.set_active(s.top_bar_visibility);
            self.topbar_size_row
                .set_selected(topbar_size_to_index(&s.top_bar_size));
            self.keep_topbar_above_switch
                .set_active(s.keep_topbar_above);
            self.stick_topbar_switch.set_active(s.stick_topbar);
            self.hide_topbar_overview_switch
                .set_active(s.hide_topbar_from_overview);
            self.indicator_style_row
                .set_selected(indicator_style_to_index(&s.indicator_icon_style));
            self.encoding_row
                .set_selected(if s.ansi_encoding { 1 } else { 0 });
            for row in &self.shortcut_rows {
                let accel = (row.get)(&s);
                update_shortcut_widgets(
                    &row.shortcut_label,
                    &row.disabled_label,
                    &row.clear_btn,
                    accel,
                );
            }
        }
        self.updating.set(false);
        load_preview_layout(&self.preview_viewer, &self.settings.borrow());
        rebuild_layout_rows(
            &self.active_layout_group,
            &self.layout_rows,
            &self.preview_viewer,
            &self.settings,
            &self.toast_overlay,
            &self.on_layout_changed,
        );
        refresh_ibus_status(
            &self.service,
            &self.status_row,
            &self.setup_button,
            &self.remove_button,
        );
    }

    fn do_setup(
        window: &Window,
        service: &Rc<GioSystemdService>,
        status_row: &ActionRow,
        setup_button: &Button,
        remove_button: &Button,
    ) {
        let paths = match Paths::from_env() {
            Ok(p) => p,
            Err(_) => {
                status_row.set_subtitle("Failed to determine paths");
                return;
            }
        };

        let version = option_env!("SHANTI_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        match install(&paths, version, service.as_ref()) {
            Ok(()) => {
                show_status_dialog(
                    window,
                    "Shanti is registered",
                    "GNOME's IBus service has been restarted. Open Settings → Keyboard → Input Sources and select Shanti.",
                );
            }
            Err(e) => {
                show_status_dialog(
                    window,
                    "Could not set up Shanti integration",
                    &e.to_string(),
                );
            }
        }
        refresh_ibus_status(service, status_row, setup_button, remove_button);
    }

    fn do_remove(
        window: &Window,
        service: &Rc<GioSystemdService>,
        status_row: &ActionRow,
        setup_button: &Button,
        remove_button: &Button,
    ) {
        let paths = match Paths::from_env() {
            Ok(p) => p,
            Err(_) => {
                status_row.set_subtitle("Failed to determine paths");
                return;
            }
        };

        match remove(&paths, service.as_ref()) {
            Ok(()) => {
                show_status_dialog(
                    window,
                    "Shanti integration removed",
                    "The user-level IBus registration was removed and GNOME's IBus service restarted.",
                );
            }
            Err(e) => {
                show_status_dialog(
                    window,
                    "Could not remove Shanti integration",
                    &e.to_string(),
                );
            }
        }
        refresh_ibus_status(service, status_row, setup_button, remove_button);
    }

    pub fn window(&self) -> &Window {
        &self.window
    }
}

impl Default for SettingsDialog {
    fn default() -> Self {
        Self::new(Rc::new(|| {}))
    }
}
