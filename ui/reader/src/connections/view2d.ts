// The flat view of the library map and of Discover (design connections-2026-12-16 §17.5): papers
// placed from the first two axes of their 3D places, fitted to the window, moved and zoomed by
// the person; names placed so none covers another; only the strongest links drawn until a paper
// is pointed at. Pure, so it is tested without a window.

export interface Pt {
  x: number;
  y: number;
}

/** Pan (pixels) and zoom (1 is fitted) the person chose. */
export interface View {
  x: number;
  y: number;
  k: number;
}

export const FITTED: View = { x: 0, y: 0, k: 1 };

/** How map places (−1…1) become pixels before the person's pan and zoom. */
export interface Fit {
  /** Pixels per map unit. */
  s: number;
  /** The map point at the centre of the window. */
  cx: number;
  cy: number;
}

/**
 * The fit that shows every point in a window of `w`×`h`, `pad` pixels from each side (names need
 * room). Map y grows upwards; screen y downwards.
 */
export function fitTo(points: readonly Pt[], w: number, h: number, pad: number): Fit {
  if (points.length === 0) return { s: Math.min(w, h) / 2, cx: 0, cy: 0 };
  let x0 = Infinity;
  let x1 = -Infinity;
  let y0 = Infinity;
  let y1 = -Infinity;
  for (const p of points) {
    x0 = Math.min(x0, p.x);
    x1 = Math.max(x1, p.x);
    y0 = Math.min(y0, p.y);
    y1 = Math.max(y1, p.y);
  }
  const spanX = Math.max(x1 - x0, 0.05);
  const spanY = Math.max(y1 - y0, 0.05);
  const s = Math.max(1, Math.min((w - 2 * pad) / spanX, (h - 2 * pad) / spanY));
  return { s, cx: (x0 + x1) / 2, cy: (y0 + y1) / 2 };
}

/** A map point on the screen. */
export function toScreen(p: Pt, fit: Fit, view: View, w: number, h: number): Pt {
  return {
    x: w / 2 + view.x + (p.x - fit.cx) * fit.s * view.k,
    y: h / 2 + view.y - (p.y - fit.cy) * fit.s * view.k,
  };
}

/** Zoom by `factor` keeping the point under the pointer (`px`, `py`) where it is; within 0.5–8. */
export function zoomAt(view: View, factor: number, px: number, py: number, w: number, h: number): View {
  const k = Math.max(0.5, Math.min(8, view.k * factor));
  const f = k / view.k;
  // The screen point stays: px = w/2 + x + d·k  ⇒  x' = (px − w/2) − (px − w/2 − x)·f.
  return { k, x: px - w / 2 - (px - w / 2 - view.x) * f, y: py - h / 2 - (py - h / 2 - view.y) * f };
}

/** The edges drawn before anything is pointed at: each paper's strongest, and every edge of at least `min`. */
export function strongEdges(edges: readonly { a: string; b: string; confidence: number }[], min = 0.75): Set<number> {
  const best = new Map<string, number>();
  edges.forEach((e, i) => {
    for (const p of [e.a, e.b]) {
      const j = best.get(p);
      if (j === undefined || (edges[j]?.confidence ?? 0) < e.confidence) best.set(p, i);
    }
  });
  const out = new Set(best.values());
  edges.forEach((e, i) => {
    if (e.confidence >= min) out.add(i);
  });
  return out;
}

