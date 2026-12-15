// Parental control (daily time limit per app). Counting and enforcement run in the Rust backend
// (parental.rs); this store holds today's usage and shows a toast when a limit is reached.
import * as api from "./api";
import type { KeyAction, ParentalLimitReached, ParentalUsage } from "./api";
import { t } from "./i18n/index.svelte";
import { settings, updateSettings, type SettingsPatch } from "./settings.svelte";
import { toasts } from "./stores.svelte";
import { displayNameFor } from "./devices.svelte"; // [devices]

/** Rule that applies to every TV (each TV has its own usage). */
export const ALL_TVS = "*";
export const PARENTAL_MAX_RULES = 50;
export const PARENTAL_MAX_MINUTES = 1440;

/** Mirrors `ParentalRule` in parental.rs. */
export interface ParentalRule {
  id: string;
  /** TV serial, or "*" for all TVs. */
  serial: string;
  appId: string;
  appName: string;
  dailyMinutes: number;
  enabled: boolean;
}

/** Mirrors `ParentalSettings` in parental.rs. */
export interface ParentalSettings {
  enabled: boolean;
  rules: ParentalRule[];
  action: KeyAction;
  /** Local hour (0-23) when the day's usage resets. */
  resetHour: number;
}

export const PARENTAL_DEFAULTS: ParentalSettings = { enabled: false, rules: [], action: "home", resetHour: 0 };

export function parentalSettings(): ParentalSettings {
  return { ...PARENTAL_DEFAULTS, ...settings.value.parental };
}

/** Saves part of the parental settings (cast: see `updateSleepTimerSettings`). */
export function updateParentalSettings(patch: Partial<ParentalSettings>) {
  return updateSettings({ parental: patch } as SettingsPatch);
}

export function newRuleId(): string {
  return `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`;
}

/** "45 min", "1h05". */
export function formatMinutes(secs: number): string {
  const total = Math.floor(Math.max(0, secs) / 60);
  const h = Math.floor(total / 60);
  const m = total % 60;
  return h > 0 ? `${h}h${String(m).padStart(2, "0")}` : `${m} min`;
}

class ParentalStore {
  usage = $state<ParentalUsage[]>([]);
  loading = $state(false);
  #initialized = false;

  /** Subscribes to backend events (limit toasts work even with Settings closed). */
  init(): () => void {
    if (this.#initialized) return () => {};
    this.#initialized = true;
    const offs = [
      api.onBackendEvent<ParentalUsage[]>(api.PARENTAL_USAGE_CHANGED_EVENT, (list) => (this.usage = list)),
      api.onBackendEvent<ParentalLimitReached>(api.PARENTAL_LIMIT_REACHED_EVENT, (e) =>
        toasts.push(t("parental.limitReached", { app: e.appName, device: displayNameFor(e.serial, e.deviceName) }), "info", 8000),
      ),
    ];
    return () => {
      offs.forEach((off) => off());
      this.#initialized = false;
    };
  }

  async refresh() {
    this.loading = true;
    try {
      this.usage = await api.getParentalUsage();
    } catch (e) {
      console.warn("[parental] usage load failed", e);
    } finally {
      this.loading = false;
    }
  }

  async reset(serial: string | null = null, appId: string | null = null) {
    try {
      this.usage = await api.resetParentalUsage(serial, appId);
    } catch (e) {
      toasts.push(e instanceof Error ? e.message : String(e));
    }
  }
}

export const parental = new ParentalStore();
