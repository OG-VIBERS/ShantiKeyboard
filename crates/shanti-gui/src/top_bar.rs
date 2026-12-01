use adw::prelude::*;
use gtk::{Box as GtkBox, Button, Window, WindowHandle};

pub struct TopBar {
    pub window: Window,
    pub icon_btn: Button,
    pub layout_btn: Button,
    pub view_btn: Button,
    pub settings_btn: Button,
    pub shutdown_btn: Button,
}

impl TopBar {
    pub fn new() -> Self {
        let window = Window::builder()
            .title("Shanti Keyboard")
            // A fixed-size bar: no resize grip and nothing for a window
            // manager to maximize.
            .resizable(false)
            .default_width(220)
            .default_height(44)
            .build();
        window.set_hide_on_close(true);

        let content = GtkBox::new(gtk::Orientation::Horizontal, 6);
        content.set_margin_top(6);
        content.set_margin_bottom(6);
        content.set_margin_start(6);
        content.set_margin_end(6);

        let icon_btn = Button::from_icon_name("org.shanti.ShantiIbus");
        icon_btn.add_css_class("pill");
        icon_btn.set_tooltip_text(Some("Menu (drag to move)"));

        let layout_btn = Button::from_icon_name("input-keyboard");
        layout_btn.add_css_class("pill");
        layout_btn.set_tooltip_text(Some("Change Layout"));

        let view_btn = Button::from_icon_name("accessories-text-editor");
        view_btn.add_css_class("pill");
        view_btn.set_tooltip_text(Some("View information about the current layout"));

        let settings_btn = Button::from_icon_name("preferences-system");
        settings_btn.add_css_class("pill");
        settings_btn.set_tooltip_text(Some("Settings"));

        let shutdown_btn = Button::from_icon_name("system-shutdown");
        shutdown_btn.add_css_class("pill");
        shutdown_btn.add_css_class("destructive-action");
        shutdown_btn.set_tooltip_text(Some("Quit"));

        content.append(&icon_btn);
        content.append(&layout_btn);
        content.append(&view_btn);
        content.append(&settings_btn);
        content.append(&shutdown_btn);

        // The bar is the window's titlebar area: a `GtkWindowHandle` gives
        // normal titlebar behaviour (drag to move, double click to maximize is
        // suppressed by `resizable(false)`) without drawing a headerbar, and
        // the window keeps the theme's client-side decorations, so it has the
        // same rounded corners, border and shadow as any other Adwaita window.
        // Clicks on the buttons still reach them, because the handle only
        // starts a move once the pointer actually drags.
        let titlebar = WindowHandle::new();
        titlebar.set_child(Some(&content));
        window.set_titlebar(Some(&titlebar));

        Self {
            window,
            icon_btn,
            layout_btn,
            view_btn,
            settings_btn,
            shutdown_btn,
        }
    }

    #[allow(dead_code)]
    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn present(&self) {
        self.window.present();
    }
}

impl Default for TopBar {
    fn default() -> Self {
        Self::new()
    }
}
