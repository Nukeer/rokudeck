import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Settings, SettingsPatch } from "./settings.svelte";
import type { ScheduleAction, ScheduleRule } from "./schedules.svelte"; // [schedules]
import { DEFAULT_BINDINGS } from "./shortcut-defaults";
import { mockClearUsageHistory, mockUsageCsvPath, mockUsageHistory } from "./history-mock"; // [history]
import { mockEnsureToken, mockIntegrationsStatus, mockTestMqtt, mockToken } from "./integrations-mock"; // [integrations]

export interface RokuDevice {
  ip: string;
  serial: string;
  name: string;
  model: string;
  isTv: boolean;
  powerMode: string;
}

export interface AppInfo {
  id: string;
  name: string;
  kind: string;
  version: string;
}

export interface PlayerInfo {
  state: string;
  positionMs: number | null;
  durationMs: number | null;
  isLive: boolean;
  title: string | null;
}

export interface DeviceStatus {
  activeApp: AppInfo | null;
  player: PlayerInfo | null;
  powerMode: string | null;
  limited: boolean;
}

export interface TvChannel {
  number: string;
  name: string;
  kind: string;
  hidden: boolean;
}

export interface ActiveTvChannel {
  number: string;
  name: string;
  programTitle: string | null;
  programDescription: string | null;
  programRating: string | null;
  signalQuality: number | null;
}

export interface KnownDevice {
  serial: string;
  name: string;
  model: string;
  isTv: boolean;
  lastIp: string;
  macs: string[];
  /** Unix seconds. */
  lastSeen: number;
}

/** Registration result of one global shortcut (src-tauri/src/shortcuts.rs). */
export interface ShortcutStatus {
  action: string;
  accelerator: string;
  ok: boolean;
  /** Translated message when registration failed. */
  error: string | null;
}

/** Real OS state of "start with Windows" (src-tauri/src/autostart.rs). */
export interface AutostartStatus {
  osEnabled: boolean;
  error: string | null;
}

// [sleepTimer] timer de desligar (src-tauri/src/sleep_timer.rs)
export type KeyAction = "powerOff" | "home";
export type SleepTimerMode = { kind: "minutes"; minutes: number } | { kind: "endOfVideo" };
export interface SleepTimer {
  serial: string;
  deviceName: string;
  mode: SleepTimerMode;
  /** Unix ms; null for endOfVideo while the duration is unknown. */
  endsAt: number | null;
  action: KeyAction;
  /** Unix ms. */
  startedAt: number;
}
export interface SleepTimerWarning {
  serial: string;
  deviceName: string;
  secondsLeft: number;
}
export interface SleepTimerFired {
  serial: string;
  deviceName: string;
  action: KeyAction;
  ok: boolean;
}
/** A minutes timer that ran out while RokuDeck was closed (it is not fired retroactively). */
export interface ExpiredSleepTimer {
  serial: string;
  deviceName: string;
  /** Unix ms. */
  endsAt: number;
}
export const SLEEP_TIMER_CHANGED_EVENT = "sleep-timer-changed";
export const SLEEP_TIMER_WARNING_EVENT = "sleep-timer-warning";
export const SLEEP_TIMER_FIRED_EVENT = "sleep-timer-fired";

// [parental] controle parental (src-tauri/src/parental.rs)
export interface ParentalUsage {
  serial: string;
  deviceName: string;
  appId: string;
  appName: string;
  secondsToday: number;
  limitSecs: number;
}
export interface ParentalLimitReached {
  serial: string;
  deviceName: string;
  appName: string;
}
export const PARENTAL_USAGE_CHANGED_EVENT = "parental-usage-changed";
export const PARENTAL_LIMIT_REACHED_EVENT = "parental-limit-reached";

// [integrations] API local + MQTT (src-tauri/src/integrations/)
export type ServiceState = "off" | "starting" | "running" | "error";
export interface ServiceStatus {
  state: ServiceState;
  /** API: "127.0.0.1:8765"; MQTT: "broker:1883". */
  address: string | null;
  /** Localized text when `state` is "error". */
  error: string | null;
}
export interface IntegrationsStatus {
  localApi: ServiceStatus;
  mqtt: ServiceStatus;
}
export const INTEGRATIONS_STATUS_EVENT = "integrations-status";

// [history] histórico de uso (src-tauri/src/history.rs)
/** Time one app was open on one TV on one local day. */
export interface UsageRow {
  /** Local "YYYY-MM-DD". */
  day: string;
  serial: string;
  deviceName: string;
  appId: string;
  appName: string;
  seconds: number;
  /** Part of `seconds` with the player playing. */
  playingSeconds: number;
}

// [schedules] agendamentos (src-tauri/src/schedules.rs)
/** One execution of a schedule on one device (history + `schedule-ran` event). */
export interface ScheduleRun {
  ruleId: string;
  ruleName: string;
  serial: string;
  deviceName: string;
  action: ScheduleAction;
  ok: boolean;
  /** Translated message when it failed. */
  error?: string;
  /** Unix ms. */
  at: number;
  /** True for "Testar agora". */
  manual: boolean;
}
export interface NextScheduleRun {
  ruleId: string;
  ruleName: string;
  /** Unix ms. */
  at: number;
}
export const SCHEDULE_RAN_EVENT = "schedule-ran";
// [updater] auto-update (src-tauri/src/updater.rs)
export interface UpdateInfo {
  version: string;
  currentVersion: string;
  /** RFC 3339, when latest.json has it. */
  date: string | null;
  notes: string | null;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}

// [macros] macros de teclas (src-tauri/src/macros.rs)
export type MacroStep =
  | { kind: "key"; key: RokuKey }
  | { kind: "text"; text: string }
  | { kind: "launchApp"; appId: string; appName: string }
  | { kind: "tuneChannel"; channel: string }
  | { kind: "wait"; ms: number }
  | { kind: "searchKeyword"; keyword: string; providerId?: string | null; launch?: boolean };
