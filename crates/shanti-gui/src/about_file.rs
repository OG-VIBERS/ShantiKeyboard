use adw::prelude::*;
use adw::{ActionRow, PreferencesGroup, PreferencesPage, Window};
use gtk::{Align, Box as GtkBox, Button, HeaderBar, Label, Orientation, ScrolledWindow};

use shanti_layout::LayoutDesc;

pub struct AboutFile {
    #[allow(dead_code)]
    pub window: Window,
}

impl AboutFile {
    pub fn new(desc: &LayoutDesc) -> Self {
        let content = GtkBox::new(Orientation::Vertical, 0);

        let header = HeaderBar::new();
        header.set_show_title_buttons(true);
        content.append(&header);

        let page = PreferencesPage::new();
        page.set_vexpand(true);
        page.set_hexpand(true);

        let group = PreferencesGroup::new();
        group.set_title("Layout Details");
        group.set_description(Some("Information about the selected keyboard layout"));

        let name_row = ActionRow::new();
        name_row.set_title("Name");
        name_row.set_subtitle(&desc.name);
        group.add(&name_row);

        let ver_row = ActionRow::new();
        ver_row.set_title("Version");
        ver_row.set_subtitle(&desc.ver);
        group.add(&ver_row);

        if !desc.dev_name.is_empty() {
            let dev_row = ActionRow::new();
            dev_row.set_title("Developer");
            dev_row.set_subtitle(&desc.dev_name);
            group.add(&dev_row);
        }

        page.add(&group);

        if !desc.dev_comment.is_empty() {
            let comment_group = PreferencesGroup::new();
            comment_group.set_title("Developer's Comment");

            let comment_label = Label::new(Some(&desc.dev_comment));
            comment_label.set_wrap(true);
            comment_label.set_xalign(0.0);
            comment_label.set_margin_top(8);
            comment_label.set_margin_bottom(8);
            comment_label.set_margin_start(12);
            comment_label.set_margin_end(12);
            comment_group.add(&comment_label);

            page.add(&comment_group);
        }

        let scrolled = ScrolledWindow::new();
        scrolled.set_vexpand(true);
        scrolled.set_hexpand(true);
        scrolled.set_child(Some(&page));
        content.append(&scrolled);

        let bottom_bar = GtkBox::new(Orientation::Horizontal, 8);
        bottom_bar.set_margin_top(12);
        bottom_bar.set_margin_bottom(12);
        bottom_bar.set_margin_start(16);
        bottom_bar.set_margin_end(16);
        bottom_bar.set_halign(Align::End);

        let ok_btn = Button::with_label("Close");
        ok_btn.add_css_class("suggested-action");
        bottom_bar.append(&ok_btn);
        content.append(&bottom_bar);

        let window = Window::builder()
            .title(format!("About {}", desc.name))
            .modal(true)
            .default_width(440)
            .default_height(400)
            .content(&content)
            .build();

        let window_weak = window.downgrade();
        ok_btn.connect_clicked(move |_| {
            if let Some(window) = window_weak.upgrade() {
                window.close();
            }
        });

        window.present();

        Self { window }
    }
}
