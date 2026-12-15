// Self-check for devices.ts. Run with: node --test src/lib/devices.test.mjs (Node >= 22.18 strips TS types).
import { test } from "node:test";
import assert from "node:assert/strict";
import { MAX_ALIAS_CHARS, mergeOrder, moveTo, moveWithin, normalizeAlias, sortByOrder } from "./devices.ts";

test("normalizes and validates nicknames", () => {
  assert.deepEqual(normalizeAlias("  Sala  "), { ok: true, alias: "Sala" });
  assert.deepEqual(normalizeAlias("   "), { ok: true, alias: null });
  assert.deepEqual(normalizeAlias("á".repeat(MAX_ALIAS_CHARS)), { ok: true, alias: "á".repeat(MAX_ALIAS_CHARS) });
  assert.deepEqual(normalizeAlias("a".repeat(MAX_ALIAS_CHARS + 1)), { ok: false, reason: "tooLong" });
  assert.deepEqual(normalizeAlias("TV\nSala"), { ok: false, reason: "control" });
});

test("merges the saved order: unknown serials dropped, new ones appended", () => {
  assert.deepEqual(mergeOrder(["C", "X", "A"], ["A", "B", "C", "D"]), ["C", "A", "B", "D"]);
  assert.deepEqual(mergeOrder([], ["B", "A"]), ["B", "A"]);
  assert.deepEqual(mergeOrder(["A", "A"], ["A"]), ["A"]);
});

test("sorts by the custom order, keeping the rest at the end", () => {
  const items = ["A", "B", "C", "D"].map((serial) => ({ serial }));
  assert.deepEqual(sortByOrder(items, ["C", "A"]).map((x) => x.serial), ["C", "A", "B", "D"]);
});

test("moves a device next to another / up and down inside a group", () => {
  const all = ["A", "B", "C", "D"];
  assert.deepEqual(moveTo(all, "A", "C", true), ["B", "C", "A", "D"]);
  assert.deepEqual(moveTo(all, "D", "A", false), ["D", "A", "B", "C"]);
  // Group = only B and D are shown (e.g. online): moving D up puts it before B.
  assert.deepEqual(moveWithin(all, ["B", "D"], "D", -1), ["A", "D", "B", "C"]);
  assert.deepEqual(moveWithin(all, ["B", "D"], "B", -1), all);
  assert.deepEqual(moveWithin(all, ["B", "D"], "B", 1), ["A", "C", "D", "B"]);
});
