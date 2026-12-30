use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use shanti_config::Settings;
use shanti_layout::{LayoutDesc, LayoutFile, LayoutKind};

/// Upper bound on layout JSON file size read during discovery (16 MiB).
const MAX_LAYOUT_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutEntry {
    pub name: String,
    pub kind: LayoutKind,
    pub file_path: PathBuf,
}

struct CachedLayouts {
    bundled_dir: PathBuf,
    bundled_mtime: Option<SystemTime>,
    user_dir: PathBuf,
    user_mtime: Option<SystemTime>,
    entries: Vec<LayoutEntry>,
}

static LAYOUT_CACHE: Mutex<Option<CachedLayouts>> = Mutex::new(None);

fn dir_mtime(dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(dir).ok()?.modified().ok()
}

/// Clear the cached layout discovery list (called after installing a layout).
pub fn invalidate_cache() {
    if let Ok(mut guard) = LAYOUT_CACHE.lock() {
        *guard = None;
    }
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
        if std::fs::metadata(&path)
            .map(|m| m.len() > MAX_LAYOUT_FILE_BYTES)
            .unwrap_or(true)
        {
            continue;
        }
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
/// Results are cached by `(bundled_dir_mtime, user_dir_mtime)` so opening the
/// top-bar layout popover does not re-read and parse large layout JSONs on
/// every click.
pub fn discover_layouts() -> Vec<LayoutEntry> {
    let bundled = shanti_paths::layouts_dir();
    let user = shanti_paths::user_data_dir().join("layouts");
    let bundled_mtime = dir_mtime(&bundled);
    let user_mtime = dir_mtime(&user);

    if let Ok(guard) = LAYOUT_CACHE.lock() {
        if let Some(cached) = guard.as_ref() {
            if cached.bundled_dir == bundled
                && cached.bundled_mtime == bundled_mtime
                && cached.user_dir == user
                && cached.user_mtime == user_mtime
            {
                return cached.entries.clone();
            }
        }
    }

    let mut map = BTreeMap::new();
    scan_dir(&bundled, &mut map);

    if user != bundled {
        scan_dir(&user, &mut map);
    }

    let entries: Vec<LayoutEntry> = map.into_values().collect();
    if let Ok(mut guard) = LAYOUT_CACHE.lock() {
        *guard = Some(CachedLayouts {
            bundled_dir: bundled,
            bundled_mtime,
            user_dir: user,
            user_mtime,
            entries: entries.clone(),
        });
    }
    entries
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
    } else if settings.layout_path == "kyo" {
        let p = shanti_paths::layouts_dir().join("kyo.json");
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
        LayoutKind::Kyo => "kyo".to_string(),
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

        let kyo = LayoutEntry {
            name: "Kyo (Arabic)".to_string(),
            kind: LayoutKind::Kyo,
            file_path: PathBuf::from("/app/share/shanti-keyboard/layouts/kyo.json"),
        };
        apply_layout_selection(&mut settings, &kyo);
        assert_eq!(settings.layout_name, "Kyo (Arabic)");
        assert_eq!(settings.layout_path, "kyo");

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
