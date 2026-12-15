// [macros] Pure helpers for key macros (no Svelte, no Tauri): limits mirrored from
// src-tauri/src/macros.rs, turning recorded actions into steps, and validation.
// Self-check: node --test src/lib/macro-steps.test.mjs
import type { Macro, MacroStep } from "./api";

export const MACRO_LIMITS = {
  maxMacros: 30,
  maxSteps: 50,
  maxName: 60,
  maxText: 500,
  maxDelay: 10_000,
  minWait: 100,
  maxWait: 30_000,
  defaultDelay: 600,
} as const;

/** A command sent through the app while recording, with Date.now() when it was sent. */
export interface RecordedAction {
  step: MacroStep;
  at: number;
}

/** A pause longer than the default delay by at least this much becomes a "wait" step. */
export const WAIT_THRESHOLD_MS = 400;
/** Characters typed (typing mode) within this interval are merged into one text step. */
export const TEXT_MERGE_MS = 1500;

/** Rounds to the nearest 100 ms and clamps to the accepted wait range. */
export function roundWait(ms: number): number {
  const r = Math.round(ms / 100) * 100;
  return Math.min(MACRO_LIMITS.maxWait, Math.max(MACRO_LIMITS.minWait, r));
}

/**
 * Turns recorded actions into macro steps: measured pauses noticeably longer than the default
 * delay become "wait" steps (rounded to 100 ms, capped at 30 s; a wait replaces the default
 * delay when running), and consecutive typed characters become a single text step.
 * At most `maxSteps` steps are kept (`truncated` tells whether some were dropped).
 */
export function buildRecordedSteps(
  actions: readonly RecordedAction[],
  delayMs: number = MACRO_LIMITS.defaultDelay,
): { steps: MacroStep[]; truncated: boolean } {
  const steps: MacroStep[] = [];
  let lastAt: number | null = null;
  for (const { step, at } of actions) {
    if (lastAt != null) {
      const gap = Math.max(0, at - lastAt);
      const prev = steps[steps.length - 1];
      if (
        step.kind === "text" &&
        prev?.kind === "text" &&
        gap <= TEXT_MERGE_MS &&
        prev.text.length + step.text.length <= MACRO_LIMITS.maxText
      ) {
        prev.text += step.text;
        lastAt = at;
        continue;
      }
      if (gap - delayMs >= WAIT_THRESHOLD_MS) steps.push({ kind: "wait", ms: roundWait(gap) });
    }
    steps.push({ ...step });
    lastAt = at;
  }
  // A trailing wait would be pointless; it can only appear via truncation below.
  const truncated = steps.length > MACRO_LIMITS.maxSteps;
  const kept = steps.slice(0, MACRO_LIMITS.maxSteps);
  while (kept.length > 0 && kept[kept.length - 1].kind === "wait") kept.pop();
  return { steps: kept, truncated };
}

/** Problem found in a step, as an i18n key suffix under `macros.errors`. */
export type StepProblem = "emptyText" | "textTooLong" | "noApp" | "badChannel" | "badWait" | "emptyKeyword";

export function stepProblem(step: MacroStep): StepProblem | null {
  switch (step.kind) {
    case "key":
      return null;
    case "text":
      if (step.text.length === 0) return "emptyText";
      return [...step.text].length > MACRO_LIMITS.maxText ? "textTooLong" : null;
    case "launchApp":
      return step.appId ? null : "noApp";
    case "tuneChannel":
      return /^\d+(\.\d+)*$/.test(step.channel) && step.channel.length <= 16 ? null : "badChannel";
    case "wait":
      return Number.isInteger(step.ms) && step.ms >= MACRO_LIMITS.minWait && step.ms <= MACRO_LIMITS.maxWait
        ? null
        : "badWait";
    case "searchKeyword":
      return step.keyword.trim() ? null : "emptyKeyword";
  }
}

/** Problem with the macro as a whole (i18n key suffix under `macros.errors`), or null if it can be saved. */
export function macroProblem(m: Pick<Macro, "name" | "steps" | "delayMs">): "name" | "delay" | "noSteps" | "tooManySteps" | "step" | null {
  const name = m.name.trim();
  if (!name || [...name].length > MACRO_LIMITS.maxName) return "name";
  if (!Number.isInteger(m.delayMs) || m.delayMs < 0 || m.delayMs > MACRO_LIMITS.maxDelay) return "delay";
  if (m.steps.length === 0) return "noSteps";
  if (m.steps.length > MACRO_LIMITS.maxSteps) return "tooManySteps";
  return m.steps.some((s) => stepProblem(s) != null) ? "step" : null;
}

/** New macro id (letters, digits, "-" and "_", as the backend requires). */
export function newMacroId(): string {
  return `m-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

/** Moves the item at `index` by `delta` positions (returns a new array; out-of-range is a no-op). */
export function moveItem<T>(list: readonly T[], index: number, delta: number): T[] {
  const to = index + delta;
  const out = [...list];
  if (index < 0 || index >= list.length || to < 0 || to >= list.length) return out;
  const [item] = out.splice(index, 1);
  out.splice(to, 0, item);
  return out;
}
