// Global shortcut actions and defaults (same as ACTIONS in src-tauri/src/shortcuts.rs).
// No imports, so api.ts (dev mock) can use it without an import cycle.

/** Action ids, in display order (same as ACTIONS in shortcuts.rs). */
export const SHORTCUT_ACTIONS = [
  "playPause",
  "volumeUp",
  "volumeDown",
  "mute",
  "rev",
  "instantReplay",
  "fwd",
  "home",
  "back",
  "power",
  "showWindow",
] as const;
export type ShortcutAction = (typeof SHORTCUT_ACTIONS)[number];

/** Same defaults as the backend. "" = unbound. */
export const DEFAULT_BINDINGS: Record<ShortcutAction, string> = {
  playPause: "Ctrl+Alt+Space",
  volumeUp: "Ctrl+Alt+PageUp",
  volumeDown: "Ctrl+Alt+PageDown",
  mute: "Ctrl+Alt+End",
  rev: "Ctrl+Alt+F7",
  instantReplay: "Ctrl+Alt+F8",
  fwd: "Ctrl+Alt+F9",
  home: "Ctrl+Alt+Home",
  back: "Ctrl+Alt+Backspace",
  power: "",
  showWindow: "Ctrl+Alt+F10",
};
