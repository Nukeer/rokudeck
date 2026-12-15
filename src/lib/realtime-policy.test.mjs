// Self-check for realtime-policy.ts. Run with: node --test src/lib/realtime-policy.test.mjs (Node >= 22.18 strips TS types).
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  isRealtimeActive,
  mergePushedStatus,
  pollIntervalMs,
  shouldPoll,
  OTHERS_BACKOFF_MS,
  OTHERS_POLL_MS,
  REALTIME_SELECTED_POLL_MS,
  SELECTED_POLL_MS,
} from "./realtime-policy.ts";

test("real time is active only when enabled and connected", () => {
  assert.equal(isRealtimeActive(true, "connected"), true);
  assert.equal(isRealtimeActive(true, "connecting"), false);
  assert.equal(isRealtimeActive(true, "fallback"), false);
  assert.equal(isRealtimeActive(true, undefined), false);
  assert.equal(isRealtimeActive(false, "connected"), false);
});

test("poll intervals", () => {
  assert.equal(pollIntervalMs({ selected: true, realtime: false, errorCount: 0 }), SELECTED_POLL_MS);
  assert.equal(pollIntervalMs({ selected: true, realtime: true, errorCount: 0 }), REALTIME_SELECTED_POLL_MS);
  // Other devices are unchanged by real time.
  assert.equal(pollIntervalMs({ selected: false, realtime: true, errorCount: 0 }), OTHERS_POLL_MS);
  assert.equal(pollIntervalMs({ selected: false, realtime: false, errorCount: 3 }), OTHERS_BACKOFF_MS);
});

test("selected device: every tick without real time, ~5s with it, back to every tick on fallback", () => {
  const now = 100_000;
  const base = { selected: true, errorCount: 0, now };
  assert.equal(shouldPoll({ ...base, realtime: false, lastAttempt: now - 10 }), true);
  assert.equal(shouldPoll({ ...base, realtime: true, lastAttempt: now - 1000 }), false);
  assert.equal(shouldPoll({ ...base, realtime: true, lastAttempt: now - 4000 }), false);
  // Tick jitter: 4.8s counts as 5s.
  assert.equal(shouldPoll({ ...base, realtime: true, lastAttempt: now - 4800 }), true);
  assert.equal(shouldPoll({ ...base, realtime: true, lastAttempt: now - 6000 }), true);
  // Connection dropped -> realtime false -> polls on the next tick.
  assert.equal(shouldPoll({ ...base, realtime: false, lastAttempt: now - 1000 }), true);
  // Never polled.
  assert.equal(shouldPoll({ ...base, realtime: true, lastAttempt: undefined }), true);
});

test("other devices keep the 5s / 30s cadence", () => {
  const now = 100_000;
  const base = { selected: false, realtime: true, now };
  assert.equal(shouldPoll({ ...base, errorCount: 0, lastAttempt: now - 4900 }), false);
  assert.equal(shouldPoll({ ...base, errorCount: 0, lastAttempt: now - 5000 }), true);
  assert.equal(shouldPoll({ ...base, errorCount: 3, lastAttempt: now - 10_000 }), false);
  assert.equal(shouldPoll({ ...base, errorCount: 3, lastAttempt: now - 30_000 }), true);
});

test("pushed status keeps limited and the last power mode", () => {
  const app = { id: "837", name: "YouTube", kind: "appl", version: "1" };
  const prev = { activeApp: null, player: null, powerMode: "PowerOn", limited: true };
  const pushed = { activeApp: app, player: null, powerMode: null, limited: false };
  assert.deepEqual(mergePushedStatus(prev, pushed), { activeApp: app, player: null, powerMode: "PowerOn", limited: true });
  assert.deepEqual(mergePushedStatus(prev, { ...pushed, powerMode: "DisplayOff" }).powerMode, "DisplayOff");
  assert.deepEqual(mergePushedStatus(null, pushed), { ...pushed, powerMode: null, limited: false });
});
