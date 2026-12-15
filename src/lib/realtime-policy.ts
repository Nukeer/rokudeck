// [realtime] Pure polling/fallback rules for the ECP-2 real-time events (no Svelte, no Tauri), so
// they can be tested with `node --test src/lib/realtime-policy.test.mjs`.
import type { DeviceStatus } from "./api";

/** Mirrors `ConnState` in src-tauri/src/ecp2.rs. */
export type RealtimeConnState = "connecting" | "connected" | "fallback";

/** Selected device, normal polling (every tick). */
export const SELECTED_POLL_MS = 1000;
/** Selected device while ECP-2 pushes its changes: polling is only a safety net. */
export const REALTIME_SELECTED_POLL_MS = 5000;
export const OTHERS_POLL_MS = 5000;
export const OTHERS_BACKOFF_MS = 30_000;
/** The poll timer ticks every second; tolerate a little jitter so 5s stays ~5s (not 6s). */
const TICK_SLACK_MS = 250;

/** Real time counts only when the option is on AND the device's connection is up. */
export function isRealtimeActive(enabled: boolean, state: RealtimeConnState | null | undefined): boolean {
  return enabled && state === "connected";
}

export interface PollInput {
  selected: boolean;
  /** `isRealtimeActive(...)` for this device. */
  realtime: boolean;
  /** Undefined when the device was never polled. */
  lastAttempt?: number;
  errorCount: number;
  now: number;
}

/** Interval between status polls of one device. */
export function pollIntervalMs(p: Pick<PollInput, "selected" | "realtime" | "errorCount">): number {
  if (p.selected) return p.realtime ? REALTIME_SELECTED_POLL_MS : SELECTED_POLL_MS;
  return p.errorCount >= 3 ? OTHERS_BACKOFF_MS : OTHERS_POLL_MS;
}

/**
 * Whether to poll now (called every tick). Without real time this is exactly the previous behavior:
 * the selected device every tick, the others every 5s (30s after 3 errors). With real time, the
 * selected device drops to every ~5s; on disconnect it is back to every tick automatically.
 */
export function shouldPoll(p: PollInput): boolean {
  if (p.lastAttempt === undefined) return true;
  if (p.selected && !p.realtime) return true;
  const slack = p.selected ? TICK_SLACK_MS : 0;
  return p.now - p.lastAttempt >= pollIntervalMs(p) - slack;
}

/**
 * Status pushed by ECP-2, merged into the last polled one: `limited` (HTTP ECP restricted) only
 * comes from polling, and a missing power mode keeps the last known value.
 */
export function mergePushedStatus(prev: DeviceStatus | null | undefined, pushed: DeviceStatus): DeviceStatus {
  return {
    ...pushed,
    powerMode: pushed.powerMode ?? prev?.powerMode ?? null,
    limited: prev?.limited ?? false,
  };
}
