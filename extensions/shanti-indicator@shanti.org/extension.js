import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';
import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import {
    Extension,
    InjectionManager,
} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import { Workspace } from 'resource:///org/gnome/shell/ui/workspace.js';

import {
    discoverLayouts,
    filterEnabledLayouts,
    readShantiConfig,
    resolveConfigFile,
    updateShantiConfig,
} from './shantiConfig.js';

const FILE_MONITOR_DEBOUNCE_MS = 120;
const SHORTCUT_KEYS = [
    'shortcut-cycle-layout',
    'shortcut-toggle-encoding',
    'shortcut-toggle-topbar',
];

function launchProgram(argv) {
    try {
        Gio.Subprocess.new(argv, Gio.SubprocessFlags.NONE);
    } catch (err) {
        logError(err, `Failed to spawn ${argv.join(' ')}`);
    }
}

function launchShantiGui(...args) {
    if (GLib.find_program_in_path('flatpak')) {
        launchProgram(['flatpak', 'run', 'org.shanti.ShantiIbus', ...args]);
        return;
    }
    if (GLib.find_program_in_path('shanti-gui')) {
        launchProgram(['shanti-gui', ...args]);
    }
}

const ShantiIndicator = GObject.registerClass(
    class ShantiIndicator extends PanelMenu.Button {
        _init(extension) {
            super._init(0.0, 'Shanti Keyboard Indicator');
            this._extension = extension;
            this._updatingUi = false;
            this._layoutItems = [];
            this._openChangedId = 0;

            this._panelBox = new St.BoxLayout({
                orientation: Clutter.Orientation.HORIZONTAL,
                style_class: 'panel-status-indicators-box',
                y_align: Clutter.ActorAlign.CENTER,
            });
            this.add_child(this._panelBox);

            this._colorGicon = new Gio.FileIcon({
                file: Gio.File.new_for_path(
                    `${this._extension.path}/icons/shanti-indicator.png`
                ),
            });
            this._symbolicGicon = Gio.icon_new_for_string(
                `${this._extension.path}/icons/shanti-indicator-symbolic.svg`
            );

            this._panelIcon = new St.Icon({
                gicon: this._colorGicon,
                icon_size: 16,
                style_class: 'system-status-icon shanti-panel-icon',
            });
            this._panelGlyph = new St.Label({
                text: 'শ',
                y_align: Clutter.ActorAlign.CENTER,
                style_class: 'shanti-panel-glyph',
            });

            this._panelBox.add_child(this._panelIcon);
            this._panelBox.add_child(this._panelGlyph);

            this._buildMenu();
            this.updateIconStyle();
            this.refresh();

            this._openChangedId = this.menu.connect(
                'open-state-changed',
                (_menu, isOpen) => {
                    if (isOpen) {
                        this.refresh();
                    }
                }
            );
        }

        _buildMenu() {
            // Merged header row: real Shanti icon + "Shanti" on the left,
            // compact inline UNI | ANSI segmented pill toggle on the right.
            const headerItem = new PopupMenu.PopupBaseMenuItem({
                reactive: false,
                can_focus: false,
            });
            headerItem.add_style_class_name('shanti-header-item');

            const headerBox = new St.BoxLayout({
                orientation: Clutter.Orientation.HORIZONTAL,
                x_expand: true,
                y_align: Clutter.ActorAlign.CENTER,
                style_class: 'shanti-menu-header',
            });

            const brandBox = new St.BoxLayout({
                orientation: Clutter.Orientation.HORIZONTAL,
                x_expand: true,
                y_align: Clutter.ActorAlign.CENTER,
                style_class: 'shanti-header-brand',
            });
            this._headerIcon = new St.Icon({
                gicon: this._colorGicon,
                icon_size: 20,
                y_align: Clutter.ActorAlign.CENTER,
                style_class: 'shanti-header-icon',
            });
            this._titleLabel = new St.Label({
                text: 'Shanti',
                y_align: Clutter.ActorAlign.CENTER,
                style_class: 'shanti-menu-title',
            });
            brandBox.add_child(this._headerIcon);
            brandBox.add_child(this._titleLabel);

            const segmented = new St.BoxLayout({
                orientation: Clutter.Orientation.HORIZONTAL,
                y_align: Clutter.ActorAlign.CENTER,
                style_class: 'shanti-segmented',
            });

            this._unicodeBtn = new St.Button({
                label: 'UNI',
                reactive: true,
                can_focus: true,
                accessible_name: 'Unicode',
                style_class: 'shanti-segmented-btn',
            });
            this._unicodeBtn.connect('clicked', () => {
                this._setEncoding(false);
            });

            this._ansiBtn = new St.Button({
                label: 'ANSI',
                reactive: true,
                can_focus: true,
                accessible_name: 'ANSI',
                style_class: 'shanti-segmented-btn',
            });
            this._ansiBtn.connect('clicked', () => {
                this._setEncoding(true);
            });

            segmented.add_child(this._unicodeBtn);
            segmented.add_child(this._ansiBtn);

            headerBox.add_child(brandBox);
            headerBox.add_child(segmented);
            headerItem.add_child(headerBox);
            this.menu.addMenuItem(headerItem);

            this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

            // Collapsible layout submenu (collapsed by default).
            this._layoutSubMenu = new PopupMenu.PopupSubMenuMenuItem('Layout');
            this._layoutValueLabel = new St.Label({
                text: '',
                y_align: Clutter.ActorAlign.CENTER,
                style_class: 'shanti-submenu-value',
            });
            this._layoutSubMenu.insert_child_above(
                this._layoutValueLabel,
                this._layoutSubMenu.label
            );
            this.menu.addMenuItem(this._layoutSubMenu);

            // Floating Top Bar switch.
            this._topBarSwitch = new PopupMenu.PopupSwitchMenuItem(
                'Floating Top Bar',
                true
            );
            this._topBarSwitch.connect('toggled', (_item, state) => {
                if (this._updatingUi) {
                    return;
                }
                this._writeConfig({ topBarVisibility: state });
                launchShantiGui(state ? '--show-topbar' : '--hide-topbar');
            });
            this.menu.addMenuItem(this._topBarSwitch);

            this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

            // Compact 3-button horizontal icon footer bar.
            const footerItem = new PopupMenu.PopupBaseMenuItem({
                reactive: false,
                can_focus: false,
            });
            footerItem.add_style_class_name('shanti-footer-item');

            const footerBox = new St.BoxLayout({
                orientation: Clutter.Orientation.HORIZONTAL,
                x_expand: true,
                style_class: 'shanti-footer',
            });

            const footerActions = [
                {
                    iconName: 'input-keyboard-symbolic',
                    label: 'View Keyboard Layout',
                    destructive: false,
                    onClick: () => {
                        this.menu.close();
                        launchShantiGui('--layout-viewer');
                    },
                },
                {
                    iconName: 'emblem-system-symbolic',
                    label: 'Settings',
                    destructive: false,
                    onClick: () => {
                        this.menu.close();
                        launchShantiGui('--settings');
                    },
                },
                {
                    iconName: 'system-shutdown-symbolic',
                    label: 'Quit',
                    destructive: true,
                    onClick: () => {
                        this.menu.close();
                        launchShantiGui('--quit');
                    },
                },
            ];

            for (const action of footerActions) {
                const btn = new St.Button({
                    reactive: true,
                    can_focus: true,
                    x_expand: true,
                    accessible_name: action.label,
                    style_class: action.destructive
                        ? 'shanti-footer-btn shanti-footer-btn-destructive'
                        : 'shanti-footer-btn',
                    child: new St.Icon({
                        icon_name: action.iconName,
                        icon_size: 16,
                        style_class: 'shanti-footer-icon',
                    }),
                });
                btn.connect('clicked', action.onClick);
                footerBox.add_child(btn);
            }

            footerItem.add_child(footerBox);
            this.menu.addMenuItem(footerItem);
        }

        _setEncoding(ansiEncoding) {
            this._writeConfig({ ansiEncoding });
        }

        _writeConfig(patch) {
            try {
                updateShantiConfig(patch, this._extension.configPath);
                this.refresh();
            } catch (err) {
                logError(err, 'Failed to update Shanti.conf');
            }
        }

        updateIconStyle() {
            const style = this._extension.settings.get_string('icon-style');
            if (style === 'glyph') {
                this._panelIcon.hide();
                this._panelGlyph.show();
            } else if (style === 'symbolic') {
                this._panelGlyph.hide();
                this._panelIcon.gicon = this._symbolicGicon;
                this._panelIcon.show();
            } else {
                this._panelGlyph.hide();
                this._panelIcon.gicon = this._colorGicon;
                this._panelIcon.show();
            }
        }

        _rebuildLayoutItems(layouts, activeName, activePath) {
            this._layoutSubMenu.menu.removeAll();
            this._layoutItems = [];

            for (const entry of layouts) {
                const item = new PopupMenu.PopupMenuItem(entry.name);
                const isActive =
                    entry.name === activeName ||
                    (entry.name !== activeName && entry.path === activePath);
                item.setOrnament(
                    isActive
                        ? PopupMenu.Ornament.DOT
                        : PopupMenu.Ornament.NONE
                );
                item.connect('activate', () => {
                    this._writeConfig({
                        layoutName: entry.name,
                        layoutPath: entry.path,
                    });
                });
                this._layoutSubMenu.menu.addMenuItem(item);
                this._layoutItems.push({ item, entry });
            }
        }

        refresh() {
            const config = readShantiConfig(this._extension.configPath);
            const layouts = filterEnabledLayouts(discoverLayouts(), config);

            this._updatingUi = true;
            try {
                this._layoutValueLabel.text = config.layoutName;
                if (config.ansiEncoding) {
                    this._ansiBtn.add_style_class_name(
                        'shanti-segmented-btn-ansi-active'
                    );
                    this._unicodeBtn.remove_style_class_name(
                        'shanti-segmented-btn-unicode-active'
                    );
                } else {
                    this._unicodeBtn.add_style_class_name(
                        'shanti-segmented-btn-unicode-active'
                    );
                    this._ansiBtn.remove_style_class_name(
                        'shanti-segmented-btn-ansi-active'
                    );
                }

                this._rebuildLayoutItems(
                    layouts,
                    config.layoutName,
                    config.layoutPath
                );
                this._topBarSwitch.setToggleState(config.topBarVisibility);
            } finally {
                this._updatingUi = false;
            }
        }

        destroy() {
            if (this._openChangedId) {
                this.menu.disconnect(this._openChangedId);
                this._openChangedId = 0;
            }
            this._layoutItems = [];
            super.destroy();
        }
    }
);

