mod about_dialog;
mod about_file;
mod auto_correct_dialog;
mod keyboard;
mod layout_converter;
mod layout_manager;
mod layout_viewer;
mod platform_config;
mod settings_dialog;
mod top_bar;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use adw::prelude::*;
use adw::{AlertDialog, Application, ApplicationWindow, HeaderBar};
use gtk::{
    gio, Box as GtkBox, Button, FileDialog, FileFilter, Image, Label, Orientation, Popover,
    Separator,
};
use shanti_config::Settings;

use crate::layout_converter::{ConversionResult, LayoutConverter};

const REQUIRED_FILES: &[&str] = &[
    "layouts/avrophonetic.json",
    "data/autocorrect.json",
    "data/dictionary.json",
    "data/suffix.json",
    "data/regex.json",
];

fn print_help() {
    println!("Shanti Keyboard\n\nUsage: shanti-gui [OPTIONS]\n\nOptions:\n      --version      Print version information\n      --check-data   Check installed layout and dictionary data\n      --setup-system Register the Shanti input source with the desktop\n      --tray         Start with the top bar hidden (legacy tray start)\n  -h, --help         Print this help");
}

/// Human-readable snapshot of the typed store, kept pure so it can be tested headless.
#[allow(dead_code)]
fn settings_summary(settings: &Settings) -> String {
    format!(
        "Layout: {} ({})\nANSI encoding: {}\nTray info count: {}\nTop bar: {} at ({}, {})",
        settings.layout_name,
        settings.layout_path,
        if settings.ansi_encoding { "on" } else { "off" },
        settings.tray_info_count,
        if settings.top_bar_visibility {
            "shown"
        } else {
            "hidden"
        },
        settings.top_bar_position.0,
        settings.top_bar_position.1,
    )
}

/// Startup rule for the floating top bar, kept pure so it is testable.
///
/// `--tray` asks for a tray-only start, but this port has no StatusNotifier
/// item yet, so honour it only where a tray exists to bring the bar back
/// (see `platform_config::should_show_tray_icon`). Otherwise the bar shows,
/// matching the Qt `main.cpp` rule of falling back to the saved visibility.
fn should_show_top_bar(start_in_tray: bool, stored_visibility: bool, tray_available: bool) -> bool {
    if start_in_tray && tray_available {
        return false;
    }
    stored_visibility
}

fn check_data(root: &Path) -> Result<(), Vec<PathBuf>> {
    let mut missing = Vec::new();
    let layouts = root.join("layouts");
    if !layouts.is_dir() {
        missing.push(layouts);
    }
    for relative in REQUIRED_FILES {
        let path = root.join(relative);
        if !path.is_file() {
            missing.push(path);
        }
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(missing)
    }
}

fn show_alert(parent: &gtk::Window, heading: &str, body: &str) {
    let dialog = AlertDialog::builder().heading(heading).body(body).build();
    dialog.add_response("ok", "OK");
    dialog.set_default_response(Some("ok"));
    dialog.present(Some(parent));
}

fn load_active_layout_into_viewer(
    viewer: &Rc<RefCell<layout_viewer::LayoutViewer>>,
    window: &adw::Window,
) {
    let settings = Settings::load().unwrap_or_default();
    let layouts = layout_manager::discover_layouts();
    if let Some(path) = layout_manager::resolve_active_layout_file(&settings, &layouts) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let mut v = viewer.borrow_mut();
            v.set_layout(&text);
            if let Some(desc) = v.desc() {
                window.set_title(Some(&format!("{} :: Keyboard Layout Viewer", desc.name)));
            }
        }
    }
}

fn create_layout_viewer_window() -> (adw::Window, Rc<RefCell<layout_viewer::LayoutViewer>>) {
    let viewer = Rc::new(RefCell::new(layout_viewer::LayoutViewer::new()));

    // A header bar gives the window its title, close/minimize/maximize
    // controls and a drag handle; without it the window was a bare
    // undecorated box that could be neither moved nor dismissed.
    let header = HeaderBar::new();

    let content = GtkBox::new(Orientation::Vertical, 0);
    content.append(&header);
    content.append(viewer.borrow().content());

    let dialog = adw::Window::builder()
        .title("Keyboard Layout Viewer")
        .default_width(914)
        .default_height(400)
        .content(&content)
        .build();
    dialog.set_hide_on_close(true);

    let viewer_c = Rc::clone(&viewer);
    viewer.borrow().about_button().connect_clicked(move |_| {
        if let Some(desc) = viewer_c.borrow().desc() {
            about_file::AboutFile::new(desc);
        }
    });

    (dialog, viewer)
}