/** The convex hull of points, counter-clockwise (Andrew's monotone chain). */
export function hull(points: readonly Pt[]): Pt[] {
  const ps = [...points].sort((a, b) => a.x - b.x || a.y - b.y);
  if (ps.length <= 2) return ps;
  const cross = (o: Pt, a: Pt, b: Pt): number => (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
  const lower: Pt[] = [];
  for (const p of ps) {
    while (lower.length >= 2 && cross(lower[lower.length - 2] as Pt, lower[lower.length - 1] as Pt, p) <= 0) lower.pop();
    lower.push(p);
  }
  const upper: Pt[] = [];
  for (const p of [...ps].reverse()) {
    while (upper.length >= 2 && cross(upper[upper.length - 2] as Pt, upper[upper.length - 1] as Pt, p) <= 0) upper.pop();
    upper.push(p);
  }
  return [...lower.slice(0, -1), ...upper.slice(0, -1)];
}

/** A title cut at a word to at most `max` characters, with "…" when cut. */
export function shortTitle(title: string, max = 42): string {
  const s = title.replace(/\s+/g, " ").trim();
  if (s.length <= max) return s;
  const cut = s.slice(0, max - 1);
  const at = cut.lastIndexOf(" ");
  return `${(at > max * 0.5 ? cut.slice(0, at) : cut).replace(/[\s,:;–-]+$/, "")}…`;
}

export interface LabelWish {
  id: string;
  /** The dot the name belongs to. */
  x: number;
  y: number;
  r: number;
  /** Width and height of the text. */
  w: number;
  h: number;
  /** Must be placed (pointed at or chosen), even over others. */
  must?: boolean;
  /** Centred above the point first (a topic's name over its shape), else beside it. */
  above?: boolean;
}

export interface Placed {
  id: string;
  /** Top-left of the text box. */
  x: number;
  y: number;
  w: number;
  h: number;
}

const overlaps = (a: { x: number; y: number; w: number; h: number }, b: { x: number; y: number; w: number; h: number }): boolean =>
  a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

/**
 * Names placed in the order given (most wanted first): right of the dot, else left, above,
 * below, then beside it a line higher or lower, then above or below slid in from the window's
 * edge (above first for `above`, which slides in at once), wherever it covers no name placed
 * before, no other dot and stays in the window (`w`×`h`, less `blocked` areas such as the
 * legend). A name with nowhere to go is left out unless it must be shown, then it takes its first
 * place.
 */
export function placeLabels(wishes: readonly LabelWish[], dots: readonly { x: number; y: number; r: number }[], w: number, h: number, blocked: readonly { x: number; y: number; w: number; h: number }[] = []): Placed[] {
  const placed: Placed[] = [];
  const gap = 4;
  for (const l of wishes) {
    const right = { id: l.id, x: l.x + l.r + gap, y: l.y - l.h / 2, w: l.w, h: l.h };
    const left = { id: l.id, x: l.x - l.r - gap - l.w, y: l.y - l.h / 2, w: l.w, h: l.h };
    const up = { id: l.id, x: l.x - l.w / 2, y: l.y - l.r - gap - l.h, w: l.w, h: l.h };
    const down = { id: l.id, x: l.x - l.w / 2, y: l.y + l.r + gap, w: l.w, h: l.h };
    // Beside the dot but a line higher or lower, for a dot with neighbours level with it.
    const rightUp = { ...right, y: l.y - l.r - l.h };
    const rightDown = { ...right, y: l.y + l.r };
    const leftUp = { ...left, y: l.y - l.r - l.h };
    const leftDown = { ...left, y: l.y + l.r };
    // Kept inside the window when it can be: a name at the edge slides in.
    const inside = (c: Placed): Placed => ({ ...c, x: Math.max(2, Math.min(w - 2 - c.w, c.x)), y: Math.max(2, Math.min(h - 2 - c.h, c.y)) });
    const tries: Placed[] = l.above ? [up, down, right, left].map(inside) : [right, left, up, down, rightUp, rightDown, leftUp, leftDown, inside(up), inside(down)];
    const free = (c: Placed): boolean =>
      c.x >= 2 &&
      c.y >= 2 &&
      c.x + c.w <= w - 2 &&
      c.y + c.h <= h - 2 &&
      !placed.some((p) => overlaps(c, p)) &&
      !blocked.some((b) => overlaps(c, b)) &&
      !dots.some((d) => (d.x !== l.x || d.y !== l.y) && overlaps(c, { x: d.x - d.r, y: d.y - d.r, w: 2 * d.r, h: 2 * d.r }));
    const spot = tries.find(free) ?? (l.must ? tries[0] : undefined);
    if (spot) placed.push(spot);
  }
  return placed;
}

/** A sentence about two papers with "paper A" and "paper B" put as `a` and `b` (design §10.4). */
export function nameSides(sentence: string, a: string, b: string): { text: string; side?: "a" | "b" }[] {
  const out: { text: string; side?: "a" | "b" }[] = [];
  const re = /\b(?:the\s+)?paper\s+([AB])\b(['’]s)?/gi;
  let last = 0;
  for (let m = re.exec(sentence); m; m = re.exec(sentence)) {
    if (m.index > last) out.push({ text: sentence.slice(last, m.index) });
    const side = (m[1] ?? "A").toUpperCase() === "A" ? "a" : "b";
    out.push({ text: (side === "a" ? a : b) + (m[2] ?? ""), side });
    last = m.index + m[0].length;
  }
  if (last < sentence.length) out.push({ text: sentence.slice(last) });
  return out;
}