export default class ShantiIndicatorExtension extends Extension {
    enable() {
        this._settings = this.getSettings();
        this._configPath = resolveConfigFile();
        this._trackedWindows = new Map();
        this._settingsSignalIds = [];
        this._windowCreatedId = 0;
        this._fileMonitor = null;
        this._fileMonitorId = 0;
        this._debounceId = 0;

        this._indicator = new ShantiIndicator(this);
        Main.panel.addToStatusArea(this.uuid, this._indicator);

        this._setupOverviewInjection();
        this._setupFileMonitor();
        this._setupWindowTracking();
        this._connectSettings();
        this._syncConfigToSettings(readShantiConfig(this._configPath), true);
        this._registerShortcuts();
    }

    get settings() {
        return this._settings;
    }

    get configPath() {
        return this._configPath;
    }

    _connectSettings() {
        this._settingsSignalIds.push(
            this._settings.connect('changed::icon-style', () => {
                this._indicator?.updateIconStyle();
            }),
            this._settings.connect('changed::keep-topbar-above', () => {
                this._reapplyAllWindowRules();
            }),
            this._settings.connect('changed::stick-topbar', () => {
                this._reapplyAllWindowRules();
            }),
            this._settings.connect('changed::hide-topbar-from-overview', () => {
                // Overview evaluates _isOverviewWindow dynamically on show.
            })
        );
    }

