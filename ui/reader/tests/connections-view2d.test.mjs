// The flat view of the library map and Discover (design connections §17.5). Run with
// `pnpm --filter @electropaper/reader-ui test` (Node 24 runs the TypeScript module directly).
import assert from "node:assert/strict";
import { test } from "node:test";

import { FITTED, fitTo, hull, nameSides, placeLabels, shortTitle, strongEdges, toScreen, zoomAt } from "../src/connections/view2d.ts";

const near = (a, b) => Math.abs(a - b) < 1e-6;

test("the fit shows every point inside the window, away from its sides", () => {
  const pts = [
    { x: -0.9, y: 0.1 },
    { x: 0.3, y: -0.5 },
    { x: 0.6, y: 0.8 },
  ];
  const fit = fitTo(pts, 800, 600, 50);
  for (const p of pts) {
    const q = toScreen(p, fit, FITTED, 800, 600);
    assert.ok(q.x >= 50 - 1e-6 && q.x <= 750 + 1e-6, `${q.x}`);
    assert.ok(q.y >= 50 - 1e-6 && q.y <= 550 + 1e-6, `${q.y}`);
  }
  // A knot of points is spread over the window, not left small in its middle.
  const knot = [
    { x: 0.01, y: 0.02 },
    { x: -0.02, y: 0.0 },
    { x: 0.0, y: -0.03 },
  ];
  const k = fitTo(knot, 800, 600, 50);
  const a = toScreen(knot[0], k, FITTED, 800, 600);
  const b = toScreen(knot[1], k, FITTED, 800, 600);
  assert.ok(Math.hypot(a.x - b.x, a.y - b.y) > 100);
});

test("up on the map is up on the screen", () => {
  const fit = fitTo([{ x: 0, y: -1 }, { x: 0, y: 1 }], 400, 400, 20);
  assert.ok(toScreen({ x: 0, y: 1 }, fit, FITTED, 400, 400).y < toScreen({ x: 0, y: -1 }, fit, FITTED, 400, 400).y);
});

test("zooming keeps the point under the pointer where it is, within its limits", () => {
  const fit = fitTo([{ x: -1, y: -1 }, { x: 1, y: 1 }], 800, 600, 40);
  const p = { x: 0.4, y: -0.2 };
  const before = toScreen(p, fit, FITTED, 800, 600);
  const v = zoomAt(FITTED, 2, before.x, before.y, 800, 600);
  const after = toScreen(p, fit, v, 800, 600);
  assert.ok(near(before.x, after.x) && near(before.y, after.y), `${JSON.stringify([before, after])}`);
  assert.equal(v.k, 2);
  assert.equal(zoomAt(FITTED, 100, 0, 0, 800, 600).k, 8);
  assert.equal(zoomAt(FITTED, 0.01, 0, 0, 800, 600).k, 0.5);
});

test("before anything is pointed at, each paper keeps its strongest link and the strong ones stay", () => {
  const edges = [
    { a: "p1", b: "p2", confidence: 0.95 },
    { a: "p1", b: "p3", confidence: 0.5 },
    { a: "p3", b: "p4", confidence: 0.55 },
    { a: "p2", b: "p4", confidence: 0.8 },
    { a: "p2", b: "p3", confidence: 0.5 },
  ];
  const shown = strongEdges(edges);
  assert.ok(shown.has(0) && shown.has(3), "strong links stay");
  assert.ok(shown.has(2), "p3's best link stays, though weak");
  assert.ok(!shown.has(1) && !shown.has(4), "weak links that are no paper's best go");
});

test("a hull holds every point and only the outer ones", () => {
  const pts = [
    { x: 0, y: 0 },
    { x: 2, y: 0 },
    { x: 2, y: 2 },
    { x: 0, y: 2 },
    { x: 1, y: 1 },
  ];
  const h = hull(pts);
  assert.equal(h.length, 4);
  assert.ok(!h.some((p) => p.x === 1 && p.y === 1));
  assert.equal(hull([{ x: 0, y: 0 }, { x: 1, y: 1 }]).length, 2);
});

