/*
 *  Typed settings model — Phase 3 port of src/shared/Settings.
 *
 *  Expectations are hand-derived from src/shared/Settings.cpp defaults and
 *  the real-Qt fixture, never from the code under test.
 */

use shanti_config::Settings;

const FIXTURE: &str = include_str!("fixtures/keyboard.conf");

#[test]
fn typed_model_reads_every_qt_written_setting() {
    let s = Settings::from_ini(FIXTURE);

    assert_eq!(s.layout_name, "Avro Phonetic");
    assert_eq!(s.layout_path, "avro_phonetic");
    assert!(!s.enter_key_closes_prev_win);
    assert!(s.show_prev_win_fixed);
    assert!(!s.auto_vowel_form_fixed);
    assert!(s.auto_chandra_pos_fixed);
    assert!(s.traditional_kar_fixed);
    assert!(s.number_pad_fixed);
    assert!(!s.old_reph);
    assert!(s.candidate_win_horizontal);
    assert!(!s.show_cw_phonetic);
    assert!(s.suggestion_include_english);
    assert!(s.fixed_old_kar_order);
    assert!(!s.ansi_encoding);
    assert!(s.smart_quoting);
    assert!(s.previous_user_data_remains);
    assert_eq!(s.tray_info_count, 3);
    assert_eq!(s.top_bar_position, (120, 240));
    assert_eq!(s.layout_viewer_position, (50, 60));
    assert!(s.top_bar_visibility);
}

#[test]
fn serialized_settings_match_qt_fixture_byte_for_byte() {
    // The writer must emit the exact shape Qt 5.15 produced (section order,
    // '\' folded keys, bare bools/uints/strings, @Point(x y), trailing \n),
    // with [appearance], [layout] disabled, [shortcuts], and the new [window]
    // keys inserted in QSettings alphabetical order.
    let expected = format!(
        "[appearance]\n\
         IndicatorIconStyle=color\n\
         \n\
         {}",
        FIXTURE
            .replace(
                "[layout]\n",
                "[layout]\ndisabled=Kyo (Arabic)|Arabic Standard\n",
            )
            .replace(
                "[window]\n",
                "[shortcuts]\n\
                 CycleLayout=<Super><Alt>l\n\
                 ToggleEncoding=<Super><Alt>u\n\
                 ToggleTopBar=<Super><Alt>t\n\
                 \n\
                 [window]\n\
                 HideTopBarFromOverview=true\n\
                 KeepTopBarAbove=true\n\
                 StickTopBar=true\n",
            )
            .replace(
                "positions\\TopBar=@Point(120 240)\n",
                "positions\\TopBar=@Point(120 240)\nsize\\TopBar=small\n",
            )
    );
    assert_eq!(Settings::from_ini(FIXTURE).to_ini(), expected);
}

#[test]
fn edited_settings_survive_ini_round_trip() {
    let mut s = Settings::from_ini(FIXTURE);
    s.layout_name = "Probhat".to_string();
    s.layout_path = "probhat".to_string();
    s.ansi_encoding = true;
    s.tray_info_count = 7;
    s.top_bar_position = (-10, 200);

    assert_eq!(Settings::from_ini(&s.to_ini()), s);
}

#[test]
fn load_missing_file_returns_settings_cpp_defaults() {
    let path =
        std::env::temp_dir().join(format!("shanti-config-missing-{}.conf", std::process::id()));
    let _ = std::fs::remove_file(&path);
    assert_eq!(Settings::load_from(&path).unwrap(), Settings::default());
}

