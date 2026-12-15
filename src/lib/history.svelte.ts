// [history] Usage history (time per day, TV and app). Recording happens in the Rust backend
// (history.rs) while RokuDeck runs; this module holds the settings helpers and the pure functions
// that turn the rows into what the "Usage" tab draws.
import type { UsageRow } from "./api";
import { locale, t } from "./i18n/index.svelte";
import { settings, updateSettings, type SettingsPatch } from "./settings.svelte";

/** Mirrors `HistorySettings` in history.rs. */
export interface HistorySettings {
  enabled: boolean;
  /** Days kept (older days are deleted). */
  retentionDays: number;
}

export const HISTORY_DEFAULTS: HistorySettings = { enabled: false, retentionDays: 90 };
export const RETENTION_OPTIONS = [30, 90, 180, 365] as const;

export function historySettings(): HistorySettings {
  return { ...HISTORY_DEFAULTS, ...settings.value.history };
}

/** Bumped after the history is deleted, so an open "Usage" tab reloads. */
export const historyData = $state({ revision: 0 });

export function updateHistorySettings(patch: Partial<HistorySettings>) {
  return updateSettings({ history: patch } as SettingsPatch);
}

/** Local "YYYY-MM-DD" (same day key as the backend). */
export function dayKey(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export function parseDayKey(key: string): Date {
  const [y, m, d] = key.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export function addDays(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
}

/** Every day key in [from, to] (inclusive). */
export function daysBetween(from: string, to: string): string[] {
  const out: string[] = [];
  for (let d = parseDayKey(from); dayKey(d) <= to && out.length < 1000; d = addDays(d, 1)) out.push(dayKey(d));
  return out;
}

/** "7" / "30" (last N days, today included) or "YYYY-MM" (a calendar month, up to today). */
export type Period = "7" | "30" | `${number}-${number}`;

export function periodRange(period: Period, today: Date = new Date()): { from: string; to: string } {
  if (period === "7" || period === "30") {
    return { from: dayKey(addDays(today, -(Number(period) - 1))), to: dayKey(today) };
  }
  const [y, m] = period.split("-").map(Number);
  const last = new Date(y, m, 0);
  return { from: dayKey(new Date(y, m - 1, 1)), to: dayKey(last > today ? today : last) };
}

/** Month keys ("YYYY-MM") from the current one back to the oldest retained day, newest first. */
export function monthOptions(oldest: string, today: Date = new Date()): string[] {
  const out: string[] = [];
  const stop = oldest.slice(0, 7);
  for (let d = new Date(today.getFullYear(), today.getMonth(), 1); out.length < 25; d = new Date(d.getFullYear(), d.getMonth() - 1, 1)) {
    const key = dayKey(d).slice(0, 7);
    if (key < stop) break;
    out.push(key);
  }
  return out;
}

export function monthLabel(key: string): string {
  const [y, m] = key.split("-").map(Number);
  const text = new Date(y, m - 1, 1).toLocaleDateString(locale(), { month: "long", year: "numeric" });
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** "2h 05min", "45 min", "< 1 min", "0 min". */
export function formatDuration(secs: number): string {
  if (secs <= 0) return t("history.duration.minutes", { m: 0 });
  if (secs < 60) return t("history.duration.lessThanMinute");
  const total = Math.round(secs / 60);
  const h = Math.floor(total / 60);
  const m = total % 60;
  if (h === 0) return t("history.duration.minutes", { m });
  return t("history.duration.hours", { h, m: String(m).padStart(2, "0") });
}

/** Compact axis tick: "0", "30min", "1h", "1h30". */
export function formatTick(secs: number): string {
  if (secs === 0) return "0";
  const h = Math.floor(secs / 3600);
  const m = Math.round((secs % 3600) / 60);
  if (h === 0) return `${m}min`;
  return m === 0 ? `${h}h` : `${h}h${String(m).padStart(2, "0")}`;
}

/** Clean tick step (seconds) so that `max` fits in about `count` ticks. */
export function tickStep(max: number, count = 4): number {
  const steps = [900, 1800, 3600, 2 * 3600, 3 * 3600, 4 * 3600, 6 * 3600, 12 * 3600, 24 * 3600];
  return steps.find((s) => s * count >= max) ?? steps[steps.length - 1];
}

export const OTHER_KEY = "__other__";
/** Apps drawn as their own series in the daily chart; the rest fold into "Others". */
export const TOP_SERIES = 5;
/** Categorical slots (CSS variables --usage-series-1..8). */
export const SERIES_SLOTS = 8;

export interface AppTotal {
  appId: string;
  appName: string;
  seconds: number;
  playingSeconds: number;
}

/** Per-app totals, largest first (ties by name). Same app id on several TVs is merged. */
export function appTotals(rows: UsageRow[]): AppTotal[] {
  const map = new Map<string, AppTotal>();
  for (const r of rows) {
    const cur = map.get(r.appId) ?? { appId: r.appId, appName: r.appName, seconds: 0, playingSeconds: 0 };
    cur.seconds += r.seconds;
    cur.playingSeconds += r.playingSeconds;
    map.set(r.appId, cur);
  }
  return [...map.values()].sort((a, b) => b.seconds - a.seconds || a.appName.localeCompare(b.appName));
}

/**
 * Color slot per app: the global ranking (all retained data, every TV) gives the first slots, so a
 * filter never repaints an app; an app outside the global top that shows up in `visible` takes a
 * slot no other visible app uses.
 */
export function colorSlots(globalRanking: string[], visible: string[]): Map<string, number> {
  const slots = new Map<string, number>();
  globalRanking.slice(0, SERIES_SLOTS).forEach((id, i) => slots.set(id, i));
  const out = new Map<string, number>();
  const used = new Set<number>();
  for (const id of visible) {
    const s = slots.get(id);
    if (s !== undefined) {
      out.set(id, s);
      used.add(s);
    }
  }
  for (const id of visible) {
    if (out.has(id)) continue;
    let free = 0;
    while (used.has(free) && free < SERIES_SLOTS - 1) free++;
    out.set(id, free);
    used.add(free);
  }
  return out;
}

export interface Series {
  key: string;
  name: string;
  /** 0-based categorical slot, or -1 for "Others". */
  slot: number;
}

export interface DayStack {
  day: string;
  total: number;
  playing: number;
  /** Seconds per series key (same order as `series`). */
  values: number[];
}

/** Daily stacks for the chart: the top apps as series, the rest as "Others". */
export function dailyStacks(
  rows: UsageRow[],
  days: string[],
  globalRanking: string[],
  othersLabel: string,
): { series: Series[]; stacks: DayStack[] } {
  const top = appTotals(rows).slice(0, TOP_SERIES);
  const slots = colorSlots(
    globalRanking,
    top.map((a) => a.appId),
  );
  const series: Series[] = top.map((a) => ({ key: a.appId, name: a.appName, slot: slots.get(a.appId) ?? 0 }));
  const hasOthers = rows.some((r) => !slots.has(r.appId));
  if (hasOthers) series.push({ key: OTHER_KEY, name: othersLabel, slot: -1 });
  const index = new Map(series.map((s, i) => [s.key, i]));
  const byDay = new Map<string, DayStack>(
    days.map((day) => [day, { day, total: 0, playing: 0, values: series.map(() => 0) }]),
  );
  for (const r of rows) {
    const stack = byDay.get(r.day);
    if (!stack) continue;
    const i = index.get(slots.has(r.appId) ? r.appId : OTHER_KEY) ?? series.length - 1;
    stack.values[i] += r.seconds;
    stack.total += r.seconds;
    stack.playing += r.playingSeconds;
  }
  return { series, stacks: days.map((d) => byDay.get(d)!) };
}