test("a long title is cut at a word", () => {
  assert.equal(shortTitle("Short title"), "Short title");
  const s = shortTitle("Theoretical Guarantees for the Statistical Finite Element Method", 30);
  assert.ok(s.length <= 30, s);
  assert.ok(s.endsWith("…"));
  assert.ok(!s.includes("Stat…"), s);
});

test("names cover no other name and no other paper, and leave out what has no room", () => {
  const dots = [
    { x: 100, y: 100, r: 5 },
    { x: 104, y: 100, r: 5 },
    { x: 300, y: 300, r: 5 },
  ];
  const wishes = dots.map((d, i) => ({ id: `p${i}`, x: d.x, y: d.y, r: d.r, w: 60, h: 14 }));
  const placed = placeLabels(wishes, dots, 600, 400);
  for (const a of placed) {
    for (const b of placed) {
      if (a !== b) assert.ok(!(a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h), `${a.id} covers ${b.id}`);
    }
    assert.ok(a.x >= 0 && a.y >= 0 && a.x + a.w <= 600 && a.y + a.h <= 400);
  }
  assert.ok(placed.some((p) => p.id === "p2"));
  // A name with no room is left out, unless it must show.
  const crowded = placeLabels([{ id: "x", x: 5, y: 5, r: 4, w: 900, h: 14 }], [], 600, 400);
  assert.equal(crowded.length, 0);
  const must = placeLabels([{ id: "x", x: 5, y: 5, r: 4, w: 900, h: 14, must: true }], [], 600, 400);
  assert.equal(must.length, 1);
  // A topic's name goes centred above its shape, slid inside the window at an edge.
  const [top] = placeLabels([{ id: "t", x: 300, y: 200, r: 0, w: 80, h: 16, above: true }], [], 600, 400);
  assert.ok(near(top.x, 260) && top.y < 200, JSON.stringify(top));
  const [edge] = placeLabels([{ id: "t", x: 10, y: 200, r: 0, w: 80, h: 16, above: true }], [], 600, 400);
  assert.ok(edge.x >= 2, JSON.stringify(edge));
  // A dot hemmed in left and right, above and below, still gets its name a line higher or
  // lower beside it.
  const hemmed = [
    { x: 300, y: 200, r: 6 },
    { x: 330, y: 200, r: 6 },
    { x: 270, y: 200, r: 6 },
    { x: 300, y: 175, r: 6 },
    { x: 300, y: 225, r: 6 },
  ];
  const [side] = placeLabels([{ id: "h", x: 300, y: 200, r: 6, w: 60, h: 14 }], hemmed, 600, 400);
  assert.ok(side && side.y !== 200 - 7, JSON.stringify(side));
  // A dot at the window's left edge with every place beside it taken gets its name slid in
  // above it.
  const edgeDots = [
    { x: 8, y: 200, r: 6 },
    { x: 40, y: 196, r: 6 },
    { x: 40, y: 214, r: 6 },
  ];
  const [slid] = placeLabels([{ id: "e", x: 8, y: 200, r: 6, w: 120, h: 14 }], edgeDots, 600, 400);
  assert.ok(slid && slid.x >= 2 && slid.y + slid.h <= 194, JSON.stringify(slid));
});

test("paper A and paper B in a sentence become the papers' names", () => {
  const parts = nameSides("Both use PINNs: paper A proposes them, and Paper B's loss compares the two.", "Thermal PINNs", "Quantum PINNs");
  const text = parts.map((p) => p.text).join("");
  assert.equal(text, "Both use PINNs: Thermal PINNs proposes them, and Quantum PINNs's loss compares the two.");
  assert.deepEqual(
    parts.filter((p) => p.side).map((p) => p.side),
    ["a", "b"],
  );
  assert.deepEqual(nameSides("No sides here.", "A", "B"), [{ text: "No sides here." }]);
});
