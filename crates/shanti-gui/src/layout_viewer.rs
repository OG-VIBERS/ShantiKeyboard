use std::rc::Rc;

use adw::prelude::*;
use adw::ViewStack;
use gtk::gdk_pixbuf::prelude::PixbufLoaderExt;
use gtk::{gdk_pixbuf::PixbufLoader, Box as GtkBox, Button, Label, Orientation, Picture};

use crate::keyboard::{KeyboardWidget, Mode};
use shanti_layout::{decode_image, LayoutFile, LayoutKind};

#[derive(Clone)]
pub struct LayoutViewer {
    content: GtkBox,
    header_box: GtkBox,
    stack: ViewStack,
    keyboard_widget: Rc<KeyboardWidget>,
    image_box: GtkBox,
    normal_button: Button,
    altgr_button: Button,
    about_button: Button,
    current_desc: Option<shanti_layout::LayoutDesc>,
}

impl LayoutViewer {
    pub fn new() -> Self {
        let stack = ViewStack::new();
        stack.set_vexpand(true);
        stack.set_hexpand(true);

        let keyboard_widget = Rc::new(KeyboardWidget::new());
        stack.add_titled(keyboard_widget.widget(), Some("keyboard"), "Keyboard");

        let image_box = GtkBox::new(Orientation::Vertical, 0);
        image_box.set_vexpand(true);
        image_box.set_hexpand(true);
        stack.add_titled(&image_box, Some("image"), "Image");

        let header_box = GtkBox::new(Orientation::Horizontal, 6);
        header_box.set_hexpand(true);
        header_box.set_margin_top(6);
        header_box.set_margin_start(12);
        header_box.set_margin_end(12);
        header_box.set_margin_bottom(6);

        // Segmented buttons for Normal / AltGr view
        let segment_box = GtkBox::new(Orientation::Horizontal, 0);
        segment_box.add_css_class("linked");
        segment_box.set_hexpand(true);
        segment_box.set_halign(gtk::Align::Center);

        let normal_button = Button::with_label("Normal View");
        normal_button.set_sensitive(false);

        let altgr_button = Button::with_label("AltGr View");
        altgr_button.set_sensitive(false);

        segment_box.append(&normal_button);
        segment_box.append(&altgr_button);

        let about_button = Button::from_icon_name("dialog-information-symbolic");
        about_button.set_tooltip_text(Some("About this Layout"));
        about_button.add_css_class("flat");
        about_button.set_halign(gtk::Align::End);
        about_button.set_sensitive(false);

        header_box.append(&segment_box);
        header_box.append(&about_button);

        // Layer switching is internal to the viewer, like the Qt header bar's
        // exclusive view buttons.
        let keyboard_c = Rc::clone(&keyboard_widget);
        let normal_c = normal_button.clone();
        let altgr_c = altgr_button.clone();
        normal_button.connect_clicked(move |_| {
            keyboard_c.set_mode(Mode::Normal);
            normal_c.add_css_class("suggested-action");
            altgr_c.remove_css_class("suggested-action");
        });

        let keyboard_c2 = Rc::clone(&keyboard_widget);
        let normal_c2 = normal_button.clone();
        let altgr_c2 = altgr_button.clone();
        altgr_button.connect_clicked(move |_| {
            keyboard_c2.set_mode(Mode::AltGr);
            altgr_c2.add_css_class("suggested-action");
            normal_c2.remove_css_class("suggested-action");
        });

        stack.set_hhomogeneous(false);
        stack.set_vhomogeneous(false);

        let content = GtkBox::new(Orientation::Vertical, 0);
        content.append(&header_box);
        content.append(&stack);

        Self {
            content,
            header_box,
            stack,
            keyboard_widget,
            image_box,
            normal_button,
            altgr_button,
            about_button,
            current_desc: None,
        }
    }

    /// Header + stack, ready to drop into a dialog.
    pub fn content(&self) -> &GtkBox {
        &self.content
    }

    pub fn about_button(&self) -> &Button {
        &self.about_button
    }

