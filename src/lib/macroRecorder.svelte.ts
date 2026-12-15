// [macros] Macro recording. Every command sent through RemoteStore (stores.svelte.ts) calls
// `macroRecorder.capture(step)` — the single dispatch point — so while recording, remote buttons,
// keyboard shortcuts, typed text, app launches, channel tuning and searches become steps. The
// commands are still sent to the TV as usual. Kept free of store imports to avoid import cycles.
import type { MacroStep } from "./api";
import { buildRecordedSteps, MACRO_LIMITS, type RecordedAction } from "./macro-steps";

/** Safety cap on raw actions (text characters are merged later, so this is above maxSteps). */
const MAX_ACTIONS = 500;

class MacroRecorder {
  recording = $state(false);
  /** Serial of the device the recording started on. */
  serial = $state<string | null>(null);
  #actions: RecordedAction[] = [];
  /** Number of captured actions (reactive, for the "recording" bar). */
  count = $state(0);

  start(serial: string | null) {
    this.#actions = [];
    this.count = 0;
    this.serial = serial;
    this.recording = true;
  }

  capture(step: MacroStep) {
    if (!this.recording || this.#actions.length >= MAX_ACTIONS) return;
    this.#actions.push({ step: { ...step }, at: Date.now() });
    this.count = this.#actions.length;
  }

  /** Stops and returns the captured steps (waits measured against `delayMs`). */
  stop(delayMs: number = MACRO_LIMITS.defaultDelay): { steps: MacroStep[]; truncated: boolean } {
    const result = buildRecordedSteps(this.#actions, delayMs);
    this.discard();
    return result;
  }

  discard() {
    this.recording = false;
    this.serial = null;
    this.#actions = [];
    this.count = 0;
  }
}

export const macroRecorder = new MacroRecorder();
