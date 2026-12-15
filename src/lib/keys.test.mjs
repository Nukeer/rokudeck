// Self-check for keys.ts. Run with: node --test src/lib/keys.test.mjs (Node >= 22.18 strips TS types).
import { test } from "node:test";
import assert from "node:assert/strict";
import { shouldForwardKey } from "./keys.ts";

/** Fake element: `ancestors` lists selectors matched by closest(); `focusVisible` = keyboard focus. */
function el(tagName, { attrs = {}, type, editable = false, ancestors = [], focusVisible = true } = {}) {
  return {
    tagName,
    type,
    isContentEditable: editable,
    getAttribute: (n) => (n in attrs ? attrs[n] : null),
    closest: (sel) => (sel.split(",").some((s) => ancestors.includes(s.trim())) ? {} : null),
    matches: (sel) => (sel === ":focus-visible" ? focusVisible : false),
  };
}
const key = (k, target, extra = {}) => ({ key: k, target, ...extra });

test("forwards remote keys when nothing is focused", () => {
  for (const k of ["ArrowUp", "ArrowLeft", "Enter", "Backspace", "Escape", " ", "h", "+"]) {
    assert.equal(shouldForwardKey(key(k, null)), true, k);
    assert.equal(shouldForwardKey(key(k, el("BODY"))), true, k);
  }
});

test("never forwards with modifiers or when already handled", () => {
  assert.equal(shouldForwardKey(key("ArrowUp", null, { altKey: true })), false);
  assert.equal(shouldForwardKey(key("h", null, { ctrlKey: true })), false);
  assert.equal(shouldForwardKey(key("m", null, { metaKey: true })), false);
  assert.equal(shouldForwardKey(key("Enter", null, { defaultPrevented: true })), false);
});

test("text fields, selects, textareas and contenteditable keep every key", () => {
  for (const target of [
    el("INPUT", { type: "text" }),
    el("INPUT", { type: "number" }),
    el("INPUT", { type: "search" }),
    el("TEXTAREA"),
    el("SELECT"),
    el("DIV", { editable: true }),
  ]) {
    for (const k of ["ArrowLeft", "Enter", "Backspace", " ", "h"]) assert.equal(shouldForwardKey(key(k, target)), false, `${target.tagName} ${k}`);
  }
});

test("keys stay inside dialogs, popovers, menus and data-local-keys areas", () => {
  for (const anc of ['[role="dialog"]', '[role="alertdialog"]', "dialog", '[role="menu"]', '[role="listbox"]', "[data-local-keys]"]) {
    const target = el("BUTTON", { ancestors: [anc], focusVisible: false });
    for (const k of ["Escape", "ArrowDown", "Enter", "Backspace"]) assert.equal(shouldForwardKey(key(k, target)), false, `${anc} ${k}`);
  }
});

test("Enter/Space activate a keyboard-focused control instead of reaching the TV", () => {
  for (const target of [
    el("BUTTON"),
    el("A", { attrs: { href: "#" } }),
    el("INPUT", { type: "checkbox" }),
    el("DIV", { attrs: { role: "switch" } }),
    el("DIV", { attrs: { role: "tab" } }),
  ]) {
    assert.equal(shouldForwardKey(key("Enter", target)), false, target.tagName);
    assert.equal(shouldForwardKey(key(" ", target)), false, target.tagName);
  }
  // Keys without a native meaning on a button still drive the TV.
  assert.equal(shouldForwardKey(key("Backspace", el("BUTTON"))), true);
  assert.equal(shouldForwardKey(key("h", el("BUTTON"))), true);
  assert.equal(shouldForwardKey(key("Escape", el("BUTTON"))), true);
  // A link without href is not activatable.
  assert.equal(shouldForwardKey(key("Enter", el("A"))), true);
});

test("arrows belong to tabs, radio groups and other composite widgets", () => {
  assert.equal(shouldForwardKey(key("ArrowRight", el("BUTTON", { attrs: { role: "tab" } }))), false);
  assert.equal(shouldForwardKey(key("ArrowLeft", el("BUTTON", { attrs: { role: "radio" } }))), false);
  assert.equal(shouldForwardKey(key("ArrowDown", el("INPUT", { type: "radio" }))), false);
  assert.equal(shouldForwardKey(key("Home", el("BUTTON", { ancestors: ['[role="tablist"]'] }))), false);
  assert.equal(shouldForwardKey(key("ArrowUp", el("DIV", { attrs: { role: "slider" } }))), false);
  // On a plain button arrows have no native meaning: they still move the TV cursor.
  assert.equal(shouldForwardKey(key("ArrowUp", el("BUTTON"))), true);
});

test("a control that only kept focus after a mouse click does not swallow keys", () => {
  const clicked = el("BUTTON", { focusVisible: false });
  assert.equal(shouldForwardKey(key("Enter", clicked)), true);
  assert.equal(shouldForwardKey(key(" ", clicked)), true);
  const clickedTab = el("BUTTON", { attrs: { role: "tab" }, ancestors: ['[role="tablist"]'], focusVisible: false });
  assert.equal(shouldForwardKey(key("ArrowRight", clickedTab)), true);
  // ...but text fields always keep their keys, however they were focused.
  assert.equal(shouldForwardKey(key("Enter", el("INPUT", { type: "text", focusVisible: false }))), false);
});

test("the app's focus-modality flag overrides :focus-visible", () => {
  // Chromium makes a clicked button :focus-visible once a key is pressed on it; the app passes
  // focusedByKeyboard() = false in that case, so Enter still reaches the TV.
  const clickedButVisible = el("BUTTON", { focusVisible: true });
  assert.equal(shouldForwardKey(key("Enter", clickedButVisible), false), true);
  assert.equal(shouldForwardKey(key("Enter", clickedButVisible), true), false);
  // Text fields and dialogs are unaffected by the flag.
  assert.equal(shouldForwardKey(key("Enter", el("TEXTAREA")), false), false);
  assert.equal(shouldForwardKey(key("Escape", el("BUTTON", { ancestors: ['[role="dialog"]'] })), false), false);
});
