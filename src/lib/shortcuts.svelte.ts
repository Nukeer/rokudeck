// Global shortcuts + start with Windows: types mirroring src-tauri/src/{shortcuts,autostart}.rs,
// defaults, key-combo capture and the "target TV follows the selection" sync.
import * as api from "./api";
import { settings, updateSettings, type SettingsPatch } from "./settings.svelte";
import { remote } from "./stores.svelte";
import { DEFAULT_BINDINGS, SHORTCUT_ACTIONS, type ShortcutAction } from "./shortcut-defaults";

export { DEFAULT_BINDINGS, SHORTCUT_ACTIONS, type ShortcutAction };

export interface ShortcutsSettings {
  enabled: boolean;
  /** Action id → accelerator ("Ctrl+Alt+Space"); "" = unbound; missing = default. */
  bindings: Partial<Record<string, string>>;
  /** [macros] Macro id → accelerator; missing or "" = unbound. Status ids: `macro:<id>`. */
  macroBindings?: Partial<Record<string, string>>;
  /** Serial of the TV that receives the commands (the one selected in the UI). */
  targetSerial: string | null;
}

export interface AutostartSettings {
  enabled: boolean;
  startMinimized: boolean;
}

export const DEFAULT_AUTOSTART: AutostartSettings = { enabled: false, startMinimized: true };

// `SettingsPatch` (DeepPartial) doesn't recurse into optional fields, so partial sub-objects are
// typed here. Both go through the normal JSON Merge Patch `update_settings` path.
export const patchShortcuts = (p: {
  enabled?: boolean;
  bindings?: Record<string, string> | null;
  /** `null` for an id removes its binding (JSON Merge Patch). */
  macroBindings?: Record<string, string | null> | null;
}) =>
  updateSettings({ shortcuts: p } as unknown as SettingsPatch);
export const patchAutostart = (p: Partial<AutostartSettings>) =>
  updateSettings({ autostart: p } as unknown as SettingsPatch);

/** Prefix of a macro binding id in the registration status (`macro:<id>`, as in shortcuts.rs). */
export const MACRO_BINDING_PREFIX = "macro:";

/** Accelerator bound to the macro ("" = unbound). */
export function macroBindingOf(s: ShortcutsSettings | undefined, macroId: string): string {
  return s?.macroBindings?.[macroId] ?? "";
}

/** Effective binding of `action` (falls back to the default when missing). */
export function bindingOf(s: ShortcutsSettings | undefined, action: ShortcutAction): string {
  return s?.bindings?.[action] ?? DEFAULT_BINDINGS[action];
}

const MODIFIER_CODES = new Set([
  "ControlLeft", "ControlRight", "AltLeft", "AltRight", "ShiftLeft", "ShiftRight", "MetaLeft", "MetaRight", "OSLeft", "OSRight",
]);

/** KeyboardEvent.code → key name accepted by the backend (global-hotkey parser). */
function keyName(code: string): string | null {
  let m: RegExpMatchArray | null;
  if ((m = code.match(/^Key([A-Z])$/))) return m[1];
  if ((m = code.match(/^Digit([0-9])$/))) return m[1];
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  if (/^Numpad([0-9]|Add|Subtract|Multiply|Divide|Decimal|Enter|Equal)$/.test(code)) return code;
  if (code.startsWith("Arrow")) return code.slice(5);
  const known = [
    "Space", "Enter", "Tab", "Backspace", "Delete", "Insert", "Home", "End", "PageUp", "PageDown",
    "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Quote", "Backquote",
    "Comma", "Period", "Slash", "PrintScreen", "ScrollLock", "Pause",
    "MediaPlayPause", "MediaStop", "MediaTrackNext", "MediaTrackPrevious",
    "AudioVolumeUp", "AudioVolumeDown", "AudioVolumeMute",
  ];
  return known.includes(code) ? code : null;
}

export type CaptureResult =
  | { kind: "pending" } // only modifiers so far
  | { kind: "cancel" }
  | { kind: "clear" }
  | { kind: "needsModifier" }
  | { kind: "unsupported" }
  | { kind: "combo"; accelerator: string };

/**
 * Interprets a keydown while recording. Esc cancels and Backspace (alone) clears; a combo needs
 * Ctrl, Alt or Win (Shift alone would block typing), same rule as the backend.
 */
export function captureCombo(e: Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">): CaptureResult {
  const hasMod = e.ctrlKey || e.altKey || e.metaKey;
  if (MODIFIER_CODES.has(e.code)) return { kind: "pending" };
  if (!hasMod && !e.shiftKey && e.code === "Escape") return { kind: "cancel" };
  if (!hasMod && !e.shiftKey && e.code === "Backspace") return { kind: "clear" };
  const key = keyName(e.code);
  if (!key) return { kind: "unsupported" };
  if (!hasMod) return { kind: "needsModifier" };
  const parts = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super", key];
  return { kind: "combo", accelerator: parts.filter(Boolean).join("+") };
}

/** Normalized form for duplicate checks ("control+alt+space" == "Ctrl+Alt+Space"). */
export function normalizeAccelerator(accel: string): string {
  const parts = accel.split("+").map((p) => p.trim().toLowerCase()).filter(Boolean);
  const alias: Record<string, string> = { control: "ctrl", option: "alt", cmd: "super", command: "super", meta: "super" };
  const mods = new Set<string>();
  let key = "";
  for (const p of parts) {
    const a = alias[p] ?? p;
    if (["ctrl", "alt", "shift", "super"].includes(a)) mods.add(a);
    else key = a.replace(/^key(?=[a-z]$)/, "").replace(/^digit(?=[0-9]$)/, "").replace(/^arrow/, "");
  }
  return [...["ctrl", "alt", "shift", "super"].filter((m) => mods.has(m)), key].join("+");
}

/** Shows an accelerator with Windows-style names ("Super" → "Win"). */
export function displayAccelerator(accel: string): string {
  return accel.split("+").map((p) => (p.trim().toLowerCase() === "super" ? "Win" : p.trim())).join(" + ");
}

/**
 * Keeps the backend's shortcut target in sync with the selected TV. Call once during App init.
 * A null selection (e.g. before discovery finishes) keeps the last target.
 */
export function trackShortcutTarget() {
  $effect(() => {
    const serial = remote.selectedSerial;
    if (!serial) return;
    api
      .setShortcutTarget(serial)
      // The backend emits `settings-changed`; the dev mock doesn't, so reload the settings there.
      .then(async () => {
        if (!api.isTauri) settings.value = await api.getSettings();
      })
      .catch((e) => console.warn("[shortcuts] target", e));
  });
}
