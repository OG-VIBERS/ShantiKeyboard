use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use shanti_config::Settings;
use shanti_layout::{LayoutDesc, LayoutFile, LayoutKind};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutEntry {
    pub name: String,
    pub kind: LayoutKind,
    pub file_path: PathBuf,
}

fn scan_dir(dir: &Path, map: &mut BTreeMap<String, LayoutEntry>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json") && p.is_file())
        .collect();
    paths.sort();

    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(layout) = LayoutFile::parse(&text) else {
            continue;
        };
        let desc = layout.desc();
        if desc.name.is_empty() {
            continue;
        }
        map.insert(
            desc.name.clone(),
            LayoutEntry {
                name: desc.name.clone(),
                kind: desc.kind,
                file_path: path,
            },
        );
    }
}

/// Discover bundled and user-installed layouts, matching Qt `Layout::searchLayouts()`.
pub fn discover_layouts() -> Vec<LayoutEntry> {
    let mut map = BTreeMap::new();
    let bundled = shanti_paths::layouts_dir();
    scan_dir(&bundled, &mut map);

    let user = shanti_paths::user_data_dir().join("layouts");
    if user != bundled {
        scan_dir(&user, &mut map);
    }

    map.into_values().collect()
}

/// Resolve the active layout file path from `Settings` and discovered layouts.
pub fn resolve_active_layout_file(settings: &Settings, layouts: &[LayoutEntry]) -> Option<PathBuf> {
    if let Some(entry) = layouts.iter().find(|l| l.name == settings.layout_name) {
        return Some(entry.file_path.clone());
    }
    let configured = Path::new(&settings.layout_path);
    if configured.is_file() {
        return Some(configured.to_path_buf());
    }
    if settings.layout_path == "avro_phonetic" {
        let p = shanti_paths::layouts_dir().join("avrophonetic.json");
        if p.is_file() {
            return Some(p);
        }
    } else if settings.layout_path == "khipro" {
        let p = shanti_paths::layouts_dir().join("khipro.json");
        if p.is_file() {
            return Some(p);
        }
    }
    layouts.first().map(|l| l.file_path.clone())
}

/// Update `Settings` with the selected layout, matching Qt `Layout::setLayout()`.
pub fn apply_layout_selection(settings: &mut Settings, entry: &LayoutEntry) {
    settings.layout_name = entry.name.clone();
    settings.layout_path = match entry.kind {
        LayoutKind::Phonetic => "avro_phonetic".to_string(),
        LayoutKind::Khipro => "khipro".to_string(),
        LayoutKind::Fixed => entry.file_path.to_string_lossy().into_owned(),
    };
    let _ = settings.save();
}

/// Load the `LayoutDesc` of the currently active layout.
pub fn load_active_layout_desc(settings: &Settings) -> Option<LayoutDesc> {
    let layouts = discover_layouts();
    let path = resolve_active_layout_file(settings, &layouts)?;
    let text = std::fs::read_to_string(path).ok()?;
    let layout = LayoutFile::parse(&text).ok()?;
    Some(layout.desc().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_layout_selection_sets_expected_paths() {
        let mut settings = Settings::default();
        let phonetic = LayoutEntry {
            name: "Avro Phonetic".to_string(),
            kind: LayoutKind::Phonetic,
            file_path: PathBuf::from("/app/share/shanti-keyboard/layouts/avrophonetic.json"),
        };
        apply_layout_selection(&mut settings, &phonetic);
        assert_eq!(settings.layout_name, "Avro Phonetic");
        assert_eq!(settings.layout_path, "avro_phonetic");

        let khipro = LayoutEntry {
            name: "Khipro".to_string(),
            kind: LayoutKind::Khipro,
            file_path: PathBuf::from("/app/share/shanti-keyboard/layouts/khipro.json"),
        };
        apply_layout_selection(&mut settings, &khipro);
        assert_eq!(settings.layout_name, "Khipro");
        assert_eq!(settings.layout_path, "khipro");

        let fixed = LayoutEntry {
            name: "Probhat".to_string(),
            kind: LayoutKind::Fixed,
            file_path: PathBuf::from("/app/share/shanti-keyboard/layouts/Probhat.json"),
        };
        apply_layout_selection(&mut settings, &fixed);
        assert_eq!(settings.layout_name, "Probhat");
        assert_eq!(
            settings.layout_path,
            "/app/share/shanti-keyboard/layouts/Probhat.json"
        );
    }
}
