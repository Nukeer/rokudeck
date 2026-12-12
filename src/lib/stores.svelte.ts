import { SvelteMap } from "svelte/reactivity";
import * as api from "./api";
import type { AppInfo, DeviceStatus, RokuDevice, RokuKey } from "./api";
import { formatTime, normalizeState, stateSymbol, truncate } from "./format";

const LAST_SERIAL_KEY = "roku-remote:lastSerial";
const SELECTED_POLL_MS = 1000;
const OTHERS_POLL_MS = 5000;
const OTHERS_BACKOFF_MS = 30_000;
const TOOLTIP_REFRESH_MS = 10_000;

export interface StatusEntry {
  status: DeviceStatus | null;
  /** Date.now() when `status` was received. */
  fetchedAt: number;
  error: string | null;
  errorCount: number;
  lastAttempt: number;
}

export interface Toast {
  id: number;
  message: string;
  kind: "error" | "info";
}

// ---------------------------------------------------------------------------
// Toasts
// ---------------------------------------------------------------------------

class ToastStore {
  items = $state<Toast[]>([]);
  #next = 1;

  push(message: string, kind: Toast["kind"] = "error", ttl = 4000) {
    const id = this.#next++;
    // Avoid stacking the same message repeatedly.
    if (this.items.some((t) => t.message === message)) return;
    this.items = [...this.items, { id, message, kind }];
    setTimeout(() => this.dismiss(id), ttl);
  }

  dismiss(id: number) {
    this.items = this.items.filter((t) => t.id !== id);
  }
}

export const toasts = new ToastStore();

