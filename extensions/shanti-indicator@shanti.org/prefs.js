import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk';

import { ExtensionPreferences } from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';

const ICON_STYLE_OPTIONS = [
    { value: 'color', label: 'Color Icon' },
    { value: 'symbolic', label: 'Symbolic' },
    { value: 'glyph', label: 'Glyph (শ)' },
];

export default class ShantiIndicatorPreferences extends ExtensionPreferences {
    fillPreferencesWindow(window) {
        const settings = this.getSettings();

        const page = new Adw.PreferencesPage({
            title: 'Shanti Keyboard Indicator',
            icon_name: 'input-keyboard-symbolic',
        });

        const indicatorGroup = new Adw.PreferencesGroup({
            title: 'Top Bar Indicator',
            description: 'Customize how Shanti Keyboard appears in the GNOME panel.',
        });

        const iconStyleModel = new Gtk.StringList();
        for (const option of ICON_STYLE_OPTIONS) {
            iconStyleModel.append(option.label);
        }

        const iconStyleRow = new Adw.ComboRow({
            title: 'Icon Style',
            subtitle: 'Choose between the color tile, symbolic icon, or Bangla glyph.',
            model: iconStyleModel,
        });

        const syncComboFromSettings = () => {
            const current = settings.get_string('icon-style');
            const idx = ICON_STYLE_OPTIONS.findIndex((o) => o.value === current);
            const targetIdx = idx >= 0 ? idx : 0;
            if (iconStyleRow.selected !== targetIdx) {
                iconStyleRow.selected = targetIdx;
            }
        };
        syncComboFromSettings();

        iconStyleRow.connect('notify::selected', () => {
            const option = ICON_STYLE_OPTIONS[iconStyleRow.selected];
            if (option && settings.get_string('icon-style') !== option.value) {
                settings.set_string('icon-style', option.value);
            }
        });

        const iconChangedId = settings.connect(
            'changed::icon-style',
            syncComboFromSettings
        );
        window.connect('close-request', () => {
            settings.disconnect(iconChangedId);
            return false;
        });

        indicatorGroup.add(iconStyleRow);
        page.add(indicatorGroup);

        const topBarGroup = new Adw.PreferencesGroup({
            title: 'Floating Top Bar Window Rules',
            description: 'Control stacking, workspace pinning, and Overview behavior for the Shanti Keyboard floating top bar.',
        });

        const keepAboveRow = new Adw.SwitchRow({
            title: 'Keep Floating Top Bar Above Other Windows',
            subtitle: 'Keep the floating top bar on top of regular application windows.',
        });
        settings.bind(
            'keep-topbar-above',
            keepAboveRow,
            'active',
            Gio.SettingsBindFlags.DEFAULT
        );

        const stickRow = new Adw.SwitchRow({
            title: 'Show on All Workspaces',
            subtitle: 'Pin the floating top bar across every workspace.',
        });
        settings.bind(
            'stick-topbar',
            stickRow,
            'active',
            Gio.SettingsBindFlags.DEFAULT
        );

        const hideOverviewRow = new Adw.SwitchRow({
            title: 'Hide from Overview',
            subtitle: 'Exclude the floating top bar from GNOME Shell Overview window previews.',
        });
        settings.bind(
            'hide-topbar-from-overview',
            hideOverviewRow,
            'active',
            Gio.SettingsBindFlags.DEFAULT
        );

        topBarGroup.add(keepAboveRow);
        topBarGroup.add(stickRow);
        topBarGroup.add(hideOverviewRow);
        page.add(topBarGroup);

        window.add(page);
    }
}