export type MacroStepKind = MacroStep["kind"];
export interface Macro {
  id: string;
  name: string;
  steps: MacroStep[];
  /** Default pause between two action steps (ms). */
  delayMs: number;
}
/** Sent before each step (`step` starts at 1). */
export interface MacroProgress {
  macroId: string;
  serial: string;
  step: number;
  total: number;
}
export interface MacroFinished {
  macroId: string;
  macroName: string;
  serial: string;
  deviceName: string;
  ok: boolean;
  cancelled: boolean;
  /** Translated message when it failed or was cancelled. */
  error?: string;
  /** Who started the run (Windows notification only for "shortcut"). */
  origin: "ui" | "schedule" | "shortcut" | "api";
}
export interface RunningMacro {
  serial: string;
  macroId: string;
}
export const MACRO_PROGRESS_EVENT = "macro-progress";
export const MACRO_FINISHED_EVENT = "macro-finished";

// [realtime] eventos em tempo real via ECP-2 (src-tauri/src/ecp2.rs)
/** Connection to one device (mirrors `RealtimeStatus` in ecp2.rs). */
export interface RealtimeStatus {
  serial: string;
  name: string;
  state: import("./realtime-policy").RealtimeConnState;
  /** Consecutive failed attempts (0 while connected). */
  failures: number;
}
/** Payload of `device-status-changed`: same `DeviceStatus` as `get_status`, pushed by the TV. */
export interface DeviceStatusPush {
  serial: string;
  status: DeviceStatus;
}
/** Full list of `RealtimeStatus` (empty when the option is off). */
export const REALTIME_STATUS_EVENT = "realtime-status-changed";
export const DEVICE_STATUS_EVENT = "device-status-changed";

export const UPDATE_AVAILABLE_EVENT = "update-available";
export const UPDATE_PROGRESS_EVENT = "update-progress";

export type MediaType =
  | "movie" | "episode" | "season" | "series" | "shortFormVideo" | "tvSpecial" | "live" | "special";

/** App id of the live TV tuner input on Roku TVs. */
export const LIVE_TV_APP_ID = "tvinput.dtv";

export type RokuKey =
  | "Home" | "Rev" | "Fwd" | "Play" | "Select" | "Left" | "Right" | "Down" | "Up" | "Back"
  | "InstantReplay" | "Info" | "Backspace" | "Search" | "Enter" | "FindRemote"
  | "VolumeDown" | "VolumeMute" | "VolumeUp" | "PowerOff" | "PowerOn" | "Power"
  | "ChannelUp" | "ChannelDown" | "InputTuner"
  | "InputHDMI1" | "InputHDMI2" | "InputHDMI3" | "InputHDMI4" | "InputAV1";

/** True when running inside the Tauri webview; false in a plain browser (`npm run dev`). */
export const isTauri =
  typeof window !== "undefined" && (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ !== undefined;

function errorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(errorMessage(e));
  }
}

// ---------------------------------------------------------------------------
// Dev-only mock (plain browser, no Tauri backend)
// ---------------------------------------------------------------------------

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const mockStart = Date.now();
const mockPlayState = { playing: true, offsetMs: 42 * 60_000 + 10_000, since: mockStart };

function mockPosition(): number {
  return mockPlayState.playing
    ? mockPlayState.offsetMs + (Date.now() - mockPlayState.since)
    : mockPlayState.offsetMs;
}

const mockApps: AppInfo[] = [
  { id: "12", name: "Netflix", kind: "appl", version: "5.2" },
  { id: "837", name: "YouTube", kind: "appl", version: "2.1" },
  { id: "13", name: "Prime Video", kind: "appl", version: "14.0" },
  { id: "291097", name: "Disney+", kind: "appl", version: "1.9" },
  { id: "61322", name: "Max", kind: "appl", version: "50.1" },
  { id: "2285", name: "Globoplay", kind: "appl", version: "4.4" },
  { id: "22297", name: "Spotify", kind: "appl", version: "3.0" },
  { id: "tvinput.hdmi1", name: "HDMI 1", kind: "tvin", version: "1.0" },
  { id: "tvinput.dtv", name: "TV ao vivo", kind: "tvin", version: "1.0" },
];
const mockColors: Record<string, string> = {
  "12": "#e50914", "837": "#ff0000", "13": "#00a8e1", "291097": "#113ccf",
  "61322": "#002be7", "2285": "#f24f00", "22297": "#1db954", "tvinput.hdmi1": "#52525b",
  "tvinput.dtv": "#0f766e",
};

const mockDevices: RokuDevice[] = [
  { ip: "192.168.0.42", serial: "X00000AAAA01", name: "Sala", model: "TCL 55\" Roku TV", isTv: true, powerMode: "PowerOn" },
  { ip: "192.168.0.57", serial: "X00000BBBB02", name: "Quarto", model: "Roku Express 4K+", isTv: false, powerMode: "PowerOn" },
];

const mockTvIp = mockDevices[0].ip;
const mockBoxIp = mockDevices[1].ip;
const mockHome: AppInfo = { id: "", name: "Início", kind: "menu", version: "" };

/** A TV that was seen before but is currently off (not answering discovery). */
const mockOffline: RokuDevice = {
  ip: "192.168.0.63", serial: "X00000CCCC03", name: "Escritório", model: "Roku TV 43\"", isTv: true, powerMode: "Ready",
};
const mockWoken = { at: 0 };

const mockKnown: KnownDevice[] = [...mockDevices, mockOffline].map((d, i) => ({
  serial: d.serial,
  name: d.name,
  model: d.model,
  isTv: d.isTv,
  lastIp: d.ip,
  macs: [`aa:bb:cc:dd:ee:0${i + 1}`],
  lastSeen: Math.floor(Date.now() / 1000) - (d === mockOffline ? 3 * 86400 : 60),
}));