fn run_install_layout_dialog(parent: &gtk::Window) {
    let file_dialog = FileDialog::builder()
        .title("Select Keyboard Layout")
        .modal(true)
        .build();

    let all_filter = FileFilter::new();
    all_filter.set_name(Some("All Supported Layouts (*.avrolayout, *.json)"));
    all_filter.add_pattern("*.avrolayout");
    all_filter.add_pattern("*.json");

    let avro_filter = FileFilter::new();
    avro_filter.set_name(Some("Avro Keyboard 5 Keyboard Layout (*.avrolayout)"));
    avro_filter.add_pattern("*.avrolayout");

    let json_filter = FileFilter::new();
    json_filter.set_name(Some("Shanti Keyboard Layout (*.json)"));
    json_filter.add_pattern("*.json");

    let filters = gio::ListStore::new::<FileFilter>();
    filters.append(&all_filter);
    filters.append(&avro_filter);
    filters.append(&json_filter);
    file_dialog.set_filters(Some(&filters));
    file_dialog.set_default_filter(Some(&all_filter));

    let parent_c = parent.clone();
    file_dialog.open(Some(parent), gio::Cancellable::NONE, move |res| {
        let Ok(file) = res else {
            return;
        };
        let Some(path) = file.path() else {
            return;
        };
        match LayoutConverter::convert_layout_format(&path) {
            ConversionResult::Ok => {
                show_alert(&parent_c, "Shanti Keyboard", "Layout Installed Successfully");
            }
            ConversionResult::UnsupportedLayout => {
                show_alert(
                    &parent_c,
                    "Shanti Keyboard",
                    "Unsupported Layout file!\nShanti Keyboard only supports Avro Keyboard 5 and Shanti JSON layouts.",
                );
            }
            ConversionResult::OpenError => {
                show_alert(
                    &parent_c,
                    "Shanti Keyboard",
                    "An error occurred while opening the layout file!",
                );
            }
            ConversionResult::SaveError => {
                show_alert(
                    &parent_c,
                    "Shanti Keyboard",
                    "Error occurred while saving the file!",
                );
            }
        }
    });
}

