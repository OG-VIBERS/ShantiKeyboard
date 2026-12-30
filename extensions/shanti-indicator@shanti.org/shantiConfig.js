import GLib from 'gi://GLib';
import Gio from 'gi://Gio';

const MAX_LAYOUT_FILE_BYTES = 16 * 1024 * 1024;
const FLATPAK_SANDBOX_LAYOUTS_DIR = '/app/share/shanti-keyboard/layouts';
const VALID_ICON_STYLES = new Set(['color', 'symbolic', 'glyph']);
const TEXT_DECODER = new TextDecoder('utf-8');
const TEXT_ENCODER = new TextEncoder();

let tempCounter = 0;

export const DEFAULT_CONFIG = Object.freeze({
    layoutName: 'Avro Phonetic',
    layoutPath: 'avro_phonetic',
    disabledLayouts: Object.freeze([]),
    ansiEncoding: false,
    topBarVisibility: true,
    indicatorIconStyle: 'color',
    keepTopBarAbove: true,
    stickTopBar: true,
    hideTopBarFromOverview: true,
    shortcutCycleLayout: '<Super><Alt>l',
    shortcutToggleEncoding: '<Super><Alt>u',
    shortcutToggleTopBar: '<Super><Alt>t',
});

export const FALLBACK_LAYOUTS = Object.freeze([
    { name: 'Avro Phonetic', path: 'avro_phonetic' },
    { name: 'Probhat', path: 'Probhat.json' },
    { name: 'National (Jatiya)', path: 'National_Jatiya.json' },
    { name: 'UniBijoy', path: 'UniBijoy.json' },
    { name: 'Borno', path: 'Borno.json' },
    { name: 'Avro Easy', path: 'Avro_Easy.json' },
    { name: 'Munir Optima', path: 'Munir_Optima.json' },
    { name: 'Khipro', path: 'khipro.json' },
]);

/**
 * Strip control characters (`\r`, `\n`, `\0`) that would inject extra INI
 * keys or sections, matching crates/shanti-config/src/model.rs.
 *
 * @param {string} value
 * @returns {string}
 */
export function sanitizeIniValue(value) {
    return String(value).replace(/[\r\n\0]/g, '');
}

/**
 * Resolve the active Shanti.conf path under $XDG_CONFIG_HOME/Shanti/Shanti.conf
 * (defaulting to ~/.config/Shanti/Shanti.conf), which Flatpak bind-mounts
 * into the sandbox.
 *
 * @returns {string}
 */
export function resolveConfigFile() {
    const homeDir = GLib.get_home_dir();
    const envXdg = GLib.getenv('XDG_CONFIG_HOME');
    const xdgConfig =
        envXdg && GLib.path_is_absolute(envXdg)
            ? envXdg
            : GLib.get_user_config_dir() ||
              GLib.build_filenamev([homeDir, '.config']);
    return GLib.build_filenamev([xdgConfig, 'Shanti', 'Shanti.conf']);
}

function parseBool(raw, fallback) {
    if (raw === 'true' || raw === '1') {
        return true;
    }
    if (raw === 'false' || raw === '0') {
        return false;
    }
    return fallback;
}

function readTextFile(path) {
    try {
        const file = Gio.File.new_for_path(path);
        const [ok, bytes] = file.load_contents(null);
        if (!ok) {
            return '';
        }
        return TEXT_DECODER.decode(bytes);
    } catch (_err) {
        return '';
    }
}

/**
 * Read and parse Shanti.conf into the extension's configuration model.
 *
 * @param {string} [configPath]
 * @returns {{ layoutName: string, layoutPath: string, disabledLayouts: string[], ansiEncoding: boolean, topBarVisibility: boolean, indicatorIconStyle: 'color' | 'symbolic' | 'glyph', keepTopBarAbove: boolean, stickTopBar: boolean, hideTopBarFromOverview: boolean, shortcutCycleLayout: string, shortcutToggleEncoding: string, shortcutToggleTopBar: string }}
 */
