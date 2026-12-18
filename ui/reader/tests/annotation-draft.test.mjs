// A comment typed into a mark's card is stored after a pause and at once when the card closes,
// whatever closes it (design language §9.3). Run with `pnpm --filter @electropaper/reader-ui test`.
import assert from "node:assert/strict";
import { test } from "node:test";

import { textDraft } from "../src/annotations/draft.ts";

/** Timers that run only when told to. */
function clock() {
  let next = 1;
  const due = new Map();
  return {
    set: (fn) => (due.set(next, fn), next++),
    clear: (id) => due.delete(id),
    run: () => {
      const fns = [...due.values()];
      due.clear();
      for (const f of fns) f();
    },
    waiting: () => due.size,
  };
}

test("a_comment_is_kept_when_the_card_closes", () => {
  const stored = [];
  const c = clock();
  const d = textDraft((id, text) => stored.push([id, text]), 1000, c);
  d.typed("m1", "check this claim");
  assert.equal(d.pending("m1"), true);
  d.flush(); // Esc, a click elsewhere, another tab: the card goes away
  assert.deepEqual(stored, [["m1", "check this claim"]]);
  assert.equal(d.pending("m1"), false);
  assert.equal(c.waiting(), 0);
  d.flush();
  assert.equal(stored.length, 1, "nothing is stored twice");
});

test("typing is stored once after a pause, with the last text", () => {
  const stored = [];
  const c = clock();
  const d = textDraft((id, text) => stored.push([id, text]), 1000, c);
  d.typed("m1", "c");
  d.typed("m1", "ch");
  d.typed("m1", "che");
  assert.equal(c.waiting(), 1);
  c.run();
  assert.deepEqual(stored, [["m1", "che"]]);
});

test("picking another mark stores the first mark's text first", () => {
  const stored = [];
  const d = textDraft((id, text) => stored.push([id, text]), 1000, clock());
  d.typed("m1", "first");
  d.typed("m2", "second");
  assert.deepEqual(stored, [["m1", "first"]]);
  assert.equal(d.pending("m1"), false);
  assert.equal(d.pending("m2"), true);
});
