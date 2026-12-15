import { SvelteMap, SvelteSet } from "svelte/reactivity";
import * as api from "./api";
import type { ActiveTvChannel, AppInfo, DeviceStatus, KnownDevice, MediaType, RokuDevice, RokuKey, TvChannel } from "./api";
import { appLabel, formatTime, normalizeState, stateSymbol, truncate } from "./format";
import { locale, t } from "./i18n/index.svelte";
import { reportFrontend } from "./diagnostics";
import { macroRecorder } from "./macroRecorder.svelte"; // [macros]
import { realtime } from "./realtime.svelte"; // [realtime]
import { mergePushedStatus, SELECTED_POLL_MS, shouldPoll } from "./realtime-policy"; // [realtime]
import { displayName, displayNameFor, isHidden } from "./devices.svelte"; // [devices]

const LAST_SERIAL_KEY = "rokudeck:lastSerial";
const TOOLTIP_REFRESH_MS = 10_000;
const TV_CHANNEL_POLL_MS = 5000;
const WAKE_RESCAN_MS = 8000;
const WAKE_ATTEMPTS = 2;
const FAVORITES_KEY = "rokudeck:favorites";

/** Keys that repeat while held (key_down / key_up) instead of a single send_key. */
export const HOLD_KEYS: ReadonlySet<RokuKey> = new Set<RokuKey>([
  "Up", "Down", "Left", "Right", "Rev", "Fwd", "VolumeUp", "VolumeDown",
]);

export interface Favorite {
  id: string;
  name: string;
  appId: string;
  contentId: string;
  mediaType: MediaType | null;
}

export interface ActiveChannelEntry {
  serial: string;
  channel: ActiveTvChannel | null;
  fetchedAt: number;
}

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
    if (kind === "error") reportFrontend("error", `toast: ${message}`); // [diagnostics]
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
// Favorites (deep links saved in localStorage)
// ---------------------------------------------------------------------------

function loadFavorites(): Favorite[] {
  try {
    const raw = JSON.parse(localStorage.getItem(FAVORITES_KEY) ?? "[]");
    if (!Array.isArray(raw)) return [];
    return raw.filter(
      (f): f is Favorite =>
        f && typeof f.id === "string" && typeof f.name === "string" && typeof f.appId === "string" && typeof f.contentId === "string",
    );
  } catch {
    return [];
  }
}

class FavoritesStore {
  items = $state<Favorite[]>(loadFavorites());