function msg(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

// ---------------------------------------------------------------------------
// App icons (shared cache, keyed by appId — icons are the same on every Roku)
// ---------------------------------------------------------------------------

export const icons = new SvelteMap<string, string | null>();
const iconRequests = new Set<string>();

export function requestIcon(ip: string, appId: string) {
  if (!appId || icons.has(appId) || iconRequests.has(appId)) return;
  iconRequests.add(appId);
  api
    .getAppIcon(ip, appId)
    .then((url) => icons.set(appId, url))
    .catch(() => icons.set(appId, null))
    .finally(() => iconRequests.delete(appId));
}

// ---------------------------------------------------------------------------
// Main state
// ---------------------------------------------------------------------------

class RemoteStore {
  devices = $state<RokuDevice[]>([]);
  scanning = $state(false);
  scanError = $state<string | null>(null);
  hasScanned = $state(false);
  selectedSerial = $state<string | null>(null);
  statuses = new SvelteMap<string, StatusEntry>();
  /** Ticks every 250ms; used to interpolate playback position between polls. */
  now = $state(Date.now());
  /** Last key sent (for visual feedback on the remote, incl. keyboard shortcuts). */
  pressed = $state<{ key: RokuKey; at: number } | null>(null);
  /** When on, typed characters are forwarded to the TV via send_text. */
  typingMode = $state(false);
  apps = $state<AppInfo[]>([]);
  appsFor = $state<string | null>(null);
  appsLoading = $state(false);
  appsError = $state<string | null>(null);

  selected = $derived(this.devices.find((d) => d.serial === this.selectedSerial) ?? null);
  selectedEntry = $derived(this.selectedSerial ? (this.statuses.get(this.selectedSerial) ?? null) : null);

  #inFlight = new Set<string>();
  #lastTooltip = { key: "", at: 0 };

  async discover() {
    if (this.scanning) return;
    this.scanning = true;
    this.scanError = null;
    try {
      const found = await api.discoverDevices();
      found.sort((a, b) => a.name.localeCompare(b.name, "pt-BR"));
      this.devices = found;
      // Drop stale statuses for devices no longer present.
      for (const serial of [...this.statuses.keys()]) {
        if (!found.some((d) => d.serial === serial)) this.statuses.delete(serial);
      }
      const remembered = localStorage.getItem(LAST_SERIAL_KEY);
      const keep = found.find((d) => d.serial === this.selectedSerial);
      const last = found.find((d) => d.serial === remembered);
      const pick = keep ?? last ?? found[0] ?? null;
      this.selectedSerial = pick?.serial ?? null;
      for (const d of found) void this.poll(d);
    } catch (e) {
      this.scanError = msg(e);
    } finally {
      this.scanning = false;
      this.hasScanned = true;
    }
  }

  select(serial: string) {
    this.selectedSerial = serial;
    localStorage.setItem(LAST_SERIAL_KEY, serial);
    const d = this.devices.find((x) => x.serial === serial);
    if (d) void this.poll(d);
  }

  async poll(device: RokuDevice) {
    if (this.#inFlight.has(device.serial)) return;
    this.#inFlight.add(device.serial);
    const prev = this.statuses.get(device.serial);
    const attempt = Date.now();
    try {
      const status = await api.getStatus(device.ip);
      this.statuses.set(device.serial, {
        status,
        fetchedAt: Date.now(),
        error: null,
        errorCount: 0,
        lastAttempt: attempt,
      });
      if (status.activeApp?.id) requestIcon(device.ip, status.activeApp.id);
      if (device.serial === this.selectedSerial) this.#updateTooltip(device, status);
    } catch (e) {
      this.statuses.set(device.serial, {
        status: prev?.status ?? null,
        fetchedAt: prev?.fetchedAt ?? 0,
        error: msg(e),
        errorCount: (prev?.errorCount ?? 0) + 1,
        lastAttempt: attempt,
      });
    } finally {
      this.#inFlight.delete(device.serial);
    }
  }

  /** Called every second: polls the selected device, and others on a slower cadence with backoff. */
  tick() {
    const t = Date.now();
    for (const d of this.devices) {
      if (d.serial === this.selectedSerial) {
        void this.poll(d);
        continue;
      }
      const entry = this.statuses.get(d.serial);
      const interval = (entry?.errorCount ?? 0) >= 3 ? OTHERS_BACKOFF_MS : OTHERS_POLL_MS;
      if (!entry || t - entry.lastAttempt >= interval) void this.poll(d);
    }
  }

  /** Starts polling + the interpolation clock. Returns a teardown function. */
  startPolling(): () => void {
    const pollId = setInterval(() => this.tick(), SELECTED_POLL_MS);
    const clockId = setInterval(() => (this.now = Date.now()), 250);
    return () => {
      clearInterval(pollId);
      clearInterval(clockId);
    };
  }

  /** Position interpolated locally while playing so the clock ticks smoothly. */
  positionOf(entry: StatusEntry | null | undefined): number | null {
    const p = entry?.status?.player;
    if (!p || p.positionMs == null) return null;
    let pos = p.positionMs;
    if (normalizeState(p.state) === "play" && !entry!.error) {
      pos += Math.max(0, this.now - entry!.fetchedAt);
    }
    if (p.durationMs != null && p.durationMs > 0) pos = Math.min(pos, p.durationMs);
    return pos;
  }

  async press(key: RokuKey) {
    const d = this.selected;
    if (!d) return;
    this.pressed = { key, at: Date.now() };
    try {
      await api.sendKey(d.ip, key);
      if (key === "Play" || key === "Home" || key === "Back" || key === "Select") {
        setTimeout(() => void this.poll(d), 300);
      }
    } catch (e) {
      toasts.push(msg(e));
    }
  }

  async sendText(text: string) {
    const d = this.selected;
    if (!d || !text) return;
    try {
      await api.sendText(d.ip, text);
    } catch (e) {
      toasts.push(msg(e));
    }
  }

  async launch(app: AppInfo) {
    const d = this.selected;
    if (!d) return;
    try {
      await api.launchApp(d.ip, app.id);
      toasts.push(`Abrindo ${app.name}…`, "info", 2000);
      setTimeout(() => void this.poll(d), 1500);
    } catch (e) {
      toasts.push(msg(e));
    }
  }

  async loadApps(force = false) {
    const d = this.selected;
    if (!d) return;
    if (!force && this.appsFor === d.serial && (this.apps.length > 0 || this.appsLoading)) return;
    this.appsFor = d.serial;
    this.appsLoading = true;
    this.appsError = null;
    try {
      const list = await api.getApps(d.ip);
      if (this.appsFor !== d.serial) return;
      this.apps = list;
    } catch (e) {
      if (this.appsFor !== d.serial) return;
      this.apps = [];
      this.appsError = msg(e);
    } finally {
      if (this.appsFor === d.serial) this.appsLoading = false;
    }
  }

  #updateTooltip(device: RokuDevice, status: DeviceStatus) {
    const app = status.activeApp?.name ?? "—";
    const p = status.player;
    const key = `${device.serial}|${status.activeApp?.id ?? ""}|${p?.state ?? ""}`;
    const t = Date.now();
    if (key === this.#lastTooltip.key && t - this.#lastTooltip.at < TOOLTIP_REFRESH_MS) return;
    this.#lastTooltip = { key, at: t };

    let text = `${device.name} — ${app}`;
    if (p && normalizeState(p.state) !== "stop") {
      text += ` ${stateSymbol(p.state)}`;
      if (p.isLive) text += " AO VIVO";
      else if (p.positionMs != null) {
        text += ` ${formatTime(p.positionMs)}`;
        if (p.durationMs && p.durationMs > 0) {
          text += ` / faltam ${formatTime(Math.max(0, p.durationMs - p.positionMs))}`;
        }
      }
    }
    api.setTrayTooltip(truncate(text, 120)).catch(() => {});
  }
}

export const remote = new RemoteStore();
