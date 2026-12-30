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
            .website("https://github.com/OG-VIBERS/ShantiKeyboard")
            .issue_url("https://github.com/OG-VIBERS/ShantiKeyboard/issues")
            .comments("Bangla and Arabic input method for GNOME and IBus")
            .license_type(gtk::License::Gpl30)
            .application_icon("org.shanti.ShantiIbus")
            .build();

        dialog.add_credit_section(
            Some("Contributors"),
            &["Muhammad Mominul Huque", "Shanti Keyboard Contributors"],
        );
        dialog.add_credit_section(
            Some("Upstream Projects"),
            &[
                "ShantiMobile https://github.com/OG-VIBERS/ShantiMobile",
                "OpenBangla Keyboard https://github.com/OpenBangla/OpenBangla-Keyboard",
                "riti https://github.com/OpenBangla/riti",
                "okkhor https://github.com/OpenBangla/okkhor",
                "Avro Keyboard (OmicronLab) https://www.omicronlab.com/avro-keyboard.html",
            ],
        );
        dialog.add_credit_section(
            Some("Layouts, Dictionaries & Fonts"),
            &[
                "Abdullah Al Mahmud — Kyo Arabic Phonetic https://www.facebook.com/almahmud1234",
                "PC Arabic 101 Standard / ShantiMobile — Arabic Standard",
                "HermitDave FrequencyWords (en_50k, ar_50k) https://github.com/hermitdave/FrequencyWords",
                "OpenBangla / riti contributors — Bangla dictionary, regex & suffix",
                "Kalpurush Font Authors (SIL OFL)",
            ],
        );
        dialog.add_credit_section(
            Some("Libraries & Toolkits"),
            &[
                "GTK4 & libadwaita (gtk4-rs, libadwaita-rs)",
                "IBus & libxkbcommon",
                "serde, serde_json & zstd",
            ],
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