    _setupOverviewInjection() {
        this._injectionManager = new InjectionManager();
        const extension = this;
        this._injectionManager.overrideMethod(
            Workspace.prototype,
            '_isOverviewWindow',
            (originalMethod) => {
                return function (win) {
                    if (
                        extension._settings?.get_boolean(
                            'hide-topbar-from-overview'
                        ) &&
                        extension._isTopBarWindow(win)
                    ) {
                        return false;
                    }
                    return originalMethod.call(this, win);
                };
            }
        );
    }

    _setupFileMonitor() {
        try {
            const file = Gio.File.new_for_path(this._configPath);
            this._fileMonitor = file.monitor_file(
                Gio.FileMonitorFlags.NONE,
                null
            );
            this._fileMonitorId = this._fileMonitor.connect('changed', () => {
                this._scheduleConfigRefresh();
            });
        } catch (err) {
            logError(err, 'Failed to monitor Shanti.conf');
        }
    }

    _scheduleConfigRefresh() {
        if (this._debounceId) {
            GLib.Source.remove(this._debounceId);
            this._debounceId = 0;
        }
        this._debounceId = GLib.timeout_add(
            GLib.PRIORITY_DEFAULT,
            FILE_MONITOR_DEBOUNCE_MS,
            () => {
                this._debounceId = 0;
                const cfg = readShantiConfig(this._configPath);
                this._syncConfigToSettings(cfg, true);
                this._indicator?.refresh();
                return GLib.SOURCE_REMOVE;
            }
        );
    }

