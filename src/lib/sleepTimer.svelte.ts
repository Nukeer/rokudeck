// Sleep timer ("Timer de desligar") state. The timers themselves run in the Rust backend
// (sleep_timer.rs); this store mirrors them through `sleep-timer-*` events.
import * as api from "./api";
import type { KeyAction, SleepTimer, SleepTimerFired, SleepTimerMode, SleepTimerWarning } from "./api";
import { formatTime } from "./format";
import { t } from "./i18n/index.svelte";
import { settings, updateSettings, type SettingsPatch } from "./settings.svelte";
import { toasts } from "./stores.svelte";
import { displayNameFor } from "./devices.svelte"; // [devices]

/** Mirrors `SleepTimerSettings` in sleep_timer.rs. */
export interface SleepTimerSettings {
  enabled: boolean;
  action: KeyAction;
  /** 0 = no warning. */
  warnBeforeSecs: number;
}

export const SLEEP_TIMER_DEFAULTS: SleepTimerSettings = { enabled: true, action: "powerOff", warnBeforeSecs: 60 };
export const SLEEP_TIMER_PRESETS = [15, 30, 45, 60, 90] as const;
export const SLEEP_TIMER_MAX_MINUTES = 1440;
const EXTEND_MINUTES = 15;

/** Effective settings (backend defaults when the field is missing, e.g. in dev mock mode). */
export function sleepTimerSettings(): SleepTimerSettings {
  return { ...SLEEP_TIMER_DEFAULTS, ...settings.value.sleepTimer };
}

/**
 * Saves part of the sleep timer settings. (The cast is needed because `SettingsPatch`'s DeepPartial
 * does not recurse into optional fields.)
 */
export function updateSleepTimerSettings(patch: Partial<SleepTimerSettings>) {
  return updateSettings({ sleepTimer: patch } as SettingsPatch);
}

/** Countdown text, e.g. "12:05" or "1:02:00". */
export function formatCountdown(ms: number): string {
  return formatTime(Math.max(0, Math.ceil(ms / 1000) * 1000));
}

export interface ActiveWarning extends SleepTimerWarning {
  /** Date.now() + secondsLeft * 1000 when the warning arrived. */
  firesAt: number;
}

function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

class SleepTimerStore {
  timers = $state<SleepTimer[]>([]);
  warnings = $state<ActiveWarning[]>([]);
  #initialized = false;

  bySerial(serial: string | null | undefined): SleepTimer | null {
    return serial ? (this.timers.find((t) => t.serial === serial) ?? null) : null;
  }

  /** Loads the timers and subscribes to backend events. Returns a teardown function. */
  init(): () => void {
    if (this.#initialized) return () => {};
    this.#initialized = true;
    const offs = [
      api.onBackendEvent<SleepTimer[]>(api.SLEEP_TIMER_CHANGED_EVENT, (list) => this.#setTimers(list)),
      api.onBackendEvent<SleepTimerWarning>(api.SLEEP_TIMER_WARNING_EVENT, (w) => {
        const firesAt = Date.now() + w.secondsLeft * 1000;
        this.warnings = [...this.warnings.filter((x) => x.serial !== w.serial), { ...w, firesAt }];
      }),
      api.onBackendEvent<SleepTimerFired>(api.SLEEP_TIMER_FIRED_EVENT, (f) => {
        this.dismissWarning(f.serial);
        if (f.ok) toasts.push(t("sleepTimer.fired", { device: displayNameFor(f.serial, f.deviceName) }), "info", 6000);
        else toasts.push(t("sleepTimer.firedFailed", { device: displayNameFor(f.serial, f.deviceName) }), "error", 8000);
      }),
    ];
    void api
      .getSleepTimers()
      .then((list) => this.#setTimers(list))
      .catch((e) => console.warn("[sleepTimer] load failed", e));
    // Timers restored at startup that had already run out while the app was closed (shown once).
    void api
      .takeExpiredSleepTimers()
      .then((list) => {
        for (const x of list) toasts.push(t("sleepTimer.expiredWhileClosed", { device: displayNameFor(x.serial, x.deviceName) }), "info", 10000);
      })
      .catch((e) => console.warn("[sleepTimer] expired timers load failed", e));
    return () => {
      offs.forEach((off) => off());
      this.#initialized = false;
    };
  }

  async start(serial: string, mode: SleepTimerMode): Promise<boolean> {
    try {
      const timer = await api.startSleepTimer(serial, mode);
      this.#setTimers([...this.timers.filter((t) => t.serial !== serial), timer]);
      this.dismissWarning(serial);
      return true;
    } catch (e) {
      toasts.push(message(e));
      return false;
    }
  }

  async cancel(serial: string) {
    try {
      await api.cancelSleepTimer(serial);
      this.#setTimers(this.timers.filter((t) => t.serial !== serial));
    } catch (e) {
      toasts.push(message(e));
    }
  }

  /** "+15 min": restarts as a minutes timer with the remaining time plus 15 minutes. */
  async extend(serial: string) {
    const timer = this.bySerial(serial);
    const warning = this.warnings.find((w) => w.serial === serial);
    const endsAt = timer?.endsAt ?? warning?.firesAt ?? null;
    const remainingMin = endsAt != null ? Math.max(0, Math.ceil((endsAt - Date.now()) / 60_000)) : 0;
    const minutes = Math.min(SLEEP_TIMER_MAX_MINUTES, remainingMin + EXTEND_MINUTES);
    await this.start(serial, { kind: "minutes", minutes });
  }

  dismissWarning(serial: string) {
    this.warnings = this.warnings.filter((w) => w.serial !== serial);
  }

  #setTimers(list: SleepTimer[]) {
    this.timers = [...list].sort((a, b) => a.deviceName.localeCompare(b.deviceName));
    // A warning only makes sense while its timer is still running.
    this.warnings = this.warnings.filter((w) => list.some((t) => t.serial === w.serial));
  }
}

export const sleepTimers = new SleepTimerStore();
