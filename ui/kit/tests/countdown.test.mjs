// A toast's time runs only while nobody is at it: pointed at or focused, it waits, and after the
// pointer leaves it stays at least 2 s more (design language §17.10: Undo for 10 s).
import assert from "node:assert/strict";
import { test } from "node:test";

import { countdown } from "../src/countdown.ts";

/** A clock that moves only when told to. */
function clock() {
  let now = 0;
  let next = 1;
  const due = new Map();
  return {
    set: (fn, ms) => (due.set(next, { fn, at: now + ms }), next++),
    clear: (id) => due.delete(id),
    now: () => now,
    pass(ms) {
      now += ms;
      for (const [id, d] of [...due]) if (d.at <= now) (due.delete(id), d.fn());
    },
  };
}

test("a_toast_waits_while_it_is_held", () => {
  const c = clock();
  let gone = false;
  const t = countdown(10_000, () => (gone = true), c);
  c.pass(4_000);
  t.pause(); // the pointer is over it, or the focus in it
  c.pass(60_000);
  assert.equal(gone, false, "it waits while held");
  t.resume();
  c.pass(5_999);
  assert.equal(gone, false, "the 6 s that were left");
  c.pass(1);
  assert.equal(gone, true);
});

test("a toast lasts its time when nobody is at it", () => {
  const c = clock();
  let gone = false;
  countdown(10_000, () => (gone = true), c);
  c.pass(9_999);
  assert.equal(gone, false, "not after 5 s, as every toast did");
  c.pass(1);
  assert.equal(gone, true);
});

test("let go near its end, a toast stays 2 s more", () => {
  const c = clock();
  let gone = false;
  const t = countdown(5_000, () => (gone = true), c);
  c.pass(4_900);
  t.pause();
  t.resume();
  c.pass(1_999);
  assert.equal(gone, false);
  c.pass(1);
  assert.equal(gone, true);
});

test("pausing twice and stopping are safe", () => {
  const c = clock();
  let gone = 0;
  const t = countdown(1_000, () => (gone += 1), c);
  t.pause();
  t.pause();
  t.resume();
  t.resume();
  t.stop();
  c.pass(10_000);
  t.resume();
  c.pass(10_000);
  assert.equal(gone, 0, "a stopped toast never goes by itself, and nothing runs twice");
});
