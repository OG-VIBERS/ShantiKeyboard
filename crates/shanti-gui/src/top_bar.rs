use std::f64::consts::TAU;
use std::sync::Once;

use adw::prelude::*;
use gtk::{gdk, Box as GtkBox, Button, CssProvider, DrawingArea, Window, WindowHandle};

const TOP_BAR_CSS: &str = "
window.shanti-top-bar {
  border-radius: 10px;
  min-width: 0;
  min-height: 0;
}
window.shanti-top-bar.shanti-top-bar-small {
  border-radius: 10px;
}
window.shanti-top-bar.shanti-top-bar-medium {
  border-radius: 12px;
}
window.shanti-top-bar.shanti-top-bar-large {
  border-radius: 14px;
}
window.shanti-top-bar .titlebar {
  min-height: 0;
  padding: 0;
  border: none;
  box-shadow: none;
  background: transparent;
}
window.shanti-top-bar button.shanti-top-bar-btn {
  min-width: 26px;
  min-height: 26px;
  padding: 0;
  border-radius: 6px;
}
window.shanti-top-bar button.shanti-top-bar-btn image {
  -gtk-icon-size: 14px;
}
window.shanti-top-bar.shanti-top-bar-small button.shanti-top-bar-btn {
  min-width: 26px;
  min-height: 26px;
  border-radius: 6px;
}
window.shanti-top-bar.shanti-top-bar-small button.shanti-top-bar-btn image {
  -gtk-icon-size: 14px;
}
window.shanti-top-bar.shanti-top-bar-medium button.shanti-top-bar-btn {
  min-width: 32px;
  min-height: 32px;
  border-radius: 7px;
}
window.shanti-top-bar.shanti-top-bar-medium button.shanti-top-bar-btn image {
  -gtk-icon-size: 16px;
}
window.shanti-top-bar.shanti-top-bar-large button.shanti-top-bar-btn {
  min-width: 38px;
  min-height: 38px;
  border-radius: 8px;
}
window.shanti-top-bar.shanti-top-bar-large button.shanti-top-bar-btn image {
  -gtk-icon-size: 18px;
}
window.shanti-top-bar button.shanti-top-bar-quit {
  color: @destructive_color;
}
window.shanti-top-bar button.shanti-top-bar-quit:hover {
  background-color: alpha(@destructive_color, 0.14);
}
window.shanti-top-bar button.shanti-top-bar-quit:active {
  background-color: alpha(@destructive_color, 0.22);
}
";

fn install_css() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        if let Some(display) = gdk::Display::default() {
            let provider = CssProvider::new();
            provider.load_from_data(TOP_BAR_CSS);
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
}

fn build_drag_grip() -> DrawingArea {
    let grip = DrawingArea::new();
    grip.set_content_width(10);
    grip.set_content_height(16);
    grip.set_valign(gtk::Align::Center);
    grip.set_margin_start(2);
    grip.set_margin_end(1);
    grip.set_cursor_from_name(Some("grab"));
    grip.set_tooltip_text(Some("Drag to move"));
    grip.set_draw_func(|area, cr, w, h| {
        let c = area.color();
        cr.set_source_rgba(
            f64::from(c.red()),
            f64::from(c.green()),
            f64::from(c.blue()),
            f64::from(c.alpha()) * 0.45,
        );
        let wf = f64::from(w);
        let hf = f64::from(h);
        let radius = 1.05 * (hf / 16.0);
        for &x in &[wf * 0.3, wf * 0.7] {
            for &y in &[hf * 0.25, hf * 0.5, hf * 0.75] {
                cr.arc(x, y, radius, 0.0, TAU);
                let _ = cr.fill();
            }
        }
    });
    grip
}

pub struct TopBar {
    pub window: Window,
    content: GtkBox,
    grip: DrawingArea,
    pub icon_btn: Button,
    pub layout_btn: Button,
    pub view_btn: Button,
    pub settings_btn: Button,
    pub shutdown_btn: Button,
}

impl TopBar {
    pub fn new() -> Self {
        install_css();

        let window = Window::builder()
            .title("Shanti Keyboard")
            // A fixed-size bar: no resize grip and nothing for a window
            // manager to maximize. Request 1×1 so GTK shrinks tightly to the
            // bar's natural size instead of falling back to 200×200.
            .resizable(false)
            .default_width(1)
            .default_height(1)
            .build();
        window.set_hide_on_close(true);
        window.add_css_class("shanti-top-bar");

        let content = GtkBox::new(gtk::Orientation::Horizontal, 1);
        content.set_margin_top(2);
        content.set_margin_bottom(2);
        content.set_margin_start(3);
        content.set_margin_end(3);
        content.set_valign(gtk::Align::Center);

        let grip = build_drag_grip();

        let icon_btn = Button::from_icon_name("org.shanti.ShantiIbus");
        icon_btn.add_css_class("flat");
        icon_btn.add_css_class("shanti-top-bar-btn");
        icon_btn.set_tooltip_text(Some("Menu (drag to move)"));

        let layout_btn = Button::from_icon_name("input-keyboard-symbolic");
        layout_btn.add_css_class("flat");
        layout_btn.add_css_class("shanti-top-bar-btn");
        layout_btn.set_tooltip_text(Some("Change Layout"));

        let view_btn = Button::from_icon_name("text-x-generic-symbolic");
        view_btn.add_css_class("flat");
        view_btn.add_css_class("shanti-top-bar-btn");
        view_btn.set_tooltip_text(Some("View information about the current layout"));

        let settings_btn = Button::from_icon_name("emblem-system-symbolic");
        settings_btn.add_css_class("flat");
        settings_btn.add_css_class("shanti-top-bar-btn");
        settings_btn.set_tooltip_text(Some("Settings"));

        let shutdown_btn = Button::from_icon_name("system-shutdown-symbolic");
        shutdown_btn.add_css_class("flat");
        shutdown_btn.add_css_class("shanti-top-bar-btn");
        shutdown_btn.add_css_class("shanti-top-bar-quit");
        shutdown_btn.set_tooltip_text(Some("Quit"));

        content.append(&grip);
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

        let bar = Self {
            window,
            content,
            grip,
            icon_btn,
            layout_btn,
            view_btn,
            settings_btn,
            shutdown_btn,
        };
        bar.apply_size("small");
        bar
    }

    pub fn apply_size(&self, size: &str) {
        let normalized = match size {
            "medium" | "large" => size,
            _ => "small",
        };
        for cls in [
            "shanti-top-bar-small",
            "shanti-top-bar-medium",
            "shanti-top-bar-large",
        ] {
            self.window.remove_css_class(cls);
        }
        self.window
            .add_css_class(&format!("shanti-top-bar-{normalized}"));

        let (v_margin, h_margin, spacing, grip_w, grip_h, grip_start, grip_end) = match normalized {
            "medium" => (3, 4, 2, 12, 20, 3, 1),
            "large" => (4, 6, 3, 14, 24, 4, 2),
            _ => (2, 3, 1, 10, 16, 2, 1),
        };
        self.content.set_margin_top(v_margin);
        self.content.set_margin_bottom(v_margin);
        self.content.set_margin_start(h_margin);
        self.content.set_margin_end(h_margin);
        self.content.set_spacing(spacing);

        self.grip.set_content_width(grip_w);
        self.grip.set_content_height(grip_h);
        self.grip.set_margin_start(grip_start);
        self.grip.set_margin_end(grip_end);
        self.grip.queue_draw();
        self.content.queue_resize();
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
