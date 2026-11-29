use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gdk;
use gtk::{Box as GtkBox, Button, GestureDrag, Window};

/// Pointer travel, in pixels, before a press on the bar turns into a move.
const DRAG_THRESHOLD: f64 = 8.0;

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
            .decorated(false) // frameless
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

        window.set_child(Some(&content));

        // Frameless windows have no titlebar to grab, so a drag anywhere on
        // the bar asks the compositor to move it — the GTK4 equivalent of the
        // Qt TopBar's manual drag handling. The move starts only after the
        // pointer has travelled far enough to be a drag rather than a click:
        // grabbing on press would steal the release from the buttons, which is
        // why every action used to need a second click.
        let drag = GestureDrag::new();
        let window_c = window.clone();
        let moved = Rc::new(Cell::new(false));
        drag.connect_drag_begin({
            let moved = Rc::clone(&moved);
            move |_, _x, _y| moved.set(false)
        });
        drag.connect_drag_update({
            let window_c = window_c.clone();
            let moved = Rc::clone(&moved);
            move |gesture, offset_x, offset_y| {
                if moved.get()
                    || (offset_x.abs() < DRAG_THRESHOLD && offset_y.abs() < DRAG_THRESHOLD)
                {
                    return;
                }
                moved.set(true);

                let (Some(device), Some(surface)) =
                    (gesture.current_event_device(), window_c.surface())
                else {
                    return;
                };
                let Some(toplevel) = surface.downcast_ref::<gdk::Toplevel>() else {
                    return;
                };
                let time = gesture
                    .current_event()
                    .map(|event| event.time())
                    .unwrap_or_default();
                // `begin_move` expects the point where the drag started.
                let (x, y) = gesture.start_point().unwrap_or((0.0, 0.0));
                toplevel.begin_move(&device, gesture.current_button() as i32, x, y, time);
            }
        });
        drag.connect_drag_end({
            let moved = Rc::clone(&moved);
            move |_, _x, _y| moved.set(false)
        });
        window.add_controller(drag);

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
