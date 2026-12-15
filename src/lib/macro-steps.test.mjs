// Self-check for macro-steps.ts. Run with: node --test src/lib/macro-steps.test.mjs (Node >= 22.18 strips TS types).
import { test } from "node:test";
import assert from "node:assert/strict";
import { buildRecordedSteps, macroProblem, moveItem, newMacroId, roundWait, stepProblem } from "./macro-steps.ts";

const key = (k) => ({ kind: "key", key: k });

test("recorded actions become steps with measured waits", () => {
  const { steps, truncated } = buildRecordedSteps(
    [
      { step: key("Home"), at: 0 },
      { step: key("Down"), at: 700 }, // close to the default delay: no wait
      { step: { kind: "launchApp", appId: "12", appName: "Netflix" }, at: 4_120 }, // 3.42 s pause
      { step: key("Select"), at: 60_000 }, // long pause: capped
    ],
    600,
  );
  assert.equal(truncated, false);
  assert.deepEqual(steps, [
    key("Home"),
    key("Down"),
    { kind: "wait", ms: 3400 },
    { kind: "launchApp", appId: "12", appName: "Netflix" },
    { kind: "wait", ms: 30_000 },
    key("Select"),
  ]);
});

test("typed characters merge into one text step", () => {
  const { steps } = buildRecordedSteps([
    { step: { kind: "text", text: "d" }, at: 0 },
    { step: { kind: "text", text: "u" }, at: 300 },
    { step: { kind: "text", text: "na" }, at: 900 },
    { step: key("Enter"), at: 1200 },
    { step: { kind: "text", text: "x" }, at: 5000 },
  ]);
  assert.deepEqual(steps, [{ kind: "text", text: "duna" }, key("Enter"), { kind: "wait", ms: 3800 }, { kind: "text", text: "x" }]);
});

test("input actions are not mutated and long recordings are truncated", () => {
  const first = { step: { kind: "text", text: "a" }, at: 0 };
  buildRecordedSteps([first, { step: { kind: "text", text: "b" }, at: 10 }]);
  assert.equal(first.step.text, "a");
  const many = Array.from({ length: 60 }, (_, i) => ({ step: key("Up"), at: i * 2000 }));
  const { steps, truncated } = buildRecordedSteps(many, 600);
  assert.equal(truncated, true);
  assert.equal(steps.length <= 50, true);
  assert.notEqual(steps[steps.length - 1].kind, "wait");
});

test("roundWait rounds and clamps", () => {
  assert.equal(roundWait(1234), 1200);
  assert.equal(roundWait(20), 100);
  assert.equal(roundWait(99_999), 30_000);
});

test("validation mirrors the backend rules", () => {
  assert.equal(stepProblem(key("Home")), null);
  assert.equal(stepProblem({ kind: "text", text: "" }), "emptyText");
  assert.equal(stepProblem({ kind: "launchApp", appId: "", appName: "" }), "noApp");
  assert.equal(stepProblem({ kind: "tuneChannel", channel: "5.1" }), null);
  assert.equal(stepProblem({ kind: "tuneChannel", channel: "5..1" }), "badChannel");
  assert.equal(stepProblem({ kind: "wait", ms: 99 }), "badWait");
  assert.equal(stepProblem({ kind: "wait", ms: 30_000 }), null);
  assert.equal(stepProblem({ kind: "searchKeyword", keyword: "  " }), "emptyKeyword");
  const ok = { name: "Netflix", delayMs: 600, steps: [key("Home")] };
  assert.equal(macroProblem(ok), null);
  assert.equal(macroProblem({ ...ok, name: " " }), "name");
  assert.equal(macroProblem({ ...ok, delayMs: 10_001 }), "delay");
  assert.equal(macroProblem({ ...ok, steps: [] }), "noSteps");
  assert.equal(macroProblem({ ...ok, steps: Array(51).fill(key("Up")) }), "tooManySteps");
  assert.equal(macroProblem({ ...ok, steps: [{ kind: "wait", ms: 5 }] }), "step");
});

test("ids and reordering", () => {
  assert.match(newMacroId(), /^[A-Za-z0-9_-]{1,64}$/);
  assert.deepEqual(moveItem(["a", "b", "c"], 0, 1), ["b", "a", "c"]);
  assert.deepEqual(moveItem(["a", "b", "c"], 2, -1), ["a", "c", "b"]);
  assert.deepEqual(moveItem(["a", "b"], 0, -1), ["a", "b"]);
});
