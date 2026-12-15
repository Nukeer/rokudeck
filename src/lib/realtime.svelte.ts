// [realtime] Real-time events via ECP-2 (experimental, off by default). The connections live in the
// Rust backend (src-tauri/src/ecp2.rs); this store mirrors their state and forwards pushed statuses.
// Polling rules (what changes while connected) are in realtime-policy.ts.
import { SvelteMap } from "svelte/reactivity";
import * as api from "./api";
import type { DeviceStatus, DeviceStatusPush, RealtimeStatus } from "./api";
import { isRealtimeActive } from "./realtime-policy";
import { settings, updateSettings, type SettingsPatch } from "./settings.svelte";

/** Mirrors `RealtimeSettings` in ecp2.rs. */
export interface RealtimeSettings {
  enabled: boolean;
}

export const REALTIME_DEFAULTS: RealtimeSettings = { enabled: false };

export function realtimeSettings(): RealtimeSettings {
  return { ...REALTIME_DEFAULTS, ...settings.value.realtime };
}

export function updateRealtimeSettings(patch: Partial<RealtimeSettings>) {
  return updateSettings({ realtime: patch } as SettingsPatch);
}

class RealtimeStore {
  /** Connection state per serial (empty while the option is off). */
  states = new SvelteMap<string, RealtimeStatus>();

  get enabled(): boolean {
    return settings.value.realtime?.enabled === true;
  }

  /** True when the device's changes are being pushed (option on + connected). */
  isActive(serial: string): boolean {
    return isRealtimeActive(this.enabled, this.states.get(serial)?.state);
  }

  /** Subscribes to the backend events. `onStatus` receives pushed statuses. Returns a teardown. */
  start(onStatus: (serial: string, status: DeviceStatus) => void): () => void {
    const offList = api.onBackendEvent<RealtimeStatus[]>(api.REALTIME_STATUS_EVENT, (list) => this.#replace(list));
    const offStatus = api.onBackendEvent<DeviceStatusPush>(api.DEVICE_STATUS_EVENT, (p) => {
      if (this.enabled) onStatus(p.serial, p.status);
    });
    api
      .getRealtimeStatus()
      .then((list) => this.#replace(list))
      .catch(() => {});
    return () => {
      offList();
      offStatus();
    };
  }

  #replace(list: RealtimeStatus[]) {
    for (const serial of [...this.states.keys()]) {
      if (!list.some((s) => s.serial === serial)) this.states.delete(serial);
    }
    for (const s of list) this.states.set(s.serial, s);
  }
}

export const realtime = new RealtimeStore();