    _isTopBarWindow(win) {
        if (!win) {
            return false;
        }
        const wmClass = (win.get_wm_class() || '').toLowerCase();
        const wmInstance = (win.get_wm_class_instance() || '').toLowerCase();
        const title = win.get_title() || '';
        return (
            (wmClass.includes('shanti') || wmInstance.includes('shanti')) &&
            title === 'Shanti Keyboard' &&
            !win.can_maximize()
        );
    }

    _trackWindow(win) {
        if (!win || this._trackedWindows.has(win)) {
            return;
        }

        const state = {
            signalIds: [],
            modifiedAbove: false,
            modifiedSticky: false,
        };
        this._trackedWindows.set(win, state);

        state.signalIds.push(
            win.connect('notify::title', () => {
                this._applyWindowRules(win);
            }),
            win.connect('notify::wm-class', () => {
                this._applyWindowRules(win);
            }),
            win.connect('unmanaged', () => {
                this._untrackWindow(win, false);
            })
        );

        this._applyWindowRules(win);
    }

    _untrackWindow(win, restoreState) {
        const state = this._trackedWindows.get(win);
        if (!state) {
            return;
        }

        if (restoreState) {
            this._restoreWindowState(win, state);
        }

        for (const id of state.signalIds) {
            win.disconnect(id);
        }
        this._trackedWindows.delete(win);
    }

    _restoreWindowState(win, state) {
        if (state.modifiedAbove && win.is_above()) {
            win.unmake_above();
        }
        state.modifiedAbove = false;

        if (state.modifiedSticky && win.is_on_all_workspaces()) {
            win.unstick();
        }
        state.modifiedSticky = false;
    }

    _applyWindowRules(win) {
        const state = this._trackedWindows.get(win);
        if (!state) {
            return;
        }

        if (!this._isTopBarWindow(win)) {
            this._restoreWindowState(win, state);
            return;
        }

        const keepAbove = this._settings.get_boolean('keep-topbar-above');
        if (keepAbove) {
            if (!win.is_above()) {
                state.modifiedAbove = true;
                win.make_above();
            }
        } else if (state.modifiedAbove && win.is_above()) {
            win.unmake_above();
            state.modifiedAbove = false;
        }

        const stick = this._settings.get_boolean('stick-topbar');
        if (stick) {
            if (!win.is_on_all_workspaces()) {
                state.modifiedSticky = true;
                win.stick();
            }
        } else if (state.modifiedSticky && win.is_on_all_workspaces()) {
            win.unstick();
            state.modifiedSticky = false;
        }
    }

    _reapplyAllWindowRules() {
        for (const win of this._trackedWindows.keys()) {
            this._applyWindowRules(win);
        }
    }

    _setupWindowTracking() {
        for (const actor of global.get_window_actors()) {
            const win = actor.get_meta_window();
            if (win) {
                this._trackWindow(win);
            }
        }

        this._windowCreatedId = global.display.connect(
            'window-created',
            (_display, win) => {
                this._trackWindow(win);
            }
        );
    }

    _syncConfigToSettings(cfg, reapply = false) {
        if (!this._settings || !cfg) {
            return;
        }
        this._syncShortcutsFromConfig(cfg);

        let iconStyleChanged = false;
        if (this._settings.get_string('icon-style') !== cfg.indicatorIconStyle) {
            this._settings.set_string('icon-style', cfg.indicatorIconStyle);
            iconStyleChanged = true;
        }

        let windowRulesChanged = false;
        const boolPairs = [
            ['keep-topbar-above', cfg.keepTopBarAbove],
            ['stick-topbar', cfg.stickTopBar],
            ['hide-topbar-from-overview', cfg.hideTopBarFromOverview],
        ];
        for (const [key, val] of boolPairs) {
            if (this._settings.get_boolean(key) !== val) {
                this._settings.set_boolean(key, val);
                windowRulesChanged = true;
            }
        }

        if (reapply || iconStyleChanged) {
            this._indicator?.updateIconStyle();
        }
        if (reapply || windowRulesChanged) {
            this._reapplyAllWindowRules();
        }
    }

    _syncShortcutsFromConfig(cfg) {
        if (!this._settings || !cfg) {
            return;
        }
        const pairs = [
            ['shortcut-cycle-layout', cfg.shortcutCycleLayout],
            ['shortcut-toggle-encoding', cfg.shortcutToggleEncoding],
            ['shortcut-toggle-topbar', cfg.shortcutToggleTopBar],
        ];
        for (const [key, val] of pairs) {
            const desired = val ? [val] : [];
            const current = this._settings.get_strv(key);
            const unchanged =
                current.length === desired.length &&
                current.every((v, i) => v === desired[i]);
            if (!unchanged) {
                this._settings.set_strv(key, desired);
            }
        }
    }