export function readShantiConfig(configPath = resolveConfigFile()) {
    const text = readTextFile(configPath);
    if (!text) {
        return {
            ...DEFAULT_CONFIG,
            disabledLayouts: [...DEFAULT_CONFIG.disabledLayouts],
        };
    }

    const entries = new Map();
    let section = '';

    for (const rawLine of text.split(/\r?\n/)) {
        const line = rawLine.trim();
        if (!line || line.startsWith(';') || line.startsWith('#')) {
            continue;
        }
        if (line.startsWith('[') && line.endsWith(']')) {
            section = line.slice(1, -1).trim();
            continue;
        }
        const eq = line.indexOf('=');
        if (eq > 0) {
            const key = line.slice(0, eq).trim();
            const value = line.slice(eq + 1).trim();
            if (key) {
                entries.set(`${section}\0${key}`, value);
            }
        }
    }

    const layoutName =
        entries.get('layout\0name') ?? DEFAULT_CONFIG.layoutName;
    const layoutPath =
        entries.get('layout\0path') ?? DEFAULT_CONFIG.layoutPath;
    const rawDisabled = entries.get('layout\0disabled');
    const disabledLayouts = rawDisabled
        ? rawDisabled
              .split('|')
              .map((item) => item.trim())
              .filter(Boolean)
        : [...DEFAULT_CONFIG.disabledLayouts];
    const ansiEncoding = parseBool(
        entries.get('settings\0ANSI'),
        DEFAULT_CONFIG.ansiEncoding
    );
    const topBarVisibility = parseBool(
        entries.get('window\0visibility\\TopBar'),
        DEFAULT_CONFIG.topBarVisibility
    );
    const rawIconStyle = entries
        .get('appearance\0IndicatorIconStyle')
        ?.toLowerCase();
    const indicatorIconStyle = VALID_ICON_STYLES.has(rawIconStyle)
        ? rawIconStyle
        : DEFAULT_CONFIG.indicatorIconStyle;
    const keepTopBarAbove = parseBool(
        entries.get('window\0KeepTopBarAbove'),
        DEFAULT_CONFIG.keepTopBarAbove
    );
    const stickTopBar = parseBool(
        entries.get('window\0StickTopBar'),
        DEFAULT_CONFIG.stickTopBar
    );
    const hideTopBarFromOverview = parseBool(
        entries.get('window\0HideTopBarFromOverview'),
        DEFAULT_CONFIG.hideTopBarFromOverview
    );
    const shortcutCycleLayout = entries.has('shortcuts\0CycleLayout')
        ? entries.get('shortcuts\0CycleLayout')
        : DEFAULT_CONFIG.shortcutCycleLayout;
    const shortcutToggleEncoding = entries.has('shortcuts\0ToggleEncoding')
        ? entries.get('shortcuts\0ToggleEncoding')
        : DEFAULT_CONFIG.shortcutToggleEncoding;
    const shortcutToggleTopBar = entries.has('shortcuts\0ToggleTopBar')
        ? entries.get('shortcuts\0ToggleTopBar')
        : DEFAULT_CONFIG.shortcutToggleTopBar;

    return {
        layoutName,
        layoutPath,
        disabledLayouts,
        ansiEncoding,
        topBarVisibility,
        indicatorIconStyle,
        keepTopBarAbove,
        stickTopBar,
        hideTopBarFromOverview,
        shortcutCycleLayout,
        shortcutToggleEncoding,
        shortcutToggleTopBar,
    };
}

