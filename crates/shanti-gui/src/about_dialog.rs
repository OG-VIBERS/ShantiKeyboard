use adw::prelude::*;
use adw::AboutDialog as AdwAboutDialog;

pub struct AboutDialog {
    pub dialog: AdwAboutDialog,
}

impl AboutDialog {
    pub fn new() -> Self {
        let dialog = AdwAboutDialog::builder()
            .application_name("Shanti Keyboard")
            .version(option_env!("SHANTI_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")))
            .developer_name("Muhammad Mominul Huque and contributors")
            .website("https://github.com/hasanmuammar/Shanti-Keyboard")
            .issue_url("https://github.com/hasanmuammar/Shanti-Keyboard/issues")
            .comments("Bangla input method for GNOME and IBus")
            .license_type(gtk::License::Gpl30)
            .application_icon("org.shanti.ShantiIbus")
            .build();

        dialog.add_credit_section(
            Some("Contributors"),
            &["Muhammad Mominul Huque", "Shanti Keyboard Contributors"],
        );

        Self { dialog }
    }

    pub fn present<P: IsA<gtk::Widget>>(&self, parent: Option<&P>) {
        if let Some(p) = parent {
            self.dialog.present(Some(p));
        } else {
            self.dialog.present(gtk::Widget::NONE);
        }
    }
}

impl Default for AboutDialog {
    fn default() -> Self {
        Self::new()
    }
}