const mockChannels: TvChannel[] = [
  { number: "2.1", name: "TV Cultura", kind: "air-digital", hidden: false },
  { number: "4.1", name: "SBT", kind: "air-digital", hidden: false },
  { number: "5.1", name: "Globo", kind: "air-digital", hidden: false },
  { number: "7.1", name: "Record", kind: "air-digital", hidden: false },
  { number: "9.1", name: "RedeTV!", kind: "air-digital", hidden: false },
  { number: "11.1", name: "Gazeta", kind: "air-digital", hidden: false },
  { number: "13.1", name: "Band", kind: "air-digital", hidden: false },
  { number: "13.2", name: "BandNews", kind: "air-digital", hidden: true },
  { number: "21.1", name: "Canal Shop", kind: "air-digital", hidden: true },
];
const mockTuned = { number: "5.1" };

const mockPrograms: Record<string, Omit<ActiveTvChannel, "number" | "name">> = {
  "5.1": {
    programTitle: "Jornal Hoje",
    programDescription:
      "As principais notícias do Brasil e do mundo, com reportagens especiais, previsão do tempo e o resumo do esporte do dia.",
    programRating: "L",
    signalQuality: 82,
  },
  "7.1": { programTitle: "Balanço Geral", programDescription: null, programRating: "12", signalQuality: 64 },
};

// Settings in dev mock mode live in localStorage; "auto" follows navigator.language.
const MOCK_SETTINGS_KEY = "rokudeck:mockSettings";
const MOCK_EXPIRED_TIMER_KEY = "rokudeck:mockExpiredTimer";
const MOCK_LANGUAGES = ["auto", "pt-BR", "en"];
const MOCK_THEMES = ["system", "dark", "light"]; // [theme]

function isObject(v: unknown): v is Record<string, unknown> {
  return v != null && typeof v === "object" && !Array.isArray(v);
}

/** JSON Merge Patch (RFC 7396), same semantics as the Rust backend. */
function mergePatch(base: unknown, patch: unknown): unknown {
  if (!isObject(patch)) return patch;
  const out: Record<string, unknown> = isObject(base) ? { ...base } : {};
  for (const [k, v] of Object.entries(patch)) {
    if (v === null) delete out[k];
    else out[k] = mergePatch(out[k], v);
  }
  return out;
}

function mockSettings(): Record<string, unknown> {
  try {
    const raw = JSON.parse(localStorage.getItem(MOCK_SETTINGS_KEY) ?? "{}");
    const s = isObject(raw) ? raw : {};
    return {
      ...s,
      language: MOCK_LANGUAGES.includes(s.language as string) ? s.language : "auto",
      theme: MOCK_THEMES.includes(s.theme as string) ? s.theme : "system", // [theme]
    };
  } catch {
    return { language: "auto", theme: "system" };
  }
}

// [sleepTimer] / [parental] backend events: Tauri events, or window events emitted by the mock.
const MOCK_EVENT = "rokudeck:mock-event";

function mockEmit(name: string, payload: unknown) {
  window.dispatchEvent(new CustomEvent(MOCK_EVENT, { detail: { name, payload } }));
}

/** Subscribes to a backend event (also works in dev mock mode). Returns an unsubscribe function. */
export function onBackendEvent<T>(name: string, handler: (payload: T) => void): () => void {
  if (isTauri) {
    let unlisten: (() => void) | null = null;
    let disposed = false;
    void listen<T>(name, (e) => handler(e.payload)).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }
  const h = (e: Event) => {
    const detail = (e as CustomEvent<{ name: string; payload: T }>).detail;
    if (detail?.name === name) handler(detail.payload);
  };
  window.addEventListener(MOCK_EVENT, h);
  return () => window.removeEventListener(MOCK_EVENT, h);
}

// [sleepTimer] mock: timers in memory; endOfVideo follows the mock video on the "Quarto" box.
const mockTimers = new Map<string, { timer: SleepTimer; handles: ReturnType<typeof setTimeout>[] }>();
const mockTimerList = () =>
  [...mockTimers.values()].map((e) => ({ ...e.timer })).sort((a, b) => a.deviceName.localeCompare(b.deviceName));

function mockCancelTimer(serial: string): boolean {
  const e = mockTimers.get(serial);
  if (!e) return false;
  e.handles.forEach(clearTimeout);
  mockTimers.delete(serial);
  return true;
}

function mockStartTimer(serial: string, mode: SleepTimerMode): SleepTimer {
  const cfg = (mockSettings().sleepTimer ?? {}) as { enabled?: boolean; action?: KeyAction; warnBeforeSecs?: number };
  if (cfg.enabled === false) throw new Error("O timer de desligar está desativado nas Configurações");
  if (mode.kind === "minutes" && !(mode.minutes >= 1 && mode.minutes <= 1440)) {
    throw new Error("Timer de desligar: escolha de 1 a 1440 minutos");
  }
  const device = mockKnown.find((d) => d.serial === serial);
  if (!device) throw new Error(`Dispositivo desconhecido: ${serial}`);
  mockCancelTimer(serial);
  const now = Date.now();
  const action = cfg.action ?? "powerOff";
  const warn = cfg.warnBeforeSecs ?? 60;
  let endsAt: number | null = null;
  if (mode.kind === "minutes") endsAt = now + mode.minutes * 60_000;
  else if (device.lastIp === mockBoxIp && mockPlayState.playing) endsAt = now + Math.max(0, 2 * 3600_000 + 1000 - mockPosition());
  const timer: SleepTimer = { serial, deviceName: device.name, mode, endsAt, action, startedAt: now };
  const handles: ReturnType<typeof setTimeout>[] = [];
  if (endsAt != null) {
    const ms = endsAt - now;
    if (warn > 0 && ms > warn * 1000) {
      handles.push(setTimeout(() => mockEmit(SLEEP_TIMER_WARNING_EVENT, { serial, deviceName: device.name, secondsLeft: warn }), ms - warn * 1000));
    }
    handles.push(
      setTimeout(() => {
        console.info("[mock] sleep timer fired", { serial, key: action === "home" ? "Home" : "PowerOff" });
        mockTimers.delete(serial);
        mockEmit(SLEEP_TIMER_FIRED_EVENT, { serial, deviceName: device.name, action, ok: true });
        mockEmit(SLEEP_TIMER_CHANGED_EVENT, mockTimerList());
      }, ms),
    );
  }
  mockTimers.set(serial, { timer, handles });
  mockEmit(SLEEP_TIMER_CHANGED_EVENT, mockTimerList());
  return { ...timer };
}