  add(fav: Omit<Favorite, "id">) {
    const id = `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
    this.items = [...this.items, { ...fav, id }];
    this.#save();
  }

  remove(id: string) {
    this.items = this.items.filter((f) => f.id !== id);
    this.#save();
  }

  #save() {
    try {
      localStorage.setItem(FAVORITES_KEY, JSON.stringify(this.items));
    } catch {
      toasts.push(t("toast.favoritesSaveFailed"));
    }
  }
}

export const favorites = new FavoritesStore();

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
  /** Devices remembered by the backend (incl. ones that are currently off). */
  known = $state<KnownDevice[]>([]);
  /** Serials with a Wake-on-LAN in progress (waiting for the rescan). */
  waking = new SvelteSet<string>();
  /** Keys currently held down (press-and-hold buttons / keyboard). */
  held = new SvelteSet<RokuKey>();
  channels = $state<TvChannel[]>([]);
  channelsFor = $state<string | null>(null);
  channelsLoading = $state(false);
  channelsError = $state<string | null>(null);
  /** Live TV channel/program of the selected device, when it is on the tuner input. */
  activeChannel = $state<ActiveChannelEntry | null>(null);

  selected = $derived(this.devices.find((d) => d.serial === this.selectedSerial) ?? null);
  selectedEntry = $derived(this.selectedSerial ? (this.statuses.get(this.selectedSerial) ?? null) : null);
  /** Known devices that did not answer the last discovery. */
  offline = $derived(
    this.known
      .filter((k) => !this.devices.some((d) => d.serial === k.serial))
      .sort((a, b) => displayName(a).localeCompare(displayName(b), locale())),
  );
  selectedOffline = $derived(this.selected ? null : (this.offline.find((k) => k.serial === this.selectedSerial) ?? null));
  onLiveTv = $derived(this.selectedEntry?.status?.activeApp?.id === api.LIVE_TV_APP_ID);
  /** Active channel info for the selected device, only while it is on live TV. */
  liveChannel = $derived(
    this.onLiveTv && this.activeChannel?.serial === this.selectedSerial ? this.activeChannel.channel : null,
  );

  #inFlight = new Set<string>();
  #lastTooltip = { key: "", at: 0 };
  #rescan = false;
  #channelInFlight = false;
  #lastChannelAttempt = 0;
  /** ip + pending key_down promise per held key, so key_up goes to the same device after key_down. */
  #holds = new Map<RokuKey, { ip: string; down: Promise<boolean> }>();

  async discover() {
    if (this.scanning) {
      this.#rescan = true;
      return;
    }
    this.scanning = true;
    this.scanError = null;
    try {
      const [found, known] = await Promise.all([
        api.discoverDevices(),
        api.getKnownDevices().catch(() => null),
      ]);
      found.sort((a, b) => displayName(a).localeCompare(displayName(b), locale()));
      this.devices = found;
      if (known) this.known = known;
      for (const d of found) if (this.waking.has(d.serial)) this.waking.delete(d.serial);
      // Drop stale statuses for devices no longer present.
      for (const serial of [...this.statuses.keys()]) {
        if (!found.some((d) => d.serial === serial)) this.statuses.delete(serial);
      }
      // Prefer: current selection (online or a known-offline one the user clicked), the remembered
      // serial if it is online, any online device, then the remembered/first offline one.
      const remembered = localStorage.getItem(LAST_SERIAL_KEY);
      const offline = this.offline;
      const keep =
        found.find((d) => d.serial === this.selectedSerial) ?? offline.find((k) => k.serial === this.selectedSerial);
      const last = found.find((d) => d.serial === remembered);
      const shown = (d: { serial: string }) => !isHidden(d.serial); // [devices] hidden ones are not auto-picked
      const pick =
        keep ?? last ?? found.find(shown) ?? offline.find((k) => k.serial === remembered) ?? offline.find(shown) ?? null;
      this.selectedSerial = pick?.serial ?? null;
      for (const d of found) void this.poll(d);
    } catch (e) {
      this.scanError = msg(e);
    } finally {
      this.scanning = false;
      this.hasScanned = true;
    }
    if (this.#rescan) {
      this.#rescan = false;
      void this.discover();
    }
  }

  /** Wake-on-LAN, then rediscover (twice, ~8s apart) until the device shows up. */
  async wake(serial: string) {
    if (this.waking.has(serial)) return;
    const name = displayNameFor(serial, this.known.find((k) => k.serial === serial)?.name ?? "TV"); // [devices]
    this.waking.add(serial);
    try {
      await api.wakeDevice(serial);
      toasts.push(t("toast.wakeSent", { name }), "info", 3000);
    } catch (e) {
      this.waking.delete(serial);
      toasts.push(msg(e));
      return;
    }
    for (let i = 0; i < WAKE_ATTEMPTS && this.waking.has(serial); i++) {
      await new Promise((r) => setTimeout(r, WAKE_RESCAN_MS));
      await this.discover();
    }
    if (this.waking.has(serial)) {
      this.waking.delete(serial);
      toasts.push(t("toast.wakeNoResponse", { name }));
    }
  }

  select(serial: string) {
    if (serial !== this.selectedSerial) this.releaseAll();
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
      if (device.serial === this.selectedSerial) {
        this.#updateTooltip(device, status);
        if (status.activeApp?.id === api.LIVE_TV_APP_ID) void this.pollActiveChannel();
      }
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

  /**
   * Called every second: polls the selected device, and others on a slower cadence with backoff.
   * [realtime] While ECP-2 pushes the selected device's changes, it is polled every ~5s instead.
   */
  tick() {
    const t = Date.now();
    for (const d of this.devices) {
      if (d.serial !== this.selectedSerial && isHidden(d.serial)) continue; // [devices] hidden devices are not shown, so not polled here
      const entry = this.statuses.get(d.serial);
      const go = shouldPoll({
        selected: d.serial === this.selectedSerial,
        realtime: realtime.isActive(d.serial),
        lastAttempt: entry?.lastAttempt,
        errorCount: entry?.errorCount ?? 0,
        now: t,
      });
      if (go) void this.poll(d);
    }
  }

  /** [realtime] Applies a status pushed by ECP-2 (same shape as `get_status`). */
  applyPushedStatus(serial: string, pushed: DeviceStatus) {
    const device = this.devices.find((d) => d.serial === serial);
    if (!device) return;
    const prev = this.statuses.get(serial);
    const status = mergePushedStatus(prev?.status, pushed);
    const now = Date.now();
    this.statuses.set(serial, { status, fetchedAt: now, error: null, errorCount: 0, lastAttempt: prev?.lastAttempt ?? now });
    if (status.activeApp?.id) requestIcon(device.ip, status.activeApp.id);
    if (serial === this.selectedSerial) {
      this.#updateTooltip(device, status);
      if (status.activeApp?.id === api.LIVE_TV_APP_ID) void this.pollActiveChannel(true);
    }
  }

  /** Fetches the live TV channel of the selected device (throttled to ~5s unless forced). */
  async pollActiveChannel(force = false) {
    const d = this.selected;
    if (!d || this.#channelInFlight) return;
    const t = Date.now();
    const sameDevice = this.activeChannel?.serial === d.serial;
    if (!force && sameDevice && t - this.#lastChannelAttempt < TV_CHANNEL_POLL_MS) return;
    this.#channelInFlight = true;
    this.#lastChannelAttempt = t;
    try {
      const channel = await api.getActiveTvChannel(d.ip);
      if (this.selectedSerial === d.serial) this.activeChannel = { serial: d.serial, channel, fetchedAt: Date.now() };
    } catch {
      // Keep the last known value; the status poll already surfaces connectivity errors.
    } finally {
      this.#channelInFlight = false;
    }
  }

  /** Starts polling + the interpolation clock. Returns a teardown function. */
  startPolling(): () => void {
    const pollId = setInterval(() => this.tick(), SELECTED_POLL_MS);
    const clockId = setInterval(() => (this.now = Date.now()), 250);
    const stopRealtime = realtime.start((serial, status) => this.applyPushedStatus(serial, status)); // [realtime]
    return () => {
      clearInterval(pollId);
      clearInterval(clockId);
      stopRealtime(); // [realtime]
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
    macroRecorder.capture({ kind: "key", key }); // [macros]
    try {
      await api.sendKey(d.ip, key);
      if (key === "Play" || key === "Home" || key === "Back" || key === "Select") {
        setTimeout(() => void this.poll(d), 300);
      }
    } catch (e) {
      toasts.push(msg(e));
    }
  }

  /** Press-and-hold start: sends key_down once (no-op if already held). */
  holdStart(key: RokuKey) {
    const d = this.selected;
    if (!d || this.#holds.has(key)) return;
    this.held.add(key);
    // [macros] A held key is recorded as a single press (repeats while held are not replayed).
    macroRecorder.capture({ kind: "key", key });
    const down = api.keyDown(d.ip, key).then(
      () => true,
      (e) => {
        toasts.push(msg(e));
        return false;
      },
    );
    this.#holds.set(key, { ip: d.ip, down });
  }

  /** Press-and-hold end: sends key_up exactly once, after the matching key_down completed. */
  holdEnd(key: RokuKey) {
    const h = this.#holds.get(key);
    if (!h) return;
    this.#holds.delete(key);
    this.held.delete(key);
    void h.down.then((ok) => {
      // key_down failed: nothing to release.
      if (ok) api.keyUp(h.ip, key).catch((e) => toasts.push(msg(e)));
    });
  }

  /** Releases every held key (window blur, tab hidden, device change). */
  releaseAll() {
    for (const key of [...this.#holds.keys()]) this.holdEnd(key);
  }

  async sendText(text: string) {
    const d = this.selected;
    if (!d || !text) return;
    macroRecorder.capture({ kind: "text", text }); // [macros]
    try {
      await api.sendText(d.ip, text);
    } catch (e) {
      toasts.push(msg(e));
    }
  }

  async launch(app: AppInfo) {
    const d = this.selected;
    if (!d) return;
    macroRecorder.capture({ kind: "launchApp", appId: app.id, appName: app.name }); // [macros]
    try {
      await api.launchApp(d.ip, app.id);
      toasts.push(t("toast.opening", { name: app.name }), "info", 2000);
      setTimeout(() => void this.poll(d), 1500);
    } catch (e) {
      toasts.push(msg(e));
    }
  }

  async search(keyword: string, providerId: string | null, launch: boolean) {
    const d = this.selected;
    if (!d || !keyword.trim()) return;
    macroRecorder.capture({ kind: "searchKeyword", keyword: keyword.trim(), providerId, launch }); // [macros]
    try {
      await api.searchBrowse(d.ip, keyword.trim(), providerId, launch);
      toasts.push(t("toast.searching", { term: truncate(keyword.trim(), 40) }), "info", 2000);
      setTimeout(() => void this.poll(d), 1500);
    } catch (e) {
      toasts.push(msg(e));
    }
  }

  async launchContent(appId: string, contentId: string, mediaType: MediaType | null, label?: string) {
    const d = this.selected;
    if (!d) return false;
    try {
      await api.launchContent(d.ip, appId, contentId, mediaType);
      toasts.push(t("toast.opening", { name: label ? truncate(label, 40) : t("toast.content") }), "info", 2000);
      setTimeout(() => void this.poll(d), 1500);
      return true;
    } catch (e) {
      toasts.push(msg(e));
      return false;
    }
  }

  async loadChannels(force = false) {
    const d = this.selected;
    if (!d || !d.isTv) return;
    if (!force && this.channelsFor === d.serial && (this.channels.length > 0 || this.channelsLoading)) return;
    this.channelsFor = d.serial;
    this.channelsLoading = true;
    this.channelsError = null;
    try {
      const list = await api.getTvChannels(d.ip);
      if (this.channelsFor !== d.serial) return;
      this.channels = list;
    } catch (e) {
      if (this.channelsFor !== d.serial) return;
      this.channels = [];
      this.channelsError = msg(e);
    } finally {
      if (this.channelsFor === d.serial) this.channelsLoading = false;
    }
  }

  async tuneChannel(channel: TvChannel) {
    const d = this.selected;
    if (!d) return;
    macroRecorder.capture({ kind: "tuneChannel", channel: channel.number }); // [macros]
    try {
      await api.launchTvChannel(d.ip, channel.number);
      toasts.push(t("toast.tuning", { number: channel.number, name: channel.name }), "info", 2000);
      setTimeout(() => {
        void this.poll(d);
        void this.pollActiveChannel(true);
      }, 1500);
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

  /** [devices] After forget_device: drop it from the known list and leave it if it was selected while offline. */
  forgotten(serial: string) {
    this.known = this.known.filter((k) => k.serial !== serial);
    if (this.selectedSerial === serial && !this.devices.some((d) => d.serial === serial)) {
      this.selectedSerial = this.devices.find((d) => !isHidden(d.serial))?.serial ?? this.offline[0]?.serial ?? null;
    }
  }

  #updateTooltip(device: RokuDevice, status: DeviceStatus) {
    const app = appLabel(status.activeApp) ?? "—";
    const p = status.player;
    const key = `${device.serial}|${displayName(device)}|${status.activeApp?.id ?? ""}|${p?.state ?? ""}|${locale()}`;
    const nowMs = Date.now();
    if (key === this.#lastTooltip.key && nowMs - this.#lastTooltip.at < TOOLTIP_REFRESH_MS) return;
    this.#lastTooltip = { key, at: nowMs };

    let text = `${displayName(device)} — ${app}`; // [devices]
    if (p && normalizeState(p.state) !== "stop") {
      text += ` ${stateSymbol(p.state)}`;
      if (p.isLive) text += ` ${t("common.live")}`;
      else if (p.positionMs != null) {
        text += ` ${formatTime(p.positionMs)}`;
        if (p.durationMs && p.durationMs > 0) {
          text += ` / ${t("common.remaining", { time: formatTime(Math.max(0, p.durationMs - p.positionMs)) })}`;
        }
      }
    }
    api.setTrayTooltip(truncate(text, 120)).catch(() => {});
  }
}

export const remote = new RemoteStore();