fn run() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut check_data_requested = false;
    let mut show_version = false;
    let mut setup_system_requested = false;
    let mut start_in_tray = false;
    for arg in args.by_ref() {
        match arg.as_str() {
            "--version" | "-v" => show_version = true,
            "--check-data" => check_data_requested = true,
            "--setup-system" => setup_system_requested = true,
            "--tray" => start_in_tray = true,
            "--help" | "-h" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            _ => {
                eprintln!("Unknown option: {arg}\nTry --help for usage.");
                return ExitCode::from(2);
            }
        }
    }

    if show_version {
        println!(
            "Shanti Keyboard {}",
            option_env!("SHANTI_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
        );
        return ExitCode::SUCCESS;
    }

    if check_data_requested {
        let root = shanti_paths::engine_data_dir();
        return match check_data(&root) {
            Ok(()) => {
                println!("Shanti runtime data files are present.");
                ExitCode::SUCCESS
            }
            Err(missing) => {
                for path in missing {
                    eprintln!("Missing required runtime data: {}", path.display());
                }
                ExitCode::FAILURE
            }
        };
    }

    // The retired portable installer called this after registering the IBus
    // component; it must not open a window.
    if setup_system_requested {
        platform_config::setup_input_sources();
        return ExitCode::SUCCESS;
    }

    let application = Application::builder()
        .application_id("org.shanti.ShantiIbus")
        .build();
    application.connect_activate(move |application| {
        shanti_paths::ensure_migration();
        shanti_paths::ensure_user_dirs();
        let settings = Settings::load().unwrap_or_default();
        let application = application.clone();

        // Keep an invisible ApplicationWindow registered with `application` so
        // GTK's unique-instance lifecycle stays anchored while TopBar is active.
        let content = GtkBox::new(Orientation::Vertical, 0);
        content.append(&HeaderBar::new());
        let body = GtkBox::new(Orientation::Vertical, 12);
        body.set_margin_top(24);
        body.set_margin_bottom(24);
        body.set_margin_start(24);
        body.set_margin_end(24);
        let summary = Label::new(Some(&settings_summary(&settings)));
        summary.set_wrap(true);
        summary.set_xalign(0.0);
        body.append(&summary);
        content.append(&body);

        let window = ApplicationWindow::builder()
            .application(&application)
            .title("Shanti Keyboard")
            .default_width(480)
            .default_height(260)
            .content(&content)
            .build();
        window.set_hide_on_close(true);

        let (viewer_win, viewer) = create_layout_viewer_window();
        let settings_dialog: Rc<RefCell<Option<settings_dialog::SettingsDialog>>> =
            Rc::new(RefCell::new(None));

        // Floating top bar (GTK port of Qt TopBar).
        let top_bar = top_bar::TopBar::new();

        // View Layout button
        let viewer_win_c = viewer_win.clone();
        let viewer_c = Rc::clone(&viewer);
        top_bar.view_btn.connect_clicked(move |_| {
            load_active_layout_into_viewer(&viewer_c, &viewer_win_c);
            viewer_win_c.present();
        });

        // Settings button
        let settings_dialog_c = Rc::clone(&settings_dialog);
        top_bar.settings_btn.connect_clicked(move |_| {
            let mut slot = settings_dialog_c.borrow_mut();
            let dialog = slot.get_or_insert_with(|| {
                let d = settings_dialog::SettingsDialog::new();
                d.window().set_hide_on_close(true);
                d
            });
            dialog.window().present();
        });

        // Quit button
        let app_c = application.clone();
        top_bar.shutdown_btn.connect_clicked(move |_| {
            app_c.quit();
        });

        // Layout Selector popover menu (lists all layouts + "Install a layout")
        let layout_btn_c = top_bar.layout_btn.clone();
        let viewer_win_l = viewer_win.clone();
        let viewer_l = Rc::clone(&viewer);
        let top_bar_win_l = top_bar.window.clone();
        top_bar.layout_btn.connect_clicked(move |_| {
            let popover = Popover::new();
            popover.set_parent(&layout_btn_c);
            popover.set_has_arrow(true);

            let menu_box = GtkBox::new(Orientation::Vertical, 2);
            menu_box.set_margin_top(6);
            menu_box.set_margin_bottom(6);
            menu_box.set_margin_start(6);
            menu_box.set_margin_end(6);

            let current_settings = Settings::load().unwrap_or_default();
            let layouts = layout_manager::discover_layouts();

            for entry in layouts {
                let row_btn = Button::new();
                row_btn.add_css_class("flat");

                let row_box = GtkBox::new(Orientation::Horizontal, 8);
                let check = Image::from_icon_name("object-select-symbolic");
                check.set_opacity(if entry.name == current_settings.layout_name {
                    1.0
                } else {
                    0.0
                });
                let label = Label::new(Some(&entry.name));
                label.set_xalign(0.0);
                label.set_hexpand(true);
                row_box.append(&check);
                row_box.append(&label);
                row_btn.set_child(Some(&row_box));

                let popover_c = popover.clone();
                let viewer_win_i = viewer_win_l.clone();
                let viewer_i = Rc::clone(&viewer_l);
                row_btn.connect_clicked(move |_| {
                    let mut s = Settings::load().unwrap_or_default();
                    layout_manager::apply_layout_selection(&mut s, &entry);
                    if viewer_win_i.is_visible() {
                        load_active_layout_into_viewer(&viewer_i, &viewer_win_i);
                    }
                    popover_c.popdown();
                });

                menu_box.append(&row_btn);
            }

            menu_box.append(&Separator::new(Orientation::Horizontal));

            let install_btn = Button::with_label("Install a layout");
            install_btn.add_css_class("flat");
            let popover_c2 = popover.clone();
            let parent_win = top_bar_win_l.clone();
            install_btn.connect_clicked(move |_| {
                popover_c2.popdown();
                run_install_layout_dialog(&parent_win);
            });
            menu_box.append(&install_btn);

            popover.set_child(Some(&menu_box));
            popover.popup();
        });

        // Icon popover menu (About current keyboard layout / About Shanti Keyboard)
        let icon_btn_c = top_bar.icon_btn.clone();
        let top_bar_win_i = top_bar.window.clone();
        top_bar.icon_btn.connect_clicked(move |_| {
            let popover = Popover::new();
            popover.set_parent(&icon_btn_c);
            popover.set_has_arrow(true);

            let menu_box = GtkBox::new(Orientation::Vertical, 2);
            menu_box.set_margin_top(6);
            menu_box.set_margin_bottom(6);
            menu_box.set_margin_start(6);
            menu_box.set_margin_end(6);

            if platform_config::should_show_tray_icon() {
                let hide_btn = Button::with_label("Hide this TopBar");
                hide_btn.add_css_class("flat");
                let popover_c = popover.clone();
                let win_c = top_bar_win_i.clone();
                hide_btn.connect_clicked(move |_| {
                    popover_c.popdown();
                    win_c.set_visible(false);
                    // Persist the hidden state like the Qt `closeEvent` did, so
                    // the next launch starts in the tray instead of the bar.
                    let mut s = Settings::load().unwrap_or_default();
                    s.top_bar_visibility = false;
                    let _ = s.save();
                });
                menu_box.append(&hide_btn);
            }

            let about_layout_btn = Button::with_label("About current keyboard layout");
            about_layout_btn.add_css_class("flat");
            let popover_c = popover.clone();
            about_layout_btn.connect_clicked(move |_| {
                popover_c.popdown();
                let s = Settings::load().unwrap_or_default();
                if let Some(desc) = layout_manager::load_active_layout_desc(&s) {
                    about_file::AboutFile::new(&desc);
                }
            });
            menu_box.append(&about_layout_btn);

            let about_app_btn = Button::with_label("About Shanti Keyboard");
            about_app_btn.add_css_class("flat");
            let popover_c2 = popover.clone();
            let win_c2 = top_bar_win_i.clone();
            about_app_btn.connect_clicked(move |_| {
                popover_c2.popdown();
                let dialog = about_dialog::AboutDialog::new();
                dialog.present(Some(&win_c2));
            });
            menu_box.append(&about_app_btn);

            popover.set_child(Some(&menu_box));
            popover.popup();
        });

        // Honour `--tray` and the stored visibility, matching the Qt
        // `main.cpp` startup rule (`--tray` wins, else the saved flag).
        if should_show_top_bar(
            start_in_tray,
            settings.top_bar_visibility,
            platform_config::should_show_tray_icon(),
        ) {
            top_bar.present();
        } else {
            // Still register the bar so the buttons keep working once the
            // user shows it again from the (future) tray action.
            top_bar.window.set_visible(false);
        }
    });
    application.run().into()
}

