import { locale, t } from "./i18n/index.svelte";

/** Formats milliseconds as h:mm:ss (>= 1 hour) or m:ss. */
export function formatTime(ms: number | null | undefined): string {
  if (ms == null || !Number.isFinite(ms) || ms < 0) return "--:--";
  const total = Math.floor(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const ss = String(s).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

export type PlayState = "play" | "pause" | "buffer" | "stop" | "other";

export function normalizeState(state: string | null | undefined): PlayState {
  switch ((state ?? "").toLowerCase()) {
    case "play":
      return "play";
    case "pause":
      return "pause";
    case "buffer":
    case "startup":
    case "open":
      return "buffer";
    case "stop":
    case "close":
    case "none":
    case "":
      return "stop";
    default:
      return "other";
  }
}

export function stateLabel(state: string | null | undefined): string {
  switch (normalizeState(state)) {
    case "play":
      return t("playState.play");
    case "pause":
      return t("playState.pause");
    case "buffer":
      return t("playState.buffer");
    case "stop":
      return t("playState.stop");
    default:
      return state ?? t("playState.unknown");
  }
}

export function stateSymbol(state: string | null | undefined): string {
  switch (normalizeState(state)) {
    case "play":
      return "▶";
    case "pause":
      return "⏸";
    case "buffer":
      return "…";
    default:
      return "■";
  }
}

export function powerLabel(mode: string | null | undefined): string {
  switch (mode) {
    case "PowerOn":
      return t("power.on");
    case "DisplayOff":
      return t("power.displayOff");
    case "Headless":
      return t("power.headless");
    case "Ready":
    case "Standby":
      return t("power.standby");
    case null:
    case undefined:
    case "":
      return t("power.unknown");
    default:
      return mode;
  }
}

export function truncate(text: string, max: number): string {
  return text.length <= max ? text : text.slice(0, max - 1) + "…";
}

/** Short date + time in the current UI language (e.g. "13/12/2026 21:05" / "12/13/2026, 9:05 PM"). */
export function formatDateTime(date: Date | number): string {
  return new Date(date).toLocaleString(locale(), { dateStyle: "short", timeStyle: "short" });
}

/** Display name of an app; the home screen (no id) is labelled in the current language. */
export function appLabel(app: { id: string; name: string; kind: string } | null | undefined): string | null {
  if (!app) return null;
  return !app.id || app.kind === "menu" ? t("common.home") : app.name;
}
