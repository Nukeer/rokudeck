// [macros] Key macros. The macros live in the settings (`settings.macros`, src-tauri/src/macros.rs)
// and run in the Rust backend; this store mirrors the runs through `macro-*` events, holds the
// editor draft and drives the recorder (macroRecorder.svelte.ts).
import { SvelteMap } from "svelte/reactivity";
import * as api from "./api";
import type { Macro, MacroFinished, MacroProgress, MacroStep } from "./api";
import { t } from "./i18n/index.svelte";
import { MACRO_LIMITS, newMacroId } from "./macro-steps";
import { macroRecorder } from "./macroRecorder.svelte";
import { settings, updateSettings, type SettingsPatch } from "./settings.svelte";
import { remote, toasts } from "./stores.svelte";
import { displayNameFor } from "./devices.svelte"; // [devices]

/** Mirrors `MacrosSettings` in macros.rs. */
export interface MacrosSettings {
  enabled: boolean;
  items: Macro[];
}

export const MACROS_DEFAULTS: MacrosSettings = { enabled: false, items: [] };

/** Effective settings (backend defaults when the field is missing, e.g. in dev mock mode). */
export function macrosSettings(): MacrosSettings {
  return { ...MACROS_DEFAULTS, ...settings.value.macros };
}

/** Saves part of the macros settings (arrays are replaced as a whole: JSON Merge Patch). */
export function updateMacrosSettings(patch: Partial<MacrosSettings>) {
  return updateSettings({ macros: patch } as SettingsPatch);
}

/** Macro being edited: `id` null = new macro. */
export interface MacroDraft {
  id: string | null;
  name: string;
  delayMs: number;
  steps: MacroStep[];
}

export interface RunState {
  macroId: string;
  /** 0 until the first `macro-progress` arrives. */
  step: number;
  total: number;
}

function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

class MacroStore {
  /** Runs in progress, by device serial. */
  runs = new SvelteMap<string, RunState>();
  draft = $state<MacroDraft | null>(null);
  #initialized = false;

  /** Subscribes to backend events and loads the runs in progress. Returns a teardown function. */
  init(): () => void {
    if (this.#initialized) return () => {};
    this.#initialized = true;
    const offs = [
      api.onBackendEvent<MacroProgress>(api.MACRO_PROGRESS_EVENT, (p) =>
        this.runs.set(p.serial, { macroId: p.macroId, step: p.step, total: p.total }),
      ),
      api.onBackendEvent<MacroFinished>(api.MACRO_FINISHED_EVENT, (f) => {
        this.runs.delete(f.serial);
        const params = { name: f.macroName, device: displayNameFor(f.serial, f.deviceName) };
        if (f.ok) toasts.push(t("macros.finished", params), "info", 3000);
        else if (f.cancelled) toasts.push(t("macros.cancelled", params), "info", 3000);
        else toasts.push(t("macros.failed", { ...params, error: f.error ?? "" }), "error", 8000);
      }),
    ];
    void api
      .getRunningMacros()
      .then((list) => {
        for (const r of list) if (!this.runs.has(r.serial)) this.runs.set(r.serial, { macroId: r.macroId, step: 0, total: 0 });
      })
      .catch((e) => console.warn("[macros] load runs failed", e));
    return () => {
      offs.forEach((off) => off());
      this.#initialized = false;
    };
  }

  get items(): Macro[] {
    return macrosSettings().items;
  }

  /** Runs the macro on the selected device. */
  async run(macroId: string) {
    const serial = remote.selectedSerial;
    if (!serial) return;
    const mac = this.items.find((m) => m.id === macroId);
    this.runs.set(serial, { macroId, step: 0, total: mac?.steps.length ?? 0 });
    try {
      await api.runMacro(macroId, serial);
    } catch (e) {
      if (this.runs.get(serial)?.step === 0) this.runs.delete(serial);
      toasts.push(message(e));
    }
  }

  async cancel(serial: string) {
    try {
      const had = await api.cancelMacro(serial);
      if (!had) this.runs.delete(serial);
    } catch (e) {
      toasts.push(message(e));
    }
  }

  newDraft(steps: MacroStep[] = []) {
    this.draft = { id: null, name: "", delayMs: MACRO_LIMITS.defaultDelay, steps };
  }

  edit(m: Macro) {
    this.draft = { id: m.id, name: m.name, delayMs: m.delayMs, steps: m.steps.map((s) => ({ ...s })) };
  }

  closeDraft() {
    this.draft = null;
  }

  /** Saves the draft (new or existing). Returns false when the backend refused it. */
  async saveDraft(draft: MacroDraft): Promise<boolean> {
    const mac: Macro = {
      id: draft.id ?? newMacroId(),
      name: draft.name.trim(),
      delayMs: draft.delayMs,
      steps: draft.steps.map((s) => ({ ...s })),
    };
    const items = draft.id ? this.items.map((m) => (m.id === draft.id ? mac : m)) : [...this.items, mac];
    if (!draft.id && items.length > MACRO_LIMITS.maxMacros) {
      toasts.push(t("macros.maxMacros", { max: MACRO_LIMITS.maxMacros }));
      return false;
    }
    const ok = await updateMacrosSettings({ items });
    if (ok) this.draft = null;
    return ok;
  }

  /** Deletes the macro and, in the same update, its global shortcut (if any). */
  async remove(id: string) {
    const items = this.items.filter((m) => m.id !== id);
    const bound = settings.value.shortcuts?.macroBindings?.[id] !== undefined;
    if (!bound) {
      await updateMacrosSettings({ items });
      return;
    }
    await updateSettings({ macros: { items }, shortcuts: { macroBindings: { [id]: null } } } as unknown as SettingsPatch);
  }

  startRecording() {
    this.draft = null;
    macroRecorder.start(remote.selectedSerial);
  }

  /** Stops recording and opens the editor with the captured steps. */
  stopRecording() {
    const { steps, truncated } = macroRecorder.stop(MACRO_LIMITS.defaultDelay);
    if (truncated) toasts.push(t("macros.recordTruncated", { max: MACRO_LIMITS.maxSteps }), "info", 5000);
    this.newDraft(steps);
  }
}

export const macros = new MacroStore();
