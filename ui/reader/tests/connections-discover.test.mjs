// How Discover draws its works (design connections §18.7). Run with `pnpm --filter @electropaper/reader-ui test`
// (Node 24 runs the TypeScript module directly).
import assert from "node:assert/strict";
import { test } from "node:test";

import { KIND_COLOUR, KIND_ORDER, NO_FILTER, byWeight, capital, filtersSet, kindsPresent, localStanding, passes, phraseChoices, workLabel, workRadius } from "../src/connections/discoverLook.ts";

const work = (kind, cited_by) => ({ kind, work: { title: "t", cited_by } });

test("size is a work's rank among its neighbours, not a share of the most cited", () => {
  // Two neighbourhoods: 30,000 among 5,000 and 900; 100 among 10 and 3.
  const d = {
    works: [work("other", 5000), work("other", 30000), work("other", 900), work("other", 100), work("other", 10), work("other", 3), work("other", null)],
    links: [
      { from: 1, to: 0 },
      { from: 1, to: 2 },
      { from: 3, to: 4 },
    ],
    near: [{ a: 3, b: 5, similarity: 0.6 }, { a: 5, b: 6, similarity: 0.5 }],
  };
  const s = localStanding(d);
  // Both are first among their own: drawn the same, and large.
  assert.deepEqual(s[1], { p: 1, above: 2, of: 2 });
  assert.deepEqual(s[3], { p: 1, above: 2, of: 2 });
  assert.equal(workRadius(s[1], false), workRadius(s[3], false));
  assert.equal(workRadius(s[1], false), 16);
  // Last among its own is small, whatever its count elsewhere.
  assert.equal(s[4].p, 0);
  assert.ok(workRadius(s[4], false) < workRadius(s[3], false));
  // A count no source gives: no standing, the smallest size; it is left out of its neighbours'.
  assert.equal(s[6], null);
  assert.equal(workRadius(null, false), 4);
  assert.deepEqual(s[5], { p: 0, above: 0, of: 1 });
  // Ties share the middle.
  const tied = localStanding({ works: [work("other", 7), work("other", 7)], links: [{ from: 0, to: 1 }], near: [] });
  assert.equal(tied[0].p, 0.5);
  // Alone: the middle.
  assert.deepEqual(localStanding({ works: [work("other", 7)], links: [], near: [] })[0], { p: 0.5, above: 0, of: 0 });
});

test("the paper itself is never drawn small", () => {
  assert.ok(workRadius(null, true) >= 10);
  assert.ok(workRadius({ p: 0, above: 0, of: 3 }, true) >= 10);
});

test("a filter keeps the works with a phrase chosen, in the years, cited enough, reached so, in the library", () => {
  const w = (o) => ({ work: { title: "t", year: 2019, cited_by: 120, ...o.work }, reached: "reference", in_library: null, phrases: ["Model predictive control", "Building"], ...o });
  const f = (o) => ({ ...NO_FILTER, ...o });
  assert.ok(passes(w({}), NO_FILTER));
  assert.equal(filtersSet(NO_FILTER), 0);
  assert.ok(passes(w({}), f({ phrases: new Set(["model predictive control", "Reinforcement learning"]) })), "any phrase chosen, any case");
  assert.ok(passes(w({}), f({ phrases: new Set(["buildings"]) })), "plural or singular");
  assert.ok(!passes(w({}), f({ phrases: new Set(["Reinforcement learning"]) })));
  assert.ok(passes(w({}), f({ from: 2015, to: 2020 })));
  assert.ok(!passes(w({}), f({ from: 2020 })));
  assert.ok(!passes(w({ work: { year: null } }), f({ to: 2020 })), "no year, out when a year is asked");
  assert.ok(passes(w({}), f({ minCited: 100 })));
  assert.ok(!passes(w({ work: { cited_by: null } }), f({ minCited: 1 })));
  assert.ok(!passes(w({}), f({ reached: "citing" })));
  assert.ok(!passes(w({}), f({ library: true })));
  assert.ok(passes(w({ in_library: "p1" }), f({ library: true })));
  assert.equal(filtersSet(f({ phrases: new Set(["x"]), from: 2000, minCited: 5, reached: "citing", library: true })), 5);
});

test("the phrases to filter by are those of two works or more, the most used first", () => {
  const d = {
    works: [
      { phrases: ["Paper's own"] },
      { phrases: ["Reinforcement learning", "Building"] },
      { phrases: ["reinforcement learning"] },
      { phrases: ["Buildings", "Reinforcement learning", "Kriging"] },
    ],
  };
  assert.deepEqual(phraseChoices(d), [
    { name: "Reinforcement learning", n: 3 },
    { name: "Building", n: 2 },
  ]);
});

test("every kind has its own colour and the legend lists the kinds present", () => {
  assert.equal(new Set(KIND_ORDER.map((k) => KIND_COLOUR[k])).size, KIND_ORDER.length);
  const d = { works: [work("other", 1), work("simulation", 40), work("experimental", 900), work("simulation", 2)] };
  assert.deepEqual(kindsPresent(d), [
    { kind: "simulation", n: 2 },
    { kind: "experimental", n: 1 },
    { kind: "other", n: 1 },
  ]);
});

test("a work's short name is its first author and year, else its title cut short", () => {
  assert.equal(workLabel({ title: "Physics-informed neural networks", authors: ["Maziar Raissi", "Paris Perdikaris"], year: 2019 }), "Raissi et al. 2019");
  assert.equal(workLabel({ title: "A paper", authors: ["Raissi, Maziar"], year: 2019 }), "Raissi 2019");
  // No year, or an author that is no name: the title, cut at a word.
  assert.equal(workLabel({ title: "Physics-informed neural networks: a deep learning framework", authors: ["M Raissi"] }), "Physics-informed neural…");
  assert.equal(workLabel({ title: "Short title", authors: ["2019"], year: 2019 }), "Short title");
});

test("a group's works go most cited first, and its name starts with a capital", () => {
  const w = (cited_by, similarity) => ({ work: { title: "", cited_by }, similarity });
  const d = { works: [w(null, 1), w(5, 0.2), w(null, 0.9), w(500, 0.1)] };
  assert.deepEqual(byWeight(d, [1, 2, 3]), [3, 1, 2]);
  assert.equal(capital("building"), "Building");
  assert.equal(capital(""), "");
});