fn main() -> ExitCode {
    run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_summary_shows_the_loaded_typed_model() {
        let settings = shanti_config::Settings::from_ini(
            "[layout]\nname=Probhat\npath=probhat\n\
             [settings]\nANSI=true\nTrayInfoCount=5\n\
             [window]\nvisibility\\TopBar=false\npositions\\TopBar=@Point(10 20)\n",
        );
        assert_eq!(
            settings_summary(&settings),
            "Layout: Probhat (probhat)\nANSI encoding: on\nTray info count: 5\nTop bar: hidden at (10, 20)"
        );
    }

    #[test]
    fn top_bar_startup_rule_matches_the_qt_behaviour() {
        // Saved flag decides when no tray start was requested.
        assert!(should_show_top_bar(false, true, false));
        assert!(!should_show_top_bar(false, false, false));
        // `--tray` only hides the bar where a tray can restore it.
        assert!(!should_show_top_bar(true, true, true));
        assert!(should_show_top_bar(true, true, false));
        assert!(!should_show_top_bar(true, false, false));
    }

    #[test]
    fn data_check_requires_layout_directory_and_runtime_files() {
        let root = std::env::temp_dir().join(format!("shanti-gui-data-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("layouts")).unwrap();
        for relative in REQUIRED_FILES {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "{}").unwrap();
        }
        assert_eq!(check_data(&root), Ok(()));
        std::fs::remove_file(root.join("data/regex.json")).unwrap();
        assert_eq!(check_data(&root), Err(vec![root.join("data/regex.json")]));
        std::fs::remove_dir_all(root).unwrap();
    }
}