// [parental] mock: usage derived from the rules in the mock settings; Netflix on "Quarto" keeps counting.
const mockUsageReset = new Map<string, number>();

function mockParentalUsage(): ParentalUsage[] {
  const p = (mockSettings().parental ?? {}) as {
    rules?: { serial: string; appId: string; appName: string; dailyMinutes: number; enabled: boolean }[];
  };
  const rules = (p.rules ?? []).filter((r) => r.enabled);
  const out: ParentalUsage[] = [];
  for (const d of mockKnown) {
    const applicable = rules.filter((r) => r.serial === "*" || r.serial === d.serial);
    for (const appId of new Set(applicable.map((r) => r.appId))) {
      const forApp = applicable.filter((r) => r.appId === appId);
      const specific = forApp.filter((r) => r.serial === d.serial);
      const rule = (specific.length ? specific : forApp).reduce((a, b) => (b.dailyMinutes < a.dailyMinutes ? b : a));
      const key = `${d.serial}|${appId}`;
      const limitSecs = rule.dailyMinutes * 60;
      const resetAt = mockUsageReset.get(key);
      const counting = d.lastIp === mockBoxIp && appId === "12";
      const since = resetAt ?? (counting ? mockStart - 25 * 60_000 : null);
      const secondsToday =
        since != null ? (counting ? Math.floor((Date.now() - since) / 1000) : 0) : Math.floor(limitSecs * ((appId.length % 3) + 1) * 0.2);
      out.push({ serial: d.serial, deviceName: d.name, appId, appName: rule.appName || appId, secondsToday, limitSecs });
    }
  }
  return out.sort((a, b) => a.deviceName.localeCompare(b.deviceName) || a.appName.localeCompare(b.appName));
}

// [macros] mock: runs the steps with timers (logged to the console), one run per device.
const mockMacroRuns = new Map<string, { macroId: string; cancel: () => void }>();

function mockRunMacro(macroId: string, serial: string, origin: MacroFinished["origin"] = "ui"): Promise<void> {
  const cfg = (mockSettings().macros ?? {}) as { enabled?: boolean; items?: Macro[] };
  const en = !navigator.language.toLowerCase().startsWith("pt");
  if (!cfg.enabled) throw new Error(en ? "Macros are turned off in Settings" : "As macros estão desativadas nas Configurações");
  const mac = (cfg.items ?? []).find((m) => m.id === macroId);
  if (!mac) throw new Error(`Macro não encontrada: ${macroId}`);
  const device = mockKnown.find((d) => d.serial === serial);
  if (!device) throw new Error(`Dispositivo desconhecido: ${serial}`);
  if (mockMacroRuns.has(serial)) {
    throw new Error(`Já há uma macro em execução em ${device.name}; cancele-a antes`);
  }
  let cancelled = false;
  let wake: (() => void) | null = null;
  mockMacroRuns.set(serial, {
    macroId,
    cancel: () => {
      cancelled = true;
      wake?.();
    },
  });
  const pause = (ms: number) =>
    new Promise<void>((r) => {
      const id = setTimeout(r, ms);
      wake = () => {
        clearTimeout(id);
        r();
      };
    });
  return (async () => {
    const total = mac.steps.length;
    for (let i = 0; i < total && !cancelled; i++) {
      const step = mac.steps[i];
      const prev = mac.steps[i - 1];
      if (i > 0 && step.kind !== "wait" && prev.kind !== "wait") await pause(mac.delayMs);
      if (cancelled) break;
      mockEmit(MACRO_PROGRESS_EVENT, { macroId, serial, step: i + 1, total } satisfies MacroProgress);
      if (step.kind === "wait") await pause(step.ms);
      else console.info(`[mock] macro step ${i + 1}/${total}`, step);
    }
    mockMacroRuns.delete(serial);
    const finished: MacroFinished = {
      macroId, macroName: mac.name, serial, deviceName: device.name, ok: !cancelled, cancelled, origin,
      ...(cancelled ? { error: en ? "Macro cancelled" : "Macro cancelada" } : {}),
    };
    mockEmit(MACRO_FINISHED_EVENT, finished);
    if (cancelled) throw new Error(finished.error);
  })();
}

// [schedules] mock: "Testar agora" runs instantly (power on takes ~1.5 s); the offline TV
// ("Escritório") only answers power on, and the "Quarto" box cannot tune channels.
const mockScheduleHistory: ScheduleRun[] = [];

function mockScheduleRules(): { enabled: boolean; rules: ScheduleRule[] } {
  const s = (mockSettings().schedules ?? {}) as { enabled?: boolean; rules?: ScheduleRule[] };
  return { enabled: s.enabled === true, rules: s.rules ?? [] };
}

