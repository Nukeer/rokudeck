// [a11y] Small Svelte actions for dialogs and popovers (#17).

const FOCUSABLE =
  'button:not([disabled]), [href], input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

function focusables(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => !el.closest("[inert]") && el.getClientRects().length > 0);
}

/**
 * Modal dialog focus handling: Tab/Shift+Tab cycle inside `node` (focus can't wander behind the
 * modal) and, when the dialog goes away, focus returns to `returnTo` (capture
 * `document.activeElement` in the component's script, before anything inside autofocuses) or to
 * whatever had focus when the action ran. Escape is left to the caller.
 */
export function focusTrap(node: HTMLElement, returnTo?: HTMLElement | null) {
  const previous = returnTo ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null);
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Tab") return;
    const list = focusables(node);
    if (list.length === 0) {
      e.preventDefault();
      return;
    }
    const first = list[0];
    const last = list[list.length - 1];
    const active = document.activeElement;
    if (e.shiftKey && (active === first || !node.contains(active))) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && (active === last || !node.contains(active))) {
      e.preventDefault();
      first.focus();
    }
  }
  node.addEventListener("keydown", onkeydown);
  return {
    destroy() {
      node.removeEventListener("keydown", onkeydown);
      // After the DOM update, so the trigger is focusable again.
      queueMicrotask(() => {
        if (previous?.isConnected) previous.focus();
      });
    },
  };
}

/**
 * Non-modal popover. Put it on the wrapper holding the trigger and the popover: while `open`,
 * Escape closes it and returns focus to `trigger`, and a pointer down outside the wrapper closes
 * it too. Keys pressed inside the popover never reach the global remote handler (keys.ts treats
 * [role=dialog] as local).
 */
export function dismissible(node: HTMLElement, params: { open: boolean; onclose: () => void; trigger?: HTMLElement | null }) {
  let p = params;
  function onkeydown(e: KeyboardEvent) {
    if (!p.open || e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    p.onclose();
    p.trigger?.focus();
  }
  function onpointerdown(e: PointerEvent) {
    if (p.open && !node.contains(e.target as Node)) p.onclose();
  }
  node.addEventListener("keydown", onkeydown);
  window.addEventListener("pointerdown", onpointerdown, true);
  return {
    update(next: typeof params) {
      p = next;
    },
    destroy() {
      node.removeEventListener("keydown", onkeydown);
      window.removeEventListener("pointerdown", onpointerdown, true);
    },
  };
}
