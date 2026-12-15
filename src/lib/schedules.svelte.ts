// Schedules (turn on/off, open an app or tune a channel at set times). The scheduler and the
// execution run in the Rust backend (schedules.rs) while RokuDeck runs; this store holds the run
// history and the next runs, and shows a toast when a run fails.
import * as api from "./api";
import type { NextScheduleRun, ScheduleRun } from "./api";
import { t } from "./i18n/index.svelte";
import { settings, updateSettings, type SettingsPatch } from "./settings.svelte";
import { toasts } from "./stores.svelte";
import { displayNameFor } from "./devices.svelte"; // [devices]

/** Rule that applies to every known device ("sintonizar canal": only TVs). */
export const ALL_DEVICES = "*";
export const SCHEDULES_MAX_RULES = 50;
export const SCHEDULE_NAME_MAX = 60;

/** Mirrors `ScheduleAction` in schedules.rs (`kind` tag, camelCase fields). */
export type ScheduleAction =
  | { kind: "powerOn" }
  | { kind: "powerOff" }
  | { kind: "home" }
  | { kind: "launchApp"; appId: string; appName: string }
  | { kind: "tuneChannel"; channel: string }
  /** [macros] `macroName` is only for display (and the error when the macro was deleted). */
  | { kind: "runMacro"; macroId: string; macroName: string };
export type ScheduleActionKind = ScheduleAction["kind"];

/** Mirrors `ScheduleRule` in schedules.rs. */
export interface ScheduleRule {
  id: string;
  name: string;
  enabled: boolean;
  /** Device serial, or "*" for all known devices. */
  serial: string;
  /** "HH:MM", local time. */
  time: string;
  /** 0 = Sunday … 6 = Saturday (at least one). */
  days: number[];
  action: ScheduleAction;
}

/** Mirrors `ScheduleSettings` in schedules.rs. */
export interface ScheduleSettings {
  enabled: boolean;
  rules: ScheduleRule[];
}

export const SCHEDULES_DEFAULTS: ScheduleSettings = { enabled: false, rules: [] };

export const DAY_PRESETS = {
  everyDay: [0, 1, 2, 3, 4, 5, 6],
  weekdays: [1, 2, 3, 4, 5],
  weekend: [0, 6],
} as const;
export type DayPreset = keyof typeof DAY_PRESETS;

export function schedulesSettings(): ScheduleSettings {
  return { ...SCHEDULES_DEFAULTS, ...settings.value.schedules };
}

/** Saves part of the schedule settings (cast: see `updateSleepTimerSettings`). */
export function updateSchedulesSettings(patch: Partial<ScheduleSettings>) {
  return updateSettings({ schedules: patch } as SettingsPatch);
}

export function newScheduleId(): string {
  return `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`;
}

/** Which preset (if any) matches exactly these days. */
export function matchingPreset(days: number[]): DayPreset | null {
  const key = [...days].sort().join(",");
  for (const [name, preset] of Object.entries(DAY_PRESETS)) if ([...preset].join(",") === key) return name as DayPreset;
  return null;
}

class SchedulesStore {
  history = $state<ScheduleRun[]>([]);
  nextRuns = $state<NextScheduleRun[]>([]);
  /** Rule ids being tested right now ("Testar agora"). */
  running = $state<string[]>([]);
  #initialized = false;

  /** Subscribes to `schedule-ran` (error toasts work even with Settings closed). */
  init(): () => void {
    if (this.#initialized) return () => {};
    this.#initialized = true;
    const off = api.onBackendEvent<ScheduleRun>(api.SCHEDULE_RAN_EVENT, (run) => {
      this.history = [run, ...this.history].slice(0, 20);
      if (!run.ok) {
        toasts.push(
          t("schedules.runFailed", { name: run.ruleName, device: displayNameFor(run.serial, run.deviceName), error: run.error ?? "" }),
          "error",
          8000,
        );
      }
      if (!run.manual) void this.refreshNext();
    });
    return () => {
      off();
      this.#initialized = false;
    };
  }

  async refresh() {
    await Promise.all([this.refreshHistory(), this.refreshNext()]);
  }

  async refreshHistory() {
    try {
      this.history = await api.getScheduleHistory();
    } catch (e) {
      console.warn("[schedules] history load failed", e);
    }
  }

  async refreshNext() {
    try {
      this.nextRuns = await api.getNextScheduleRuns();
    } catch (e) {
      console.warn("[schedules] next runs load failed", e);
    }
  }

  /** "Testar agora": runs the rule now (errors also arrive as `schedule-ran` toasts). */
  async runNow(rule: ScheduleRule) {
    if (this.running.includes(rule.id)) return;
    this.running = [...this.running, rule.id];
    try {
      const runs = await api.runScheduleNow(rule.id);
      if (runs.length > 0 && runs.every((r) => r.ok)) {
        toasts.push(t("schedules.testOk", { name: rule.name || t("schedules.untitled") }), "info", 3000);
      }
    } catch (e) {
      toasts.push(e instanceof Error ? e.message : String(e));
    } finally {
      this.running = this.running.filter((id) => id !== rule.id);
    }
  }
}

export const schedules = new SchedulesStore();