async function mockRunSchedule(ruleId: string): Promise<ScheduleRun[]> {
  const rule = mockScheduleRules().rules.find((r) => r.id === ruleId);
  if (!rule) throw new Error("Agendamento não encontrado");
  if (rule.action.kind === "powerOn") await sleep(1500);
  const targets =
    rule.serial === "*"
      ? mockKnown.filter((d) => d.isTv || rule.action.kind !== "tuneChannel")
      : mockKnown.filter((d) => d.serial === rule.serial);
  const at = Date.now();
  const name = rule.name.trim() || rule.id;
  // [macros] "runMacro" waits for the mock macro (same rules as `run_macro`; deleted macro → clear error).
  const runMacroOn = async (serial: string): Promise<string | undefined> => {
    if (rule.action.kind !== "runMacro") return undefined;
    const { macroId, macroName } = rule.action;
    const exists = ((mockSettings().macros as { items?: Macro[] } | undefined)?.items ?? []).some((m) => m.id === macroId);
    if (!exists) return `A macro "${macroName.trim() || macroId}" não existe mais (foi excluída?); edite o agendamento`;
    try {
      await mockRunMacro(macroId, serial, "schedule");
      return undefined;
    } catch (e) {
      return e instanceof Error ? e.message : String(e);
    }
  };
  const macroErrors = await Promise.all(targets.map((d) => runMacroOn(d.serial)));
  const runs: ScheduleRun[] = targets.length
    ? targets.map((d, i) => {
        let error: string | undefined = macroErrors[i];
        if (rule.action.kind === "tuneChannel" && !d.isTv) error = `"${d.name}" não é uma TV: não dá para sintonizar canais`;
        else if (d.serial === mockOffline.serial && rule.action.kind !== "powerOn") error = "TV não respondeu";
        return { ruleId: rule.id, ruleName: name, serial: d.serial, deviceName: d.name, action: rule.action, ok: !error, error, at, manual: true };
      })
    : [{ ruleId: rule.id, ruleName: name, serial: rule.serial, deviceName: rule.serial, action: rule.action, ok: false, error: "Nenhum dispositivo conhecido para este agendamento", at, manual: true }];
  for (const run of runs) {
    console.info("[mock] schedule ran", run);
    mockScheduleHistory.unshift(run);
    mockEmit(SCHEDULE_RAN_EVENT, run);
  }
  mockScheduleHistory.splice(20);
  return runs;
}

/** Same rules as `next_runs` in schedules.rs: the next 5 runs strictly after now. */
function mockNextScheduleRuns(): NextScheduleRun[] {
  const { enabled, rules } = mockScheduleRules();
  if (!enabled) return [];
  const now = new Date();
  const out: NextScheduleRun[] = [];
  for (const r of rules.filter((r) => r.enabled)) {
    const [h, m] = r.time.split(":").map(Number);
    let found = 0;
    for (let d = 0; d <= 35 && found < 5; d++) {
      const at = new Date(now.getFullYear(), now.getMonth(), now.getDate() + d, h, m);
      if (at > now && r.days.includes(at.getDay())) {
        out.push({ ruleId: r.id, ruleName: r.name.trim() || r.id, at: at.getTime() });
        found++;
      }
    }
  }
  return out.sort((a, b) => a.at - b.at || a.ruleName.localeCompare(b.ruleName)).slice(0, 5);
}

// [updater] mock: a newer version is "published"; installing fakes a download, then reloads.
const MOCK_APP_VERSION = "0.1.0";
const mockUpdate: UpdateInfo = {
  version: "0.2.0",
  currentVersion: MOCK_APP_VERSION,
  date: new Date(Date.now() - 86400_000).toISOString(),
  notes: "- Atualização automática\n- Correções de bugs",
};
const mockListeners = new Map<string, Set<(payload: unknown) => void>>();

function mockEmitUpdate(event: string, payload: unknown) {
  mockListeners.get(event)?.forEach((cb) => cb(payload));
}

async function mockInstallUpdate(): Promise<void> {
  const total = 8_400_000;
  for (let downloaded = 0; downloaded <= total; downloaded += 420_000) {
    mockEmitUpdate(UPDATE_PROGRESS_EVENT, { downloaded, total } satisfies UpdateProgress);
    await sleep(150);
  }
  await sleep(1200);
  location.reload();
}

function mockBoxStatus(): DeviceStatus {
  const durationMs = 2 * 3600_000 + 1000;
  return {
    activeApp: mockApps[0],
    player: {
      state: mockPlayState.playing ? "play" : "pause",
      positionMs: Math.min(mockPosition(), durationMs),
      durationMs,
      isLive: false,
      title: null,
    },
    powerMode: "PowerOn",
    limited: false,
  };
}

// [realtime] mock: with real time on, "Quarto" connects (after ~1 s) and pushes a play/pause change every
// 12 s, as if someone used the physical remote; "Sala" and the offline TV never connect (fallback).
const MOCK_REALTIME_PUSH_MS = 12_000;
const mockRealtime = { on: false, connectedAt: 0, timer: null as ReturnType<typeof setInterval> | null };

function mockRealtimeList(): RealtimeStatus[] {
  if (!mockRealtime.on) return [];
  return mockKnown.map((d) => {
    const box = d.lastIp === mockBoxIp;
    const state = !box ? "fallback" : Date.now() >= mockRealtime.connectedAt ? "connected" : "connecting";
    return { serial: d.serial, name: d.name, state, failures: box ? 0 : 3 };
  });
}

function mockRealtimeSync() {
  const on = ((mockSettings().realtime ?? {}) as { enabled?: boolean }).enabled === true;
  if (on === mockRealtime.on) return;
  mockRealtime.on = on;
  if (mockRealtime.timer) clearInterval(mockRealtime.timer);
  mockRealtime.timer = null;
  if (on) {
    mockRealtime.connectedAt = Date.now() + 1000;
    setTimeout(() => mockEmit(REALTIME_STATUS_EVENT, mockRealtimeList()), 1000);
    mockRealtime.timer = setInterval(() => {
      mockPlayState.offsetMs = mockPosition();
      mockPlayState.since = Date.now();
      mockPlayState.playing = !mockPlayState.playing;
      console.info("[mock] realtime push: play/pause on", mockDevices[1].name);
      mockEmit(DEVICE_STATUS_EVENT, { serial: mockDevices[1].serial, status: mockBoxStatus() } satisfies DeviceStatusPush);
    }, MOCK_REALTIME_PUSH_MS);
  }
  mockEmit(REALTIME_STATUS_EVENT, mockRealtimeList());
}

