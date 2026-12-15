// [notifications] Windows notifications. Everything runs in the Rust backend (notifications.rs);
// this module only mirrors the settings and lists the kinds shown in the Settings panel.
import { settings, updateSettings, type SettingsPatch } from "./settings.svelte";

/** Mirrors `NotificationKinds` in notifications.rs. New kind: one field here + one i18n label. */
export interface NotificationKinds {
  tvPower: boolean;
  parentalLimit: boolean;
  sleepTimer: boolean;
  programStart: boolean;
  /** Automatic schedule runs: failures only, unless `scheduleRanSuccess`. */
  scheduleRan: boolean;
  /** Macros started by a global shortcut. */
  macroFinished: boolean;
}

/** Mirrors `NotificationsSettings` in notifications.rs. */
export interface NotificationsSettings {
  enabled: boolean;
  kinds: NotificationKinds;
  /** `scheduleRan` also when the run succeeds (default: failures only). */
  scheduleRanSuccess: boolean;
}

export type NotificationKind = keyof NotificationKinds;

/** Display order in Settings (labels: `notifications.kinds.<kind>` / `<kind>Hint`). */
export const NOTIFICATION_KINDS: readonly NotificationKind[] = [
  "tvPower",
  "programStart",
  "sleepTimer",
  "parentalLimit",
  "scheduleRan",
  "macroFinished",
];

export const NOTIFICATIONS_DEFAULTS: NotificationsSettings = {
  enabled: false,
  kinds: { tvPower: true, parentalLimit: true, sleepTimer: true, programStart: false, scheduleRan: true, macroFinished: false },
  scheduleRanSuccess: false,
};

export function notificationsSettings(): NotificationsSettings {
  const s = settings.value.notifications;
  return { ...NOTIFICATIONS_DEFAULTS, ...s, kinds: { ...NOTIFICATIONS_DEFAULTS.kinds, ...s?.kinds } };
}

/** Partial update; `kinds` is merged per field (JSON Merge Patch). */
export type NotificationsPatch = { enabled?: boolean; kinds?: Partial<NotificationKinds>; scheduleRanSuccess?: boolean };

/** Saves part of the settings (cast: see `updateSleepTimerSettings`). */
export function updateNotificationsSettings(patch: NotificationsPatch) {
  return updateSettings({ notifications: patch } as SettingsPatch);
}
