import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

const BIN = '/home/rodrigo/.local/bin/sensor-hud-widget';
const COVERAGE_TOL_PX = 8;

function spawn(argv) {
    try {
        Gio.Subprocess.new(argv, Gio.SubprocessFlags.NONE);
    } catch (_e) {
        // Ignore if widget is not running yet
    }
}

export default class SensorHudTrayExtension extends Extension {
    enable() {
        this._indicator = new PanelMenu.Button(0.0, this.metadata.name, false);
        const icon = new St.Icon({
            gicon: Gio.icon_new_for_string(`${this.path}/sensor-hud-symbolic.svg`),
            style_class: 'system-status-icon',
        });
        this._indicator.add_child(icon);

        this._indicator.connect('button-press-event', (_actor, event) => {
            if (event.get_button() === 1) {
                spawn([BIN, '--toggle-dock']);
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });

        const itemToggle = new PopupMenu.PopupMenuItem('Mostrar / Ocultar HUD');
        itemToggle.connect('activate', () => spawn([BIN, '--toggle-dock']));
        this._indicator.menu.addMenuItem(itemToggle);

        const itemSettings = new PopupMenu.PopupMenuItem('Abrir Ajustes');
        itemSettings.connect('activate', () => spawn([BIN, '--settings']));
        this._indicator.menu.addMenuItem(itemSettings);

        const itemRestart = new PopupMenu.PopupMenuItem('Reiniciar servicio');
        itemRestart.connect('activate', () => {
            spawn(['systemctl', '--user', 'restart', 'sensor-hud-widget.service']);
        });
        this._indicator.menu.addMenuItem(itemRestart);

        Main.panel.addToStatusArea('sensor-hud-tray', this._indicator, 0, 'right');

        const rtDir = GLib.get_user_runtime_dir();
        this._statePath = `${rtDir}/sensor-hud-desktop-state`;
        this._rectPath = `${rtDir}/sensor-hud-rect`;
        this._pid = new Gio.Credentials().get_unix_pid();
        this._lastCov = -1;
        this._lastHudRect = null;
        this._syncId = 0;
        this._signals = [];

        const connectSig = (obj, sig) => {
            this._signals.push([obj, obj.connect(sig, () => this._scheduleSync())]);
        };
        connectSig(global.display, 'notify::focus-window');
        connectSig(global.display, 'window-created');
        connectSig(global.display, 'restacked');
        connectSig(global.display, 'in-fullscreen-changed');
        connectSig(global.display, 'showing-desktop-changed');
        connectSig(global.display, 'grab-op-end');
        connectSig(global.display, 'window-visibility-updated');
        connectSig(global.display, 'window-entered-monitor');
        connectSig(global.display, 'window-left-monitor');
        connectSig(global.workspace_manager, 'active-workspace-changed');
        connectSig(global.window_manager, 'minimize');
        connectSig(global.window_manager, 'unminimize');
        connectSig(global.window_manager, 'map');
        connectSig(global.window_manager, 'destroy');
        connectSig(global.window_manager, 'switch-workspace');
        connectSig(global.window_manager, 'size-change');
        connectSig(global.window_manager, 'size-changed');
        connectSig(Main.overview, 'showing');
        connectSig(Main.overview, 'hidden');

        this._writeDesktopState();
    }

    _readHudRect() {
        try {
            const [ok, bytes] = GLib.file_get_contents(this._rectPath);
            if (ok && bytes) {
                const raw = new TextDecoder('utf-8').decode(bytes);
                const vals = {};
                for (const line of raw.split('\n')) {
                    const idx = line.indexOf('=');
                    if (idx > 0) {
                        vals[line.slice(0, idx).trim()] = parseInt(line.slice(idx + 1).trim(), 10);
                    }
                }
                if (Number.isFinite(vals.x) && Number.isFinite(vals.y) && vals.w > 0 && vals.h > 0) {
                    this._lastHudRect = {x: vals.x, y: vals.y, w: vals.w, h: vals.h};
                    return this._lastHudRect;
                }
            }
        } catch (_e) {
            // Fall back to compositor window lookup below
        }
        for (const w of global.display.list_all_windows()) {
            if (w && w.get_wm_class() === 'sensor-hud-widget' && w.get_window_type() === Meta.WindowType.DESKTOP) {
                const r = w.get_frame_rect();
                if (r.width > 0 && r.height > 0) {
                    this._lastHudRect = {x: r.x, y: r.y, w: r.width, h: r.height};
                    return this._lastHudRect;
                }
            }
        }
        return this._lastHudRect;
    }

    _hasCoveringFullscreenWindow() {
        if (Main.overview.visible) {
            return false;
        }
        const ws = global.workspace_manager.get_active_workspace();
        const wins = ws ? ws.list_windows() : [];
        const rawHud = this._readHudRect();
        const primaryMon = global.display.get_primary_monitor();
        const primaryWa = ws ? ws.get_work_area_for_monitor(primaryMon) : null;
        const hud = rawHud && primaryWa
            ? {
                x1: Math.max(rawHud.x, primaryWa.x),
                y1: Math.max(rawHud.y, primaryWa.y),
                x2: Math.min(rawHud.x + rawHud.w, primaryWa.x + primaryWa.width),
                y2: Math.min(rawHud.y + rawHud.h, primaryWa.y + primaryWa.height),
            }
            : rawHud
                ? {x1: rawHud.x, y1: rawHud.y, x2: rawHud.x + rawHud.w, y2: rawHud.y + rawHud.h}
                : null;

        return wins.some((w) => {
            if (!w || w.minimized || !w.showing_on_its_workspace() || w.skip_taskbar) {
                return false;
            }
            const wt = w.get_window_type();
            if (wt === Meta.WindowType.DESKTOP || wt === Meta.WindowType.DOCK) {
                return false;
            }
            if (w.get_wm_class() === 'sensor-hud-widget') {
                return false;
            }
            const isFull = w.is_fullscreen();
            const isMax = (typeof w.is_maximized === 'function' && w.is_maximized())
                || Boolean(w.maximized_horizontally && w.maximized_vertically);
            const r = w.get_frame_rect();
            const mon = w.get_monitor();
            const wa = ws.get_work_area_for_monitor(mon);
            const fillsWorkarea = Boolean(
                wa && r.width >= Math.floor(wa.width * 0.94) && r.height >= Math.floor(wa.height * 0.94),
            );
            if (!isFull && !isMax && !fillsWorkarea) {
                return false;
            }
            if (hud && hud.x2 > hud.x1 && hud.y2 > hud.y1) {
                return r.x <= hud.x1 + COVERAGE_TOL_PX
                    && r.y <= hud.y1 + COVERAGE_TOL_PX
                    && (r.x + r.width) >= (hud.x2 - COVERAGE_TOL_PX)
                    && (r.y + r.height) >= (hud.y2 - COVERAGE_TOL_PX);
            }
            return mon === primaryMon;
        });
    }

    _scheduleSync() {
        if (this._syncId) {
            GLib.source_remove(this._syncId);
        }
        this._syncId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 80, () => {
            this._syncId = 0;
            this._writeDesktopState();
            return GLib.SOURCE_REMOVE;
        });
    }

    _writeDesktopState() {
        const cov = this._hasCoveringFullscreenWindow() ? 1 : 0;
        if (cov === this._lastCov) {
            return;
        }
        this._lastCov = cov;
        try {
            GLib.file_set_contents(
                this._statePath,
                `pid=${this._pid}\ncovering=${cov}\nforeground=${cov}\n`,
            );
        } catch (_e) {
            // Ignore transient runtime dir write failures
        }
    }

    disable() {
        if (this._syncId) {
            GLib.source_remove(this._syncId);
            this._syncId = 0;
        }
        for (const [obj, id] of this._signals ?? []) {
            obj.disconnect(id);
        }
        this._signals = [];
        try {
            if (this._statePath) {
                Gio.File.new_for_path(this._statePath).delete(null);
            }
        } catch (_e) {
            // Ignore if already removed
        }
        this._indicator?.destroy();
        this._indicator = null;
    }
}
