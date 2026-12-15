// Shared settings state. The Rust backend (settings.rs) is the single source of truth: this store
// loads it on start, mirrors every `settings-changed` event and writes through `updateSettings`.
// In dev mock mode (no Tauri) the settings live in localStorage (see api.ts).
import { listen } from "@tauri-apps/api/event";
import * as api from "./api";
import { normalizeLang, setLanguage, t, type Lang } from "./i18n/index.svelte";
import { toasts } from "./stores.svelte";
import { applyThemePref } from "./theme.svelte"; // [theme]

export type LanguagePref = "auto" | Lang;

/**
 * Mirrors `Settings` in src-tauri/src/settings.rs (camelCase).
 * Feature agents: add ONE optional sub-object for your feature in its reserved slot below (keep the
 * blank lines, alphabetical order), with the interface declared next to it or in your own module.
 * Optional because older backends/mock data may not have it yet; the backend always fills defaults.
 */
export interface Settings {
  autostart?: import("./shortcuts.svelte").AutostartSettings; // [autostart]

  devices?: import("./devices").DevicesSettings; // [devices]

  diagnostics?: import("./diagnostics").DiagnosticsSettings; // [diagnostics]

  history?: import("./history.svelte").HistorySettings; // [history]

  language: LanguagePref;

  localApi?: import("./integrations.svelte").LocalApiSettings; // [integrations]
  mqtt?: import("./integrations.svelte").MqttSettings; // [integrations]

  macros?: import("./macros.svelte").MacrosSettings; // [macros]
  notifications?: import("./notifications").NotificationsSettings; // [notifications]

  onboarding?: import("./onboarding.svelte").OnboardingSettings; // [onboarding]

  parental?: import("./parental.svelte").ParentalSettings; // [parental]

  realtime?: import("./realtime.svelte").RealtimeSettings; // [realtime]

  schedules?: import("./schedules.svelte").ScheduleSettings; // [schedules]

  shortcuts?: import("./shortcuts.svelte").ShortcutsSettings; // [shortcuts]

  sleepTimer?: import("./sleepTimer.svelte").SleepTimerSettings; // [sleepTimer]

  theme?: import("./theme.svelte").ThemePref; // [theme]

  updater?: UpdaterSettings;
}

/** [updater] Mirrors `UpdaterSettings` in src-tauri/src/updater.rs. */
export interface UpdaterSettings {
  checkOnStartup: boolean;
  /** Unix seconds of the last completed check. */
  lastCheck?: number;
}

type DeepPartial<T> = { [K in keyof T]?: T[K] extends object ? DeepPartial<T[K]> | null : T[K] | null };
/** JSON Merge Patch: only the fields to change; `null` resets a field to its default. */
export type SettingsPatch = DeepPartial<Settings>;

export const SETTINGS_CHANGED_EVENT = "settings-changed";

const DEFAULT_SETTINGS: Settings = { language: "auto" };

class SettingsStore {
  value = $state<Settings>({ ...DEFAULT_SETTINGS });
  /** OS language, normalized to a supported one. */
  systemLanguage = $state<Lang>(normalizeLang(typeof navigator !== "undefined" ? navigator.language : "pt-BR"));
  loaded = $state(false);
  /** Whether the Settings panel is open. */
  panelOpen = $state(false);
  effectiveLanguage = $derived<Lang>(this.value.language === "auto" ? this.systemLanguage : this.value.language);

  /** Loads settings + system language and subscribes to changes. Returns a teardown function. */
  init(): () => void {
    let unlisten: (() => void) | null = null;
    let disposed = false;
    if (api.isTauri) {
      void listen<Settings>(SETTINGS_CHANGED_EVENT, (e) => this.#apply(e.payload)).then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      });
    }
    void Promise.all([api.getSettings(), api.getSystemLanguage().catch(() => null)])
      .then(([s, sys]) => {
        if (sys) this.systemLanguage = normalizeLang(sys);
        this.#apply(s);
      })
      .catch((e) => {
        console.warn("[settings] load failed, using defaults", e);
        this.#apply(this.value);
      })
      .finally(() => (this.loaded = true));
    return () => {
      disposed = true;
      unlisten?.();
    };
  }

  /** Merges `patch` into the settings (backend validates + saves + emits). Returns false on error. */
  async update(patch: SettingsPatch): Promise<boolean> {
    try {
      this.#apply(await api.updateSettings(patch));
      return true;
    } catch (e) {
      toasts.push(t("toast.settingsSaveFailed", { error: e instanceof Error ? e.message : String(e) }));
      return false;
    }
  }

  #apply(next: Settings) {
    this.value = next;
    setLanguage(this.effectiveLanguage);
    applyThemePref(next.theme); // [theme]
  }
}

export const settings = new SettingsStore();

/** Shorthand for `settings.update(patch)`. */
export const updateSettings = (patch: SettingsPatch) => settings.update(patch);
