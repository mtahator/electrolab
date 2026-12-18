import assert from "node:assert/strict";
import { test } from "node:test";

import { activate, openTab, paperOnScreen, papersShown, session, setShowLibrary, showInOther, splitSame, toggleSplit } from "../src/shell/session.ts";

const paper = (id) => ({ id, title: id, original_name: `${id}.pdf` });

test("one paper split shows it twice, each in its own tab", () => {
  openTab(paper("a"));
  toggleSplit();
  assert.equal(session.panes.length, 2);
  const [left, right] = session.panes.map((p) => p.tabs.find((t) => t.id === p.active));
  assert.equal(left.paper.id, "a");
  assert.equal(right.paper.id, "a");
  assert.notEqual(left.id, right.id, "two views of one paper scroll on their own");
  toggleSplit();
  assert.equal(session.panes.length, 1);
  assert.deepEqual(session.panes[0].tabs.map((t) => t.paper.id), ["a"], "joined, a paper open in both is one tab again");
});

test("split with several papers open shows the one being read in both panes", () => {
  openTab(paper("c"));
  openTab(paper("a"));
  toggleSplit();
  const [left, right] = session.panes;
  assert.equal(left.tabs.find((t) => t.id === left.active).paper.id, "a");
  assert.equal(right.tabs.find((t) => t.id === right.active).paper.id, "a");
  assert.ok(left.tabs.some((t) => t.paper.id === "c"), "the other papers stay where they were");
  showInOther(0, left.tabs.find((t) => t.paper.id === "c").id);
  assert.equal(right.tabs.find((t) => t.id === right.active).paper.id, "c", "a tab opens in the other pane too");
  assert.ok(left.tabs.some((t) => t.paper.id === "c"));
  toggleSplit();
  assert.deepEqual(session.panes[0].tabs.map((t) => t.paper.id).sort(), ["a", "c"]);
});

test("the focused paper opens again beside another", () => {
  openTab(paper("b"));
  toggleSplit();
  assert.equal(session.panes.length, 2);
  splitSame();
  const other = session.panes[0].tabs.find((t) => t.id === session.panes[0].active);
  assert.equal(other.paper.id, "b");
});

test("commands_act_on_the_paper_on_screen", () => {
  if (session.panes.length > 1) toggleSplit();
  openTab(paper("book"));
  assert.equal(paperOnScreen()?.id, "book");
  setShowLibrary(true);
  assert.equal(paperOnScreen(), null, "behind the Library no paper is on screen: Ctrl+Z, Ctrl+S, Ctrl+P, Ctrl+D do nothing to it");
  assert.deepEqual(papersShown(), [], "a mark picked in it no longer shows, so Delete leaves it");
  setShowLibrary(false);
  assert.equal(paperOnScreen()?.id, "book");
  openTab(paper("other"));
  assert.equal(paperOnScreen()?.id, "other");
  assert.ok(!papersShown().includes("book"), "another tab in front: the book is not shown");
  toggleSplit();
  openTab(paper("book"), 1);
  assert.deepEqual([...papersShown()].sort(), ["book", "other"], "split: both papers are shown");
  assert.equal(paperOnScreen()?.id, "book", "commands act on the focused pane");
  activate(0, session.panes[0].active);
  assert.equal(paperOnScreen()?.id, "other");
  toggleSplit();
});
