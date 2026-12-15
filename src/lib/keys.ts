// [a11y] Which keydowns the global handler (App.svelte) may turn into TV remote keys (#17).
//
// The rule: the keyboard works as a remote control only while it is not needed by the page itself.
// A key is NOT forwarded to the TV when
//   1. a modifier is held (Ctrl/Alt/Meta: OS/app shortcuts, Alt+↑/↓ reorders devices) or another
//      handler already called preventDefault();
//   2. focus is in a text field, select, textarea or contenteditable, or in an area marked
//      `data-local-keys` (e.g. the macro editor);
//   3. focus is inside a dialog, popover, menu or listbox (Esc closes it, arrows/Enter belong to it);
//   4. focus is on a control where the key has a native meaning AND that focus came from the
//      keyboard (Tab, or a dialog returning focus): Enter/Space activate buttons, links, tabs,
//      switches...; arrows move within tabs, radio groups, sliders and other composite widgets.
// A button that merely kept focus after a mouse click does not count (see trackFocusModality), so
// Enter still means "OK" on the remote after clicking around.
//
// shouldForwardKey is pure (duck-typed on the event/target) so it runs under `node --test`.

/** Minimal shape of the focused element that the rule looks at. */
export interface KeyTarget {
  tagName?: string;
  isContentEditable?: boolean;
  type?: string;
  getAttribute?(name: string): string | null;
  closest?(selector: string): unknown;
  matches?(selector: string): boolean;
}

export interface KeyEventLike {
  key: string;
  ctrlKey?: boolean;
  metaKey?: boolean;
  altKey?: boolean;
  defaultPrevented?: boolean;
  /** The focused element (a DOM EventTarget in the app, a fake in tests). */
  target?: unknown;
}

const TEXT_INPUT_TYPES = new Set([
  "",
  "text",
  "search",
  "email",
  "url",
  "tel",
  "password",
  "number",
  "date",
  "time",
  "datetime-local",
  "month",
  "week",
  "color",
  "range",
  "file",
]);

/** Containers whose keys belong to them (the key never reaches the TV while focus is inside). */
export const LOCAL_KEYS_SELECTOR =
  '[data-local-keys], dialog, [role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"], [role="tooltip"]';

const ACTIVATABLE_TAGS = new Set(["BUTTON", "A", "SUMMARY", "INPUT"]);
const ACTIVATABLE_ROLES = new Set([
  "button",
  "link",
  "tab",
  "radio",
  "switch",
  "checkbox",
  "menuitem",
  "menuitemradio",
  "menuitemcheckbox",
  "option",
  "treeitem",
]);
/** Roles (on the element or an ancestor) where arrow keys move the selection/value. */
const ARROW_ROLES = new Set(["tab", "radio", "slider", "spinbutton", "option", "menuitem", "treeitem", "gridcell"]);
const ARROW_CONTAINERS = '[role="tablist"], [role="radiogroup"], [role="toolbar"], [role="grid"], [role="tree"], [role="menubar"]';

const ARROWS = new Set(["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End", "PageUp", "PageDown"]);

function isEditable(el: KeyTarget): boolean {
  if (el.isContentEditable) return true;
  const tag = (el.tagName ?? "").toUpperCase();
  if (tag === "TEXTAREA" || tag === "SELECT") return true;
  if (tag === "INPUT") return TEXT_INPUT_TYPES.has((el.type ?? el.getAttribute?.("type") ?? "").toLowerCase());
  return false;
}

function isActivatable(el: KeyTarget): boolean {
  const tag = (el.tagName ?? "").toUpperCase();
  if (ACTIVATABLE_TAGS.has(tag)) return tag !== "A" || el.getAttribute?.("href") != null;
  return ACTIVATABLE_ROLES.has(el.getAttribute?.("role") ?? "");
}

function usesArrows(el: KeyTarget): boolean {
  const tag = (el.tagName ?? "").toUpperCase();
  if (tag === "INPUT" && (el.type ?? "").toLowerCase() === "radio") return true;
  if (ARROW_ROLES.has(el.getAttribute?.("role") ?? "")) return true;
  return el.closest?.(ARROW_CONTAINERS) != null;
}

/**
 * Whether the global handler may send this keydown to the TV. See the rule above.
 * `keyboardFocus`: whether the focused element got focus from the keyboard (default: it matches
 * `:focus-visible`; the app passes `focusedByKeyboard()`, since Chromium also turns a clicked
 * button `:focus-visible` as soon as a key is pressed on it).
 */
export function shouldForwardKey(e: KeyEventLike, keyboardFocus?: boolean): boolean {
  if (e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented) return false;
  const el = e.target as KeyTarget | null | undefined;
  // Focus on <body>/window (nothing focused): the keyboard is the remote.
  if (!el || typeof el.tagName !== "string") return true;
  if (isEditable(el)) return false;
  if (el.closest?.(LOCAL_KEYS_SELECTOR) != null) return false;
  if (!(keyboardFocus ?? el.matches?.(":focus-visible") ?? true)) return true;
  if ((e.key === "Enter" || e.key === " ") && isActivatable(el)) return false;
  if (ARROWS.has(e.key) && usesArrows(el)) return false;
  return true;
}

// --- Focus modality (DOM only) ---

let lastInput: "pointer" | "keyboard" = "keyboard";
let byKeyboard = false;

/** Whether the element that has focus now received it from the keyboard (or from code). */
export function focusedByKeyboard(): boolean {
  return byKeyboard;
}

/** Records how each focus change happened (pointer vs keyboard). Returns a teardown function. */
export function trackFocusModality(): () => void {
  const onPointer = () => (lastInput = "pointer");
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Tab" || e.key === "Escape" || e.key.startsWith("Arrow")) lastInput = "keyboard";
  };
  const onFocus = () => {
    byKeyboard = lastInput === "keyboard";
    lastInput = "keyboard"; // focus moved by code afterwards (dialogs returning focus) counts as keyboard
  };
  window.addEventListener("pointerdown", onPointer, true);
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("focusin", onFocus, true);
  return () => {
    window.removeEventListener("pointerdown", onPointer, true);
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("focusin", onFocus, true);
  };
}
