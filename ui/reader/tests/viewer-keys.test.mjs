// Keys pressed in the page area (the viewer's scroller and what floats in it). A comment, a reply
// or free text being typed keeps typing and caret keys; a focused button keeps Space; the page
// takes the rest. Run with `pnpm --filter @electropaper/reader-ui test`.
import assert from "node:assert/strict";
import { test } from "node:test";

import { pageTakes } from "../src/viewer/keys.ts";

const key = (k, mods = {}) => ({ key: k, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...mods });
const el = (tagName, extra = {}) => ({ tagName, isContentEditable: false, getAttribute: (n) => extra[n] ?? null, ...extra });
const scroller = el("DIV");
const comment = el("TEXTAREA");

test("a_field_in_the_page_keeps_its_keys", () => {
  // A comment being typed keeps Space, Home, End, the page keys and the arrows (they turned the page
  // and closed the card before).
  for (const k of [" ", "Home", "End", "PageUp", "PageDown", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Delete", "Backspace", "Escape", "a"]) {
    assert.equal(pageTakes(key(k), comment), false, k);
    assert.equal(pageTakes(key(k), el("INPUT")), false, k);
    assert.equal(pageTakes(key(k), el("DIV", { isContentEditable: true })), false, k);
  }
  assert.equal(pageTakes(key(" ", { shiftKey: true }), comment), false);
});

test("in a field, caret moves with Alt and editing shortcuts stay with the field", () => {
  assert.equal(pageTakes(key("ArrowLeft", { altKey: true }), comment), false);
  assert.equal(pageTakes(key("ArrowRight", { altKey: true }), comment), false);
  assert.equal(pageTakes(key("z", { ctrlKey: true }), comment), false);
  assert.equal(pageTakes(key("a", { metaKey: true }), comment), false);
});

test("zoom shortcuts still reach the page from a field", () => {
  assert.equal(pageTakes(key("=", { ctrlKey: true }), comment), true);
  assert.equal(pageTakes(key("-", { ctrlKey: true }), comment), true);
  assert.equal(pageTakes(key("0", { ctrlKey: true }), comment), true);
});

test("a focused button keeps Space and Enter, and the page keys still work from it", () => {
  for (const b of [el("BUTTON"), el("SPAN", { role: "button" }), el("DIV", { role: "radio" }), el("SUMMARY")]) {
    assert.equal(pageTakes(key(" "), b), false, b.tagName);
    assert.equal(pageTakes(key("Enter"), b), false, b.tagName);
    assert.equal(pageTakes(key("PageDown"), b), true, b.tagName);
    assert.equal(pageTakes(key("Delete"), b), true, b.tagName);
  }
});

test("the page itself takes its keys", () => {
  for (const k of [" ", "Home", "End", "PageUp", "PageDown", "ArrowDown", "Escape", "Delete"]) assert.equal(pageTakes(key(k), scroller), true, k);
  assert.equal(pageTakes(key(" ", { shiftKey: true }), scroller), true);
  assert.equal(pageTakes(key("ArrowLeft", { altKey: true }), scroller), true);
  assert.equal(pageTakes(key(" "), el("A", { href: "#x" })), true); // Space on a link scrolls, as in a browser
  assert.equal(pageTakes(key(" "), null), true);
});
