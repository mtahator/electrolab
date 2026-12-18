// "Add to notes" hands its quote to the notes editor of the paper, which takes it once: an editor
// opened again (the panel closed and opened, another paper and back) adds nothing.
// Run with `pnpm --filter @electropaper/reader-ui test`.
import assert from "node:assert/strict";
import { test } from "node:test";

import { quoteBox } from "../src/notes/quotes.ts";

test("a_quote_goes_into_the_notes_once", () => {
  const q = quoteBox();
  q.add("A", "> the claim\n> [p. 4](loc:4/120)\n\n");
  assert.deepEqual(q.take("A"), ["> the claim\n> [p. 4](loc:4/120)\n\n"], "the open editor takes it");
  assert.deepEqual(q.take("A"), [], "an editor opened again finds nothing to add");
});

test("a quote waits for the editor of its own paper", () => {
  const q = quoteBox();
  q.add("B", "b");
  assert.deepEqual(q.take("A"), [], "another paper's editor leaves it");
  assert.deepEqual(q.take("B"), ["b"]);
});

test("quotes added before the editor opens come in the order they were added", () => {
  const q = quoteBox();
  q.add("A", "1");
  q.add("B", "x");
  q.add("A", "2");
  assert.deepEqual(q.take("A"), ["1", "2"]);
  assert.deepEqual(q.take("B"), ["x"]);
});

test("the same quote added twice is added twice", () => {
  const q = quoteBox();
  const before = q.added();
  q.add("A", "same");
  const once = q.added();
  q.add("A", "same");
  assert.notEqual(once, before, "the editors are told");
  assert.notEqual(q.added(), once, "the editors are told again");
  assert.deepEqual(q.take("A"), ["same", "same"]);
});