async function mockInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  await sleep(cmd === "discover_devices" ? 1200 : 60);
  switch (cmd) {
    case "discover_devices": {
      const list = mockDevices.map((d) => ({ ...d }));
      if (mockWoken.at && Date.now() - mockWoken.at > 6000) list.push({ ...mockOffline, powerMode: "PowerOn" });
      return list as T;
    }
    case "get_status": {
      if (args.ip === mockTvIp) {
        return { activeApp: mockApps.find((a) => a.id === LIVE_TV_APP_ID)!, player: {
          state: "play", positionMs: null, durationMs: null, isLive: true, title: null,
        }, powerMode: "PowerOn", limited: false } as T;
      }
      if (args.ip === mockBoxIp) return mockBoxStatus() as T;
      return { activeApp: mockHome, player: null, powerMode: "PowerOn", limited: false } as T;
    }
    case "get_apps":
      return mockApps as T;
    case "get_app_icon": {
      const app = mockApps.find((a) => a.id === args.appId);
      const color = mockColors[String(args.appId)] ?? "#6d28d9";
      const letter = (app?.name ?? "?").charAt(0);
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="290" height="218"><rect width="290" height="218" fill="${color}"/><text x="145" y="140" font-family="sans-serif" font-size="110" font-weight="bold" fill="white" text-anchor="middle">${letter}</text></svg>`;
      return `data:image/svg+xml;base64,${btoa(svg)}` as T;
    }
    case "send_key":
      if (args.ip === mockBoxIp && args.key === "Play") {
        mockPlayState.offsetMs = mockPosition();
        mockPlayState.since = Date.now();
        mockPlayState.playing = !mockPlayState.playing;
      }
      console.info("[mock] send_key", args);
      return undefined as T;
    case "get_known_devices":
      return mockKnown.map((d) => ({ ...d })) as T;
    case "wake_device":
      if (!mockKnown.some((d) => d.serial === args.serial)) throw new Error("Dispositivo desconhecido.");
      mockWoken.at = Date.now();
      console.info("[mock] wake_device", args);
      return undefined as T;
    case "get_tv_channels":
      if (args.ip !== mockTvIp) throw new Error("Este dispositivo não tem sintonizador de TV.");
      return mockChannels.map((c) => ({ ...c })) as T;
    case "get_active_tv_channel": {
      if (args.ip !== mockTvIp) return null as T;
      const ch = mockChannels.find((c) => c.number === mockTuned.number)!;
      const prog = mockPrograms[ch.number] ?? {
        programTitle: null, programDescription: null, programRating: null, signalQuality: 50,
      };
      return { number: ch.number, name: ch.name, ...prog } as T;
    }
    case "launch_tv_channel":
      if (!mockChannels.some((c) => c.number === args.channel)) throw new Error("Canal não encontrado.");
      mockTuned.number = String(args.channel);
      console.info("[mock] launch_tv_channel", args);
      return undefined as T;
    case "get_settings":
      return mockSettings() as T;
    case "update_settings": {
      if (!isObject(args.patch)) throw new Error("Configuração inválida.");
      const next = mergePatch(mockSettings(), args.patch) as Record<string, unknown>;
      next.language ??= "auto";
      if (!MOCK_LANGUAGES.includes(next.language as string)) throw new Error(`Configuração inválida: ${next.language}`);
      next.theme ??= "system"; // [theme]
      if (!MOCK_THEMES.includes(next.theme as string)) throw new Error(`Configuração inválida: ${next.theme}`);
      mockEnsureToken(next); // [integrations]
      localStorage.setItem(MOCK_SETTINGS_KEY, JSON.stringify(next));
      setTimeout(mockRealtimeSync); // [realtime]
      return next as T;
    }
    // [shortcuts] global shortcuts + start with Windows. Mock: "Ctrl+Alt+Delete" fails to register.
    case "set_shortcut_target": {
      const cur = mockSettings();
      const next = mergePatch(cur, { shortcuts: { targetSerial: args.serial ?? null } });
      localStorage.setItem(MOCK_SETTINGS_KEY, JSON.stringify(next));
      return undefined as T;
    }
    case "get_shortcut_status": {
      const s = mockSettings();
      const sc = (s.shortcuts ?? {}) as { enabled?: boolean; bindings?: Record<string, string>; macroBindings?: Record<string, string> };
      if (!sc.enabled) return [] as T;
      // [macros] bindings of existing macros, only with macros enabled (status id `macro:<id>`).
      const mc = (s.macros ?? {}) as { enabled?: boolean; items?: Macro[] };
      const macroEntries = mc.enabled
        ? (mc.items ?? []).map((m) => ({ action: `macro:${m.id}`, accelerator: sc.macroBindings?.[m.id] ?? "" }))
        : [];
      const list: ShortcutStatus[] = Object.entries(DEFAULT_BINDINGS)
        .map(([action, def]) => ({ action, accelerator: sc.bindings?.[action] ?? def }))
        .concat(macroEntries)
        .filter((s) => s.accelerator !== "")
        .map((s) => {
          const fail = s.accelerator.toLowerCase() === "ctrl+alt+delete";
          return { ...s, ok: !fail, error: fail ? "Não foi possível registrar: em uso por outro programa ou reservado pelo Windows" : null };
        });
      return list as T;
    }
    case "get_autostart_status": {
      const a = (mockSettings().autostart ?? {}) as { enabled?: boolean };
      return { osEnabled: a.enabled === true, error: null } as T;
    }
    case "get_system_language":
      return (navigator.language.toLowerCase().startsWith("pt") ? "pt-BR" : "en") as T;
    // [sleepTimer]
    case "start_sleep_timer":
      return mockStartTimer(String(args.serial), args.mode as SleepTimerMode) as T;
    case "cancel_sleep_timer":
      if (mockCancelTimer(String(args.serial))) mockEmit(SLEEP_TIMER_CHANGED_EVENT, mockTimerList());
      return undefined as T;
    case "get_sleep_timers":
      return mockTimerList() as T;
    case "take_expired_sleep_timers": {
      // To see the "expired while closed" toast in mock mode, run in the console:
      // localStorage.setItem("rokudeck:mockExpiredTimer", "Sala") and reload (shown once).
      const device = localStorage.getItem(MOCK_EXPIRED_TIMER_KEY);
      localStorage.removeItem(MOCK_EXPIRED_TIMER_KEY);
      const list: ExpiredSleepTimer[] = device ? [{ serial: "MOCK", deviceName: device, endsAt: Date.now() - 60_000 }] : [];
      return list as T;
    }
    // [parental]
    case "get_parental_usage":
      return mockParentalUsage() as T;
    case "reset_parental_usage": {
      for (const u of mockParentalUsage()) {
        if ((args.serial == null || args.serial === u.serial) && (args.appId == null || args.appId === u.appId)) {
          mockUsageReset.set(`${u.serial}|${u.appId}`, Date.now());
        }
      }
      const list = mockParentalUsage();
      mockEmit(PARENTAL_USAGE_CHANGED_EVENT, list);
      return list as T;
    }
    // [macros]
    case "run_macro":
      void mockRunMacro(String(args.macroId), String(args.serial)).catch(() => {});
      return undefined as T;
    case "cancel_macro": {
      const run = mockMacroRuns.get(String(args.serial));
      run?.cancel();
      return (run != null) as T;
    }
    case "get_running_macros":
      return [...mockMacroRuns].map(([serial, r]) => ({ serial, macroId: r.macroId })) as T;
    // [schedules]
    case "run_schedule_now":
      return (await mockRunSchedule(String(args.ruleId))) as T;
    case "get_schedule_history":
      return mockScheduleHistory.map((r) => ({ ...r })) as T;
    case "get_next_schedule_runs":
      return mockNextScheduleRuns() as T;
    // [updater]
    case "check_for_update": {
      await sleep(700);
      const s = mockSettings();
      const updater = isObject(s.updater) ? s.updater : {};
      localStorage.setItem(
        MOCK_SETTINGS_KEY,
        JSON.stringify({ ...s, updater: { ...updater, lastCheck: Math.floor(Date.now() / 1000) } }),
      );
      return { ...mockUpdate } as T;
    }
    case "install_update":
      await mockInstallUpdate();
      return undefined as T;
    case "get_app_version":
      return MOCK_APP_VERSION as T;
    // [diagnostics]
    case "log_frontend":
      console.info(`[mock] log_frontend (${args.level})`, args.message);
      return undefined as T;
    case "open_log_folder":
      console.info("[mock] open_log_folder");
      return undefined as T;
    case "export_logs": {
      await sleep(600);
      const d = new Date();
      const p = (n: number) => String(n).padStart(2, "0");
      const stamp = `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}`;
      return `C:\\Users\\demo\\Downloads\\RokuDeck-logs-${stamp}.zip` as T;
    }
    // [realtime]
    case "get_realtime_status":
      mockRealtimeSync();
      return mockRealtimeList() as T;
    // [devices] forget: drops it from the known devices and its nickname/order/hidden entries.
    case "forget_device": {
      const serial = String(args.serial);
      const i = mockKnown.findIndex((d) => d.serial === serial);
      if (i >= 0) mockKnown.splice(i, 1);
      const s = mockSettings();
      const dev = (isObject(s.devices) ? s.devices : {}) as { order?: string[]; hidden?: string[] };
      const next = mergePatch(s, {
        devices: {
          aliases: { [serial]: null },
          order: (dev.order ?? []).filter((x) => x !== serial && mockKnown.some((k) => k.serial === x)),
          hidden: (dev.hidden ?? []).filter((x) => x !== serial),
        },
      });
      localStorage.setItem(MOCK_SETTINGS_KEY, JSON.stringify(next));
      console.info("[mock] forget_device", args);
      return next as T;
    }
    // [history]
    case "get_usage_history":
      await sleep(150);
      return mockUsageHistory(String(args.from), String(args.to), (args.serial as string | null) ?? null) as T;
    case "clear_usage_history":
      mockClearUsageHistory((args.serial as string | null) ?? null);
      return undefined as T;
    case "export_usage_history_csv":
      await sleep(400);
      return mockUsageCsvPath() as T;
    // [integrations]
    case "get_integrations_status":
      return mockIntegrationsStatus(mockSettings()) as T;
    case "regenerate_local_api_token": {
      const next = mergePatch(mockSettings(), { localApi: { token: mockToken() } });
      localStorage.setItem(MOCK_SETTINGS_KEY, JSON.stringify(next));
      return next as T;
    }
    case "test_mqtt_connection":
      await mockTestMqtt(mockSettings());
      return undefined as T;
    // [notifications]
    case "send_test_notification":
      console.info("[mock] send_test_notification");
      return undefined as T;
    case "search_browse":
    case "launch_content":
    case "key_down":
    case "key_up":
    case "send_text":
    case "launch_app":
    case "set_tray_tooltip":
      console.info(`[mock] ${cmd}`, args);
      return undefined as T;
    default:
      throw new Error(`Comando desconhecido: ${cmd}`);
  }
}

const run: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T> = isTauri ? call : mockInvoke;

// ---------------------------------------------------------------------------
// Typed wrappers
// ---------------------------------------------------------------------------

export const discoverDevices = () => run<RokuDevice[]>("discover_devices");
export const getStatus = (ip: string) => run<DeviceStatus>("get_status", { ip });
export const getApps = (ip: string) => run<AppInfo[]>("get_apps", { ip });
export const getAppIcon = (ip: string, appId: string) => run<string>("get_app_icon", { ip, appId });
export const sendKey = (ip: string, key: RokuKey) => run<void>("send_key", { ip, key });
export const sendText = (ip: string, text: string) => run<void>("send_text", { ip, text });
export const launchApp = (ip: string, appId: string) => run<void>("launch_app", { ip, appId });
export const setTrayTooltip = (text: string) => run<void>("set_tray_tooltip", { text });
export const searchBrowse = (ip: string, keyword: string, providerId: string | null, launch: boolean) =>
  run<void>("search_browse", { ip, keyword, providerId, launch });
export const launchContent = (ip: string, appId: string, contentId: string, mediaType: MediaType | null) =>
  run<void>("launch_content", { ip, appId, contentId, mediaType });
export const keyDown = (ip: string, key: RokuKey) => run<void>("key_down", { ip, key });
export const keyUp = (ip: string, key: RokuKey) => run<void>("key_up", { ip, key });
export const getTvChannels = (ip: string) => run<TvChannel[]>("get_tv_channels", { ip });
export const getActiveTvChannel = (ip: string) => run<ActiveTvChannel | null>("get_active_tv_channel", { ip });
export const launchTvChannel = (ip: string, channel: string) => run<void>("launch_tv_channel", { ip, channel });
export const getKnownDevices = () => run<KnownDevice[]>("get_known_devices");
export const wakeDevice = (serial: string) => run<void>("wake_device", { serial });
export const getSettings = () => run<Settings>("get_settings");
export const updateSettings = (patch: SettingsPatch) => run<Settings>("update_settings", { patch });
export const getSystemLanguage = () => run<string>("get_system_language");
// [shortcuts] global shortcuts + start with Windows
export const setShortcutTarget = (serial: string | null) => run<void>("set_shortcut_target", { serial });
export const getShortcutStatus = () => run<ShortcutStatus[]>("get_shortcut_status");
export const getAutostartStatus = () => run<AutostartStatus>("get_autostart_status");

// [sleepTimer]
export const startSleepTimer = (serial: string, mode: SleepTimerMode) => run<SleepTimer>("start_sleep_timer", { serial, mode });
export const cancelSleepTimer = (serial: string) => run<void>("cancel_sleep_timer", { serial });
export const getSleepTimers = () => run<SleepTimer[]>("get_sleep_timers");
/** Timers that expired while the app was closed (returned once, then cleared). */
export const takeExpiredSleepTimers = () => run<ExpiredSleepTimer[]>("take_expired_sleep_timers");
// [parental]
export const getParentalUsage = () => run<ParentalUsage[]>("get_parental_usage");
export const resetParentalUsage = (serial: string | null = null, appId: string | null = null) =>
  run<ParentalUsage[]>("reset_parental_usage", { serial, appId });

// [macros]
/** Starts the macro on the device and returns at once; progress comes via `macro-progress` / `macro-finished`. */
export const runMacro = (macroId: string, serial: string) => run<void>("run_macro", { macroId, serial });
/** Asks the running macro on the device to stop; false when none was running. */
export const cancelMacro = (serial: string) => run<boolean>("cancel_macro", { serial });
export const getRunningMacros = () => run<RunningMacro[]>("get_running_macros");
// [schedules]
/** "Testar agora": runs the rule now, even if disabled. */
export const runScheduleNow = (ruleId: string) => run<ScheduleRun[]>("run_schedule_now", { ruleId });
/** Last runs (newest first; only since RokuDeck started). */
export const getScheduleHistory = () => run<ScheduleRun[]>("get_schedule_history");
export const getNextScheduleRuns = () => run<NextScheduleRun[]>("get_next_schedule_runs");

// [updater]
export const checkForUpdate = () => run<UpdateInfo | null>("check_for_update");
/** Downloads, verifies, installs and restarts the app; only resolves/rejects on failure. */
export const installUpdate = () => run<void>("install_update");
export const getAppVersion = () => run<string>("get_app_version");

// [diagnostics] logs (src-tauri/src/diagnostics.rs)
export type FrontendLogLevel = "error" | "warn" | "info" | "debug";
export const logFrontend = (level: FrontendLogLevel, message: string) => run<void>("log_frontend", { level, message });
export const openLogFolder = () => run<void>("open_log_folder");
/** Zips the logs into the Downloads folder, reveals it in Explorer and returns its path. */
export const exportLogs = () => run<string>("export_logs");

// [devices] nicknames / order / hidden live in settings.devices; this also forgets the device.
export const forgetDevice = (serial: string) => run<Settings>("forget_device", { serial });
// [history]
/** Usage per day/TV/app from `from` to `to` (local "YYYY-MM-DD", inclusive). */
export const getUsageHistory = (from: string, to: string, serial: string | null = null) =>
  run<UsageRow[]>("get_usage_history", { from, to, serial });
/** Deletes the history (all, or one TV's). */
export const clearUsageHistory = (serial: string | null = null) => run<void>("clear_usage_history", { serial });
/** Saves the whole history as CSV in Downloads, reveals it in Explorer and returns its path. */
export const exportUsageHistoryCsv = () => run<string>("export_usage_history_csv");

// [integrations]
export const getIntegrationsStatus = () => run<IntegrationsStatus>("get_integrations_status");
/** "Gerar novo token": the old one stops working at once. Returns the new settings. */
export const regenerateLocalApiToken = () => run<Settings>("regenerate_local_api_token");
/** Connects to the saved MQTT broker and disconnects. */
export const testMqttConnection = () => run<void>("test_mqtt_connection");

// [notifications]
export const sendTestNotification = () => run<void>("send_test_notification");

// [realtime]
export const getRealtimeStatus = () => run<RealtimeStatus[]>("get_realtime_status");

/** Subscribes to a backend event (or to the dev mock's fake events). Returns an unlisten function. */
export async function listenEvent<T>(event: string, cb: (payload: T) => void): Promise<() => void> {
  if (isTauri) return listen<T>(event, (e) => cb(e.payload));
  const set = mockListeners.get(event) ?? new Set();
  mockListeners.set(event, set);
  const fn = (p: unknown) => cb(p as T);
  set.add(fn);
  return () => set.delete(fn);
}