function applyIniMutations(text, mutations) {
    const hasContent = text.length > 0;
    const lines = hasContent ? text.replace(/\r\n/g, '\n').split('\n') : [];
    if (lines.length > 0 && lines[lines.length - 1] === '') {
        lines.pop();
    }

    const pending = new Map();
    for (const { section, key, value } of mutations) {
        if (!pending.has(section)) {
            pending.set(section, new Map());
        }
        pending.get(section).set(key, value);
    }

    const seenSections = new Set();
    const result = [];
    let currentSection = '';

    const flushPendingForSection = (sectionName) => {
        const sectionUpdates = pending.get(sectionName);
        if (!sectionUpdates || sectionUpdates.size === 0) {
            return;
        }
        // Insert before any trailing blank lines at the end of the section.
        const trailingBlanks = [];
        while (result.length > 0 && result[result.length - 1].trim() === '') {
            trailingBlanks.push(result.pop());
        }
        for (const [k, v] of sectionUpdates.entries()) {
            result.push(`${k}=${v}`);
        }
        sectionUpdates.clear();
        while (trailingBlanks.length > 0) {
            result.push(trailingBlanks.pop());
        }
    };

    // Track last occurrence index per (section, key) to preserve QSettings
    // last-wins semantics when duplicate keys exist.
    const lastKeyLineIndex = new Map();
    let scanSection = '';
    for (let i = 0; i < lines.length; i++) {
        const trimmed = lines[i].trim();
        if (!trimmed || trimmed.startsWith(';') || trimmed.startsWith('#')) {
            continue;
        }
        if (trimmed.startsWith('[') && trimmed.endsWith(']')) {
            scanSection = trimmed.slice(1, -1).trim();
            continue;
        }
        const eq = trimmed.indexOf('=');
        if (eq > 0) {
            const key = trimmed.slice(0, eq).trim();
            if (key) {
                lastKeyLineIndex.set(`${scanSection}\0${key}`, i);
            }
        }
    }

    for (let i = 0; i < lines.length; i++) {
        const rawLine = lines[i];
        const trimmed = rawLine.trim();

        if (trimmed.startsWith('[') && trimmed.endsWith(']')) {
            if (currentSection) {
                flushPendingForSection(currentSection);
            }
            currentSection = trimmed.slice(1, -1).trim();
            seenSections.add(currentSection);
            result.push(rawLine);
            continue;
        }

        if (trimmed && !trimmed.startsWith(';') && !trimmed.startsWith('#')) {
            const eq = trimmed.indexOf('=');
            if (eq > 0) {
                const key = trimmed.slice(0, eq).trim();
                const sectionUpdates = pending.get(currentSection);
                if (
                    sectionUpdates &&
                    sectionUpdates.has(key) &&
                    lastKeyLineIndex.get(`${currentSection}\0${key}`) === i
                ) {
                    result.push(`${key}=${sectionUpdates.get(key)}`);
                    sectionUpdates.delete(key);
                    continue;
                }
            }
        }

        result.push(rawLine);
    }

    if (currentSection) {
        flushPendingForSection(currentSection);
    }

    for (const [sectionName, sectionUpdates] of pending.entries()) {
        if (sectionUpdates.size === 0 || seenSections.has(sectionName)) {
            continue;
        }
        if (result.length > 0 && result[result.length - 1].trim() !== '') {
            result.push('');
        }
        result.push(`[${sectionName}]`);
        for (const [k, v] of sectionUpdates.entries()) {
            result.push(`${k}=${v}`);
        }
        sectionUpdates.clear();
    }

    return `${result.join('\n')}\n`;
}

/**
 * Update provided keys in Shanti.conf atomically while preserving all
 * untouched lines and sections.
 *
 * @param {{ layoutName?: string, layoutPath?: string, ansiEncoding?: boolean, topBarVisibility?: boolean }} patch
 * @param {string} [configPath]
 */
export function updateShantiConfig(patch, configPath = resolveConfigFile()) {
    const mutations = [];
    if (patch.layoutName !== undefined) {
        mutations.push({
            section: 'layout',
            key: 'name',
            value: sanitizeIniValue(patch.layoutName),
        });
    }
    if (patch.layoutPath !== undefined) {
        mutations.push({
            section: 'layout',
            key: 'path',
            value: sanitizeIniValue(patch.layoutPath),
        });
    }
    if (patch.ansiEncoding !== undefined) {
        mutations.push({
            section: 'settings',
            key: 'ANSI',
            value: patch.ansiEncoding ? 'true' : 'false',
        });
    }
    if (patch.topBarVisibility !== undefined) {
        mutations.push({
            section: 'window',
            key: 'visibility\\TopBar',
            value: patch.topBarVisibility ? 'true' : 'false',
        });
    }

    if (mutations.length === 0) {
        return;
    }

    const existing = readTextFile(configPath);
    const updated = applyIniMutations(existing, mutations);

    const parentDir = GLib.path_get_dirname(configPath);
    if (GLib.mkdir_with_parents(parentDir, 0o700) !== 0) {
        throw new Error(`Failed to create directory: ${parentDir}`);
    }

    const baseName = GLib.path_get_basename(configPath);
    tempCounter += 1;
    const tmpName = `.${baseName}.tmp.${GLib.get_monotonic_time()}.${tempCounter}`;
    const tmpPath = GLib.build_filenamev([parentDir, tmpName]);

    const tmpFile = Gio.File.new_for_path(tmpPath);
    const targetFile = Gio.File.new_for_path(configPath);
    const encoded = TEXT_ENCODER.encode(updated);

    try {
        tmpFile.replace_contents(
            encoded,
            null,
            false,
            Gio.FileCreateFlags.PRIVATE,
            null
        );
        tmpFile.move(targetFile, Gio.FileCopyFlags.OVERWRITE, null, null);
    } catch (err) {
        try {
            tmpFile.delete(null);
        } catch (_cleanupErr) {
            // Best-effort cleanup of temp file.
        }
        throw err;
    }
}

