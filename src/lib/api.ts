import { invoke } from "@tauri-apps/api/core";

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
];
const mockColors: Record<string, string> = {
  "12": "#e50914", "837": "#ff0000", "13": "#00a8e1", "291097": "#113ccf",
  "61322": "#002be7", "2285": "#f24f00", "22297": "#1db954", "tvinput.hdmi1": "#52525b",
};

const mockDevices: RokuDevice[] = [
  { ip: "192.168.0.42", serial: "X00000AAAA01", name: "Sala", model: "TCL 55\" Roku TV", isTv: true, powerMode: "PowerOn" },
  { ip: "192.168.0.57", serial: "X00000BBBB02", name: "Quarto", model: "Roku Express 4K+", isTv: false, powerMode: "PowerOn" },
];

const mockTvIp = mockDevices[0].ip;
const mockHome: AppInfo = { id: "", name: "Início", kind: "menu", version: "" };

async function mockInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  await sleep(cmd === "discover_devices" ? 1200 : 60);
  switch (cmd) {
    case "discover_devices":
      return mockDevices.map((d) => ({ ...d })) as T;
    case "get_status": {
      if (args.ip === mockTvIp) {
        const durationMs = 2 * 3600_000 + 1000;
        const status: DeviceStatus = {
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
        return status as T;
      }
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
      if (args.ip === mockTvIp && args.key === "Play") {
        mockPlayState.offsetMs = mockPosition();
        mockPlayState.since = Date.now();
        mockPlayState.playing = !mockPlayState.playing;
      }
      console.info("[mock] send_key", args);
      return undefined as T;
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
