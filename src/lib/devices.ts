// [devices] Pure helpers for nicknames, custom order and hidden devices (#12).
// Mirrors src-tauri/src/devices.rs. No Svelte/Tauri imports, so `node --test src/lib/devices.test.mjs` can run it.

/** Mirrors `DevicesSettings` in src-tauri/src/devices.rs. */
export interface DevicesSettings {
  /** serial -> nickname. */
  aliases: Record<string, string>;
  /** Custom order (serials). Unknown serials are ignored; new devices go to the end. */
  order: string[];
  /** Serials hidden from the device list and pickers. */
  hidden: string[];
}

export const MAX_ALIAS_CHARS = 40;

const CONTROL = /[\u0000-\u001f\u007f-\u009f]/;

/**
 * Validates and normalizes a nickname typed by the user.
 * `{ ok: true, alias: null }` means "no nickname" (empty after trimming).
 */
export function normalizeAlias(input: string): { ok: true; alias: string | null } | { ok: false; reason: "tooLong" | "control" } {
  const alias = input.trim();
  if (CONTROL.test(alias)) return { ok: false, reason: "control" };
  if ([...alias].length > MAX_ALIAS_CHARS) return { ok: false, reason: "tooLong" };
  return { ok: true, alias: alias === "" ? null : alias };
}

/** Effective order: saved serials that still exist, then the new ones (in the order given). */
export function mergeOrder(order: readonly string[], serials: readonly string[]): string[] {
  const present = new Set(serials);
  const seen = new Set<string>();
  const out: string[] = [];
  for (const s of order) {
    if (present.has(s) && !seen.has(s)) {
      seen.add(s);
      out.push(s);
    }
  }
  for (const s of serials) {
    if (!seen.has(s)) {
      seen.add(s);
      out.push(s);
    }
  }
  return out;
}

/** Sorts items by the custom order; items not in it keep their relative order, at the end. */
export function sortByOrder<T extends { serial: string }>(items: readonly T[], order: readonly string[]): T[] {
  const rank = new Map<string, number>();
  order.forEach((s, i) => {
    if (!rank.has(s)) rank.set(s, i);
  });
  return items
    .map((item, i) => ({ item, i }))
    .sort((a, b) => {
      const ra = rank.get(a.item.serial) ?? order.length + a.i;
      const rb = rank.get(b.item.serial) ?? order.length + b.i;
      return ra - rb;
    })
    .map((x) => x.item);
}

/**
 * Moves `serial` next to `target` (before it, or after it when `after`) inside the full order
 * `all` (already merged with every known serial). Returns the new order.
 */
export function moveTo(all: readonly string[], serial: string, target: string, after: boolean): string[] {
  if (serial === target || !all.includes(serial) || !all.includes(target)) return [...all];
  const out = all.filter((s) => s !== serial);
  const idx = out.indexOf(target) + (after ? 1 : 0);
  out.splice(idx, 0, serial);
  return out;
}

/**
 * Moves `serial` one step up (-1) or down (+1) among `group` (the serials shown together, e.g. the
 * online devices in the sidebar), keeping every other serial of `all` in place. No-op at the edges.
 */
export function moveWithin(all: readonly string[], group: readonly string[], serial: string, delta: -1 | 1): string[] {
  const i = group.indexOf(serial);
  const j = i + delta;
  if (i < 0 || j < 0 || j >= group.length) return [...all];
  return moveTo(all, serial, group[j], delta > 0);
}