function scanLayoutsDir(dirPath, layoutMap, sandboxDir = null) {
    if (!GLib.file_test(dirPath, GLib.FileTest.IS_DIR)) {
        return;
    }

    let enumerator;
    try {
        const dir = Gio.File.new_for_path(dirPath);
        enumerator = dir.enumerate_children(
            'standard::name,standard::type,standard::size',
            Gio.FileQueryInfoFlags.NONE,
            null
        );
    } catch (_err) {
        return;
    }

    const fileEntries = [];
    try {
        let info;
        while ((info = enumerator.next_file(null)) !== null) {
            const name = info.get_name();
            if (
                info.get_file_type() === Gio.FileType.REGULAR &&
                name.endsWith('.json') &&
                info.get_size() <= MAX_LAYOUT_FILE_BYTES
            ) {
                fileEntries.push(name);
            }
        }
    } finally {
        enumerator.close(null);
    }

    fileEntries.sort();

    for (const fileName of fileEntries) {
        const fullPath = GLib.build_filenamev([dirPath, fileName]);
        const text = readTextFile(fullPath);
        if (!text) {
            continue;
        }
        let doc;
        try {
            doc = JSON.parse(text);
        } catch (_err) {
            continue;
        }

        const layoutName = doc?.info?.layout?.name;
        if (typeof layoutName !== 'string' || !layoutName) {
            continue;
        }

        const layoutType = doc?.info?.type;
        let layoutPath;
        if (layoutType === 'transliteration') {
            layoutPath = layoutName === 'Khipro' ? 'khipro' : 'avro_phonetic';
        } else {
            layoutPath = sandboxDir
                ? GLib.build_filenamev([sandboxDir, fileName])
                : fullPath;
        }

        layoutMap.set(layoutName, {
            name: layoutName,
            path: layoutPath,
        });
    }
}

/**
 * Discover installed keyboard layouts across Flatpak and user-local layout
 * directories, deduplicated by name and falling back to built-in layouts.
 * Bundled Flatpak fixed layouts resolve to their in-sandbox /app path so
 * Shanti.conf stays readable by shanti-gui and ibus-engine-shanti.
 *
 * @returns {Array<{ name: string, path: string }>}
 */
export function discoverLayouts() {
    const homeDir = GLib.get_home_dir();
    const sources = [
        {
            dir: GLib.build_filenamev([
                homeDir,
                '.local',
                'share',
                'flatpak',
                'app',
                'org.shanti.ShantiIbus',
                'current',
                'active',
                'files',
                'share',
                'shanti-keyboard',
                'layouts',
            ]),
            sandboxDir: FLATPAK_SANDBOX_LAYOUTS_DIR,
        },
        {
            dir: '/var/lib/flatpak/app/org.shanti.ShantiIbus/current/active/files/share/shanti-keyboard/layouts',
            sandboxDir: FLATPAK_SANDBOX_LAYOUTS_DIR,
        },
        {
            dir: GLib.build_filenamev([
                homeDir,
                '.var',
                'app',
                'org.shanti.ShantiIbus',
                'data',
                'shanti-keyboard',
                'layouts',
            ]),
            sandboxDir: null,
        },
        {
            dir: GLib.build_filenamev([
                homeDir,
                '.local',
                'share',
                'shanti-keyboard',
                'layouts',
            ]),
            sandboxDir: null,
        },
    ];

    const layoutMap = new Map();
    for (const { dir, sandboxDir } of sources) {
        scanLayoutsDir(dir, layoutMap, sandboxDir);
    }

    if (layoutMap.size === 0) {
        return FALLBACK_LAYOUTS.map((entry) => ({ ...entry }));
    }

    return Array.from(layoutMap.values()).sort((a, b) =>
        a.name.localeCompare(b.name)
    );
}

/**
 * Filter discovered layouts by config.disabledLayouts while always keeping
 * the active layout (or at least one layout if all are disabled).
 *
 * @param {Array<{ name: string, path: string }>} layouts
 * @param {{ layoutName?: string, layoutPath?: string, disabledLayouts?: string[] }} config
 * @returns {Array<{ name: string, path: string }>}
 */
export function filterEnabledLayouts(layouts, config) {
    if (!Array.isArray(layouts) || layouts.length === 0) {
        return [];
    }
    const disabled = new Set(config?.disabledLayouts ?? []);
    if (disabled.size === 0) {
        return layouts;
    }
    const filtered = layouts.filter((entry) => {
        const isActive =
            entry.name === config?.layoutName ||
            entry.path === config?.layoutPath;
        if (isActive) {
            return true;
        }
        return !disabled.has(entry.name) && !disabled.has(entry.path);
    });
    return filtered.length > 0 ? filtered : [layouts[0]];
}
