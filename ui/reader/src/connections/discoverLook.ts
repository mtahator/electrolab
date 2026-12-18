// How Discover draws its works (design connections-2026-12-16 §18.7, §18.8): colour is the kind
// of work; size is how its citations rank among the works around it, so a work cited 100 times
// among works cited less is drawn as large as one cited 30,000 times among its own. Which works
// a filter leaves. Pure, so it is tested without a window.

import type { DiscoveredWork, Discovery, WorkKind } from "@electropaper/bindings";

/** One colour per kind of work; the same in every theme. */
export const KIND_COLOUR: Record<WorkKind, string> = {
  simulation: "#4f8cf7",
  experimental: "#e8893a",
  theoretical: "#9b6cf0",
  review: "#35b36b",
  field: "#d4b23a",
  data: "#1fb3a6",
  other: "#8a8f98",
};

/** Kinds in the order of the legend. */
export const KIND_ORDER: WorkKind[] = ["simulation", "experimental", "theoretical", "review", "field", "data", "other"];

/** How a work's citations stand among its neighbours: `p` from 0 (cited least) to 1 (most);
 * `above` is how many of the `of` neighbours with a known count it is cited more than. `null`
 * when no source says how often it is cited. */
export type Standing = { p: number; above: number; of: number } | null;

/** Each work's standing among the works linked to it (by citation or by meaning). A rank, not a
 * share of the most cited: 30,000 and 100 citations each at the top of their own neighbours stand
 * the same. A work with no neighbour of known count stands in the middle. */
export function localStanding(d: Pick<Discovery, "works" | "links" | "near">): Standing[] {
  const n = d.works.length;
  const around: Set<number>[] = d.works.map(() => new Set());
  const tie = (a: number, b: number): void => {
    if (a === b || a < 0 || b < 0 || a >= n || b >= n) return;
    around[a]?.add(b);
    around[b]?.add(a);
  };
  for (const l of d.links) tie(l.from, l.to);
  for (const l of d.near) tie(l.a, l.b);
  const count = (i: number): number | null => {
    const c = d.works[i]?.work.cited_by;
    return c === null || c === undefined ? null : c;
  };
  return d.works.map((_, i) => {
    const mine = count(i);
    if (mine === null) return null;
    const others = [...(around[i] ?? [])].map(count).filter((c): c is number => c !== null);
    if (!others.length) return { p: 0.5, above: 0, of: 0 };
    const below = others.filter((c) => c < mine).length;
    const same = others.filter((c) => c === mine).length;
    return { p: (below + same / 2) / others.length, above: below, of: others.length };
  });
}

/** The radius of a work from its standing: 5 to 16; 4 when its citations are unknown. */
export function workRadius(s: Standing, isPaper: boolean): number {
  const r = s === null ? 4 : 5 + 11 * s.p;
  return isPaper ? Math.max(r, 10) : r;
}

/** The kinds present, in legend order, with how many works each has. */
export function kindsPresent(d: Discovery): { kind: WorkKind; n: number }[] {
  const n = new Map<WorkKind, number>();
  for (const w of d.works) n.set(w.kind, (n.get(w.kind) ?? 0) + 1);
  return KIND_ORDER.filter((k) => n.has(k)).map((kind) => ({ kind, n: n.get(kind) ?? 0 }));
}

/** What a filter keeps (design §18.8): works with any of the phrases chosen, from a year, to a
 * year, cited at least so often, reached as a reference or as citing, already in the library. */
export type WorkFilter = {
  phrases: ReadonlySet<string>;
  from: number | null;
  to: number | null;
  minCited: number;
  reached: "all" | "reference" | "citing";
  library: boolean;
};

export const NO_FILTER: WorkFilter = { phrases: new Set(), from: null, to: null, minCited: 0, reached: "all", library: false };

/** The key a phrase is matched by: lower case, its words in the singular ("Buildings" and
 * "building" are one). */
export function phraseKey(p: string): string {
  return p
    .toLowerCase()
    .split(/[\s-]+/)
    .filter(Boolean)
    .map((w) => (w.length > 3 && w.endsWith("s") && !/(ss|is|us)$/.test(w) ? w.slice(0, -1) : w))
    .join(" ");
}

/** How many parts of a filter are set. */
export function filtersSet(f: WorkFilter): number {
  return (f.phrases.size ? 1 : 0) + (f.from !== null || f.to !== null ? 1 : 0) + (f.minCited > 0 ? 1 : 0) + (f.reached !== "all" ? 1 : 0) + (f.library ? 1 : 0);
}

/** Whether a work is kept by a filter. A year or a count the sources do not give is kept out
 * only when that part of the filter is set. */
export function passes(w: Pick<DiscoveredWork, "work" | "reached" | "in_library" | "phrases">, f: WorkFilter): boolean {
  if (f.phrases.size) {
    const mine = new Set((w.phrases ?? []).map(phraseKey));
    if (![...f.phrases].some((p) => mine.has(phraseKey(p)))) return false;
  }
  const year = w.work.year ?? null;
  if ((f.from !== null || f.to !== null) && year === null) return false;
  if (f.from !== null && year !== null && year < f.from) return false;
  if (f.to !== null && year !== null && year > f.to) return false;
  if (f.minCited > 0 && (w.work.cited_by ?? -1) < f.minCited) return false;
  if (f.reached !== "all" && w.reached !== f.reached) return false;
  if (f.library && !w.in_library) return false;
  return true;
}

/** The methods and topics to filter by: the phrases of two works or more, the most used first. */
export function phraseChoices(d: Pick<Discovery, "works">, max = 14): { name: string; n: number }[] {
  const by = new Map<string, { name: string; n: number }>();
  d.works.forEach((w, i) => {
    if (i === 0) return;
    for (const p of w.phrases ?? []) {
      const k = phraseKey(p);
      const e = by.get(k);
      if (e) e.n += 1;
      else by.set(k, { name: p, n: 1 });
    }
  });
  return [...by.values()].filter((e) => e.n >= 2).sort((a, b) => b.n - a.n || a.name.localeCompare(b.name)).slice(0, max);
}

/** A work's short name on the map: "Surname Year" when both are known, else its title cut short. */
export function workLabel(w: { title: string; authors?: string[]; year?: number | null }, max = 28): string {
  const first = (w.authors ?? [])[0]?.trim() ?? "";
  // "Given Family", "Family, Given" or "G. Family": the family name.
  const family = first.includes(",") ? (first.split(",")[0] ?? "").trim() : (first.split(/\s+/).pop() ?? "");
  const usable = /^\p{L}[\p{L}'’-]{1,}$/u.test(family);
  if (usable && w.year) return `${family}${(w.authors ?? []).length > 1 ? " et al." : ""} ${w.year}`;
  const s = w.title.replace(/\s+/g, " ").trim();
  if (s.length <= max) return s;
  const cut = s.slice(0, max - 1);
  const at = cut.lastIndexOf(" ");
  return `${(at > max * 0.5 ? cut.slice(0, at) : cut).replace(/[\s,:;–-]+$/, "")}…`;
}

/** The works of a group, the most cited first, then the most alike to the paper. */
export function byWeight(d: Discovery, ids: readonly number[]): number[] {
  return [...ids].sort((a, b) => (d.works[b]?.work.cited_by ?? -1) - (d.works[a]?.work.cited_by ?? -1) || (d.works[b]?.similarity ?? 0) - (d.works[a]?.similarity ?? 0) || a - b);
}

/** A name to read with its first letter written large ("building" → "Building"). */
export function capital(s: string): string {
  return s ? s.charAt(0).toLocaleUpperCase() + s.slice(1) : s;
}