#[test]
fn load_and_save_round_trip_on_disk() {
    let root = std::env::temp_dir().join(format!("shanti-config-disk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let original = root.join("original.conf");
    let saved = root.join("saved.conf");

    std::fs::write(&original, FIXTURE).unwrap();
    let mut settings = Settings::load_from(&original).unwrap();
    settings.layout_name = "Munir Optima".to_string();
    settings.smart_quoting = false;
    settings.save_to(&saved).unwrap();

    assert_eq!(std::fs::read_to_string(&saved).unwrap(), settings.to_ini());
    assert_eq!(Settings::load_from(&saved).unwrap(), settings);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn migrated_legacy_store_is_read_by_the_typed_model() {
    // The legacy store has the same INI shape, pre-rebrand. After the
    // one-time migration, the typed model must see its values unchanged.
    let root = std::env::temp_dir().join(format!("shanti-config-migration-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let legacy = root.join("OpenBangla").join("Keyboard.conf");
    let active = root.join("Shanti").join("Shanti.conf");
    let legacy_text = FIXTURE
        .replace("name=Avro Phonetic", "name=Legacy Probhat")
        .replace("ANSI=false", "ANSI=true");
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    std::fs::write(&legacy, &legacy_text).unwrap();

    assert!(shanti_paths::migrate_settings_file(&legacy, &active).unwrap());
    let s = Settings::load_from(&active).unwrap();
    assert_eq!(s.layout_name, "Legacy Probhat");
    assert!(s.ansi_encoding);
    assert_eq!(s.top_bar_position, (120, 240));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn typed_defaults_match_settings_cpp_when_store_is_empty() {
    let s = Settings::from_ini("");

    assert_eq!(s.layout_name, "Avro Phonetic");
    assert_eq!(s.layout_path, "avro_phonetic");
    assert!(!s.enter_key_closes_prev_win);
    assert!(s.show_prev_win_fixed);
    assert!(s.auto_vowel_form_fixed);
    assert!(s.auto_chandra_pos_fixed);
    assert!(!s.traditional_kar_fixed);
    assert!(s.number_pad_fixed);
    assert!(s.old_reph);
    assert!(s.candidate_win_horizontal);
    assert!(s.show_cw_phonetic);
    assert!(s.suggestion_include_english);
    assert!(!s.fixed_old_kar_order);
    assert!(!s.ansi_encoding);
    assert!(s.smart_quoting);
    assert!(s.previous_user_data_remains);
    assert_eq!(s.tray_info_count, 0);
    assert_eq!(s.top_bar_position, (0, 0));
    assert_eq!(s.layout_viewer_position, (0, 0));
    assert!(s.top_bar_visibility);
    assert_eq!(s.top_bar_size, "small");
    assert_eq!(s.indicator_icon_style, "color");
    assert!(s.keep_topbar_above);
    assert!(s.stick_topbar);
    assert!(s.hide_topbar_from_overview);
    assert_eq!(
        s.disabled_layouts,
        vec!["Kyo (Arabic)".to_string(), "Arabic Standard".to_string()]
    );
}

#[test]
fn ini_serialization_strips_newlines_and_nuls_from_layout_fields() {
    let s = Settings {
        layout_name: "Avro Phonetic\nANSI=true\r\n[evil]\0".to_string(),
        layout_path: "/tmp/avro\npath=hijack".to_string(),
        ..Default::default()
    };
    let ini = s.to_ini();
    assert!(!ini.lines().any(|l| l.trim() == "[evil]"));
    assert!(!ini.lines().any(|l| l.trim() == "ANSI=true"));
    let parsed = Settings::from_ini(&ini);
    assert!(!parsed.ansi_encoding);
    assert!(!parsed.layout_name.contains('\n'));
    assert!(!parsed.layout_name.contains('\r'));
    assert!(!parsed.layout_name.contains('\0'));
    assert!(!parsed.layout_path.contains('\n'));
}

#[test]
fn avro_layout_names_and_paths_round_trip_verbatim() {
    let s = Settings {
        layout_name: "Avro Easy (বাংলা)".to_string(),
        layout_path: "/home/user/.local/share/shanti-keyboard/layouts/Avro_Easy.json".to_string(),
        ..Default::default()
    };
    assert_eq!(Settings::from_ini(&s.to_ini()), s);
}

#[test]
fn save_to_leaves_no_temp_files() {
    let root = std::env::temp_dir().join(format!("shanti-config-atomic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let saved = root.join("Shanti.conf");

    Settings::default().save_to(&saved).unwrap();
    let entries: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0], "Shanti.conf");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn shortcuts_defaults_custom_and_explicit_empty_round_trip() {
    // Missing section / keys yield defaults.
    let defaults = Settings::from_ini("");
    assert_eq!(defaults.shortcut_cycle_layout, "<Super><Alt>l");
    assert_eq!(defaults.shortcut_toggle_encoding, "<Super><Alt>u");
    assert_eq!(defaults.shortcut_toggle_topbar, "<Super><Alt>t");

    // Partial [shortcuts] section: present key overrides, missing key keeps default.
    let partial = Settings::from_ini("[shortcuts]\nCycleLayout=<Control><Alt>k\n");
    assert_eq!(partial.shortcut_cycle_layout, "<Control><Alt>k");
    assert_eq!(partial.shortcut_toggle_encoding, "<Super><Alt>u");
    assert_eq!(partial.shortcut_toggle_topbar, "<Super><Alt>t");

    // Explicit empty values stay empty (disabled) rather than reverting to defaults.
    let cleared_ini = "[shortcuts]\nCycleLayout=\nToggleEncoding=\nToggleTopBar=<Shift><Super>b\n";
    let cleared = Settings::from_ini(cleared_ini);
    assert_eq!(cleared.shortcut_cycle_layout, "");
    assert_eq!(cleared.shortcut_toggle_encoding, "");
    assert_eq!(cleared.shortcut_toggle_topbar, "<Shift><Super>b");

    // Round-trip preserves custom and explicit empty values.
    let round_tripped = Settings::from_ini(&cleared.to_ini());
    assert_eq!(round_tripped, cleared);
    assert_eq!(round_tripped.shortcut_cycle_layout, "");
    assert_eq!(round_tripped.shortcut_toggle_encoding, "");
    assert_eq!(round_tripped.shortcut_toggle_topbar, "<Shift><Super>b");
}

#[test]
fn appearance_window_and_disabled_layouts_round_trip() {
    let custom = Settings {
        top_bar_size: "large".to_string(),
        indicator_icon_style: "glyph".to_string(),
        keep_topbar_above: false,
        stick_topbar: false,
        hide_topbar_from_overview: false,
        disabled_layouts: vec![
            "Probhat".to_string(),
            "Borno".to_string(),
            "UniBijoy".to_string(),
        ],
        ..Default::default()
    };

    let ini = custom.to_ini();
    assert!(ini.contains("[appearance]\nIndicatorIconStyle=glyph\n"));
    assert!(ini.contains("disabled=Probhat|Borno|UniBijoy\n"));
    assert!(ini.contains("HideTopBarFromOverview=false\n"));
    assert!(ini.contains("KeepTopBarAbove=false\n"));
    assert!(ini.contains("StickTopBar=false\n"));
    assert!(ini.contains("size\\TopBar=large\n"));

    assert_eq!(Settings::from_ini(&ini), custom);

    // Extra separators / whitespace and control characters are handled cleanly.
    let messy = Settings::from_ini(
        "[layout]\ndisabled= Probhat | | Borno | \n\
         [appearance]\nIndicatorIconStyle=symbolic\n\
         [window]\nsize\\TopBar=medium\n",
    );
    assert_eq!(messy.disabled_layouts, vec!["Probhat", "Borno"]);
    assert_eq!(messy.indicator_icon_style, "symbolic");
    assert_eq!(messy.top_bar_size, "medium");

    // Explicit empty disabled= enables all layouts (including Arabic ones).
    let all_enabled = Settings::from_ini("[layout]\ndisabled=\n");
    assert!(all_enabled.disabled_layouts.is_empty());

    let injected = Settings {
        top_bar_size: "medium\n[evil]".to_string(),
        indicator_icon_style: "symbolic\r\0".to_string(),
        disabled_layouts: vec!["Probhat\nANSI=true".to_string()],
        ..Default::default()
    };
    let clean_ini = injected.to_ini();
    assert!(!clean_ini.lines().any(|l| l.trim() == "[evil]"));
    assert!(!clean_ini.lines().any(|l| l.trim() == "ANSI=true"));
}