    pub fn set_layout(&mut self, layout_text: &str) {
        let layout = match LayoutFile::parse(layout_text) {
            Ok(layout) => layout,
            Err(_) => return,
        };

        self.current_desc = Some(layout.desc().clone());

        match layout.desc().kind {
            LayoutKind::Fixed => {
                let keymap = layout.keymap();
                self.keyboard_widget.set_keymap(keymap);
                self.stack.set_visible_child_name("keyboard");
                self.normal_button.set_visible(true);
                self.normal_button.set_sensitive(true);
                let has_altgr = self.keyboard_widget.has_altgr();
                self.altgr_button.set_visible(has_altgr);
                self.altgr_button.set_sensitive(has_altgr);
                self.about_button.set_sensitive(true);
                self.header_box.set_visible(true);
                self.keyboard_widget.set_mode(Mode::Normal);
                self.normal_button.add_css_class("suggested-action");
                self.altgr_button.remove_css_class("suggested-action");
            }
            LayoutKind::Phonetic | LayoutKind::Khipro | LayoutKind::Kyo => {
                self.stack.set_visible_child_name("image");
                self.normal_button.set_sensitive(false);
                self.altgr_button.set_sensitive(false);
                self.about_button.set_sensitive(true);
                // Phonetic layouts only have a single instructional view: hide the layer buttons,
                // keep the about button accessible.
                self.normal_button.set_visible(false);
                self.altgr_button.set_visible(false);
                self.header_box.set_visible(true);
                if layout.desc().kind == LayoutKind::Kyo && layout.desc().image.is_empty() {
                    self.render_kyo_reference(layout_text);
                } else {
                    self.render_image(layout.desc().image.clone());
                }
            }
        }
    }

    fn render_kyo_reference(&self, layout_text: &str) {
        if let Some(child) = self.image_box.first_child() {
            self.image_box.remove(&child);
        }

        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_hexpand(true);
        scrolled.set_vexpand(true);

        let container = GtkBox::new(Orientation::Vertical, 8);
        container.set_margin_top(12);
        container.set_margin_bottom(12);
        container.set_margin_start(16);
        container.set_margin_end(16);

        let title = Label::new(Some("Kyo (Arabic) Phonetic Rules"));
        title.add_css_class("title-4");
        title.set_xalign(0.0);
        container.append(&title);

        let subtitle = Label::new(Some(
            "Type Latin letters, digraphs, uppercase emphatics, or Arabizi digits.",
        ));
        subtitle.add_css_class("dim-label");
        subtitle.set_xalign(0.0);
        subtitle.set_wrap(true);
        container.append(&subtitle);

        let grid = gtk::Grid::new();
        grid.set_column_spacing(16);
        grid.set_row_spacing(4);
        grid.set_margin_top(6);

        let patterns: Vec<(String, String)> =
            serde_json::from_str::<serde_json::Value>(layout_text)
                .ok()
                .and_then(|v| v.get("layout")?.get("patterns")?.as_array().cloned())
                .map(|arr| {
                    arr.into_iter()
                        .filter_map(|item| {
                            let find = item.get("find")?.as_str()?.to_string();
                            let rep = item.get("replace")?.as_str()?.to_string();
                            Some((find, rep))
                        })
                        .collect()
                })
                .unwrap_or_default();

        let cols = 4;
        for (idx, (find, rep)) in patterns.iter().enumerate() {
            let col = (idx % cols) as i32;
            let row = (idx / cols) as i32;
            let text = format!("{find}  ->  {rep}");
            let lbl = Label::new(Some(&text));
            lbl.set_xalign(0.0);
            lbl.set_selectable(false);
            grid.attach(&lbl, col, row, 1, 1);
        }

        container.append(&grid);
        scrolled.set_child(Some(&container));
        self.image_box.append(&scrolled);
    }

    fn render_image(&self, image_b64: String) {
        if let Some(child) = self.image_box.first_child() {
            self.image_box.remove(&child);
        }

        if image_b64.is_empty() {
            self.image_box.append(&placeholder("No image to display!"));
            return;
        }

        let decoded = decode_image(&image_b64);
        if decoded.is_empty() {
            self.image_box
                .append(&placeholder("Failed to decode image"));
            return;
        }

        let loader = PixbufLoader::new();
        if loader.write(&decoded).is_err() {
            self.image_box
                .append(&placeholder("Failed to decode image"));
            return;
        }
        loader.close().ok();
        let Some(pixbuf) = loader.pixbuf() else {
            self.image_box
                .append(&placeholder("Failed to decode image"));
            return;
        };

        let picture = Picture::for_pixbuf(&pixbuf);
        picture.set_can_shrink(true);
        picture.set_hexpand(true);
        picture.set_vexpand(true);
        self.image_box.append(&picture);
    }

    pub fn desc(&self) -> Option<&shanti_layout::LayoutDesc> {
        self.current_desc.as_ref()
    }
}

fn placeholder(text: &str) -> Label {
    let label = Label::new(Some(text));
    label.set_vexpand(true);
    label.set_hexpand(true);
    label.set_halign(gtk::Align::Center);
    label.set_valign(gtk::Align::Center);
    label
}

impl Default for LayoutViewer {
    fn default() -> Self {
        Self::new()
    }
}