    _registerShortcuts() {
        const actionMode =
            Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW;

        Main.wm.addKeybinding(
            'shortcut-cycle-layout',
            this._settings,
            Meta.KeyBindingFlags.NONE,
            actionMode,
            () => {
                this._handleCycleLayout();
            }
        );

        Main.wm.addKeybinding(
            'shortcut-toggle-encoding',
            this._settings,
            Meta.KeyBindingFlags.NONE,
            actionMode,
            () => {
                this._handleToggleEncoding();
            }
        );

        Main.wm.addKeybinding(
            'shortcut-toggle-topbar',
            this._settings,
            Meta.KeyBindingFlags.NONE,
            actionMode,
            () => {
                this._handleToggleTopBar();
            }
        );
    }

    _unregisterShortcuts() {
        for (const key of SHORTCUT_KEYS) {
            try {
                Main.wm.removeKeybinding(key);
            } catch (err) {
                logError(err, `Failed to remove keybinding ${key}`);
            }
        }
    }

    _showOsd(label) {
        try {
            const icon =
                this._indicator?._symbolicGicon ??
                new Gio.ThemedIcon({ name: 'input-keyboard-symbolic' });
            if (typeof Main.osdWindowManager?.showAll === 'function') {
                Main.osdWindowManager.showAll(icon, label);
            } else if (typeof Main.osdWindowManager?.show === 'function') {
                Main.osdWindowManager.show(-1, icon, label);
            }
        } catch (err) {
            logError(err, 'Failed to display Shanti OSD');
        }
    }

    _handleCycleLayout() {
        try {
            const config = readShantiConfig(this._configPath);
            const layouts = filterEnabledLayouts(discoverLayouts(), config);
            if (layouts.length === 0) {
                return;
            }
            const currentIndex = layouts.findIndex(
                (entry) =>
                    entry.name === config.layoutName ||
                    entry.path === config.layoutPath
            );
            const nextIndex =
                currentIndex >= 0 ? (currentIndex + 1) % layouts.length : 0;
            const nextLayout = layouts[nextIndex];

            updateShantiConfig(
                {
                    layoutName: nextLayout.name,
                    layoutPath: nextLayout.path,
                },
                this._configPath
            );
            this._indicator?.refresh();
            this._showOsd(`Shanti: ${nextLayout.name}`);
        } catch (err) {
            logError(err, 'Failed to cycle Shanti layout');
        }
    }

    _handleToggleEncoding() {
        try {
            const config = readShantiConfig(this._configPath);
            const nextAnsi = !config.ansiEncoding;

            updateShantiConfig(
                { ansiEncoding: nextAnsi },
                this._configPath
            );
            this._indicator?.refresh();
            this._showOsd(nextAnsi ? 'Shanti: ANSI' : 'Shanti: Unicode');
        } catch (err) {
            logError(err, 'Failed to toggle Shanti encoding');
        }
    }

    _handleToggleTopBar() {
        try {
            const config = readShantiConfig(this._configPath);
            const next = !config.topBarVisibility;

            updateShantiConfig(
                { topBarVisibility: next },
                this._configPath
            );
            launchShantiGui(next ? '--show-topbar' : '--hide-topbar');
            this._indicator?.refresh();
            this._showOsd(
                next ? 'Shanti: Top Bar Shown' : 'Shanti: Top Bar Hidden'
            );
        } catch (err) {
            logError(err, 'Failed to toggle Shanti floating top bar');
        }
    }

    disable() {
        this._unregisterShortcuts();

        if (this._debounceId) {
            GLib.Source.remove(this._debounceId);
            this._debounceId = 0;
        }

        if (this._fileMonitor) {
            if (this._fileMonitorId) {
                this._fileMonitor.disconnect(this._fileMonitorId);
                this._fileMonitorId = 0;
            }
            this._fileMonitor.cancel();
            this._fileMonitor = null;
        }

        if (this._windowCreatedId) {
            global.display.disconnect(this._windowCreatedId);
            this._windowCreatedId = 0;
        }

        for (const win of Array.from(this._trackedWindows.keys())) {
            this._untrackWindow(win, true);
        }
        this._trackedWindows.clear();

        if (this._injectionManager) {
            this._injectionManager.clear();
            this._injectionManager = null;
        }

        if (this._settings) {
            for (const id of this._settingsSignalIds) {
                this._settings.disconnect(id);
            }
        }
        this._settingsSignalIds = [];

        if (this._indicator) {
            this._indicator.destroy();
            this._indicator = null;
        }

        this._settings = null;
        this._configPath = null;
    }
}
