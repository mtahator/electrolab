// Discover from one paper (design connections-2026-12-16 §18, §18.7, §18.8, §17.5): its own
// bibliography, its references and the works citing it, as many levels as chosen; the works most
// alike to it are kept. They are drawn flat by default, like the library map: works close in
// meaning sit together, in shaded groups named by what they share, coloured by kind, sized by how
// their citations rank among the works around them, each with a short name that covers no other.
// The pane beside it lists the groups and the works already in the library; a work chosen shows
// how it was reached, its abstract, what it is closest to, how to open or add it, and how to walk
// on from it and add what is found. A filter keeps works by method or topic, years, citations,
// how they were reached. "What links them" is an action of its own: it names each link by the
// phrase both works share. 3D is one click away.

import type { DiscoveredWork, Discovery, LinkTopic, LinkTopics, WorkKind } from "@electropaper/bindings";
import { BusError } from "@electropaper/bindings";
import type { MessageKey } from "@electropaper/kit";
import { Button, Icon, IconButton, Segmented, showToast, t } from "@electropaper/kit";
import { For, type JSX, Show, createEffect, createMemo, createSignal, onCleanup, onMount } from "solid-js";

import { bus, cancelCall, onBusEvent, openExternal } from "../host";
import { byline, fetchCopy, openPaper } from "../references/state";
import { KIND_COLOUR, NO_FILTER, type Standing, type WorkFilter, byWeight, capital, filtersSet, kindsPresent, localStanding, passes, phraseChoices, phraseKey, workLabel, workRadius } from "./discoverLook";
import { FIELD_HUES, flatOf, isDark, legendRect } from "./MapView";
import { type Camera, DEFAULT_CAMERA, clamp, pick, project, toSegment } from "./scene";
import { relationWords } from "./Shared";
import { FITTED, type Pt, type View, fitTo, hull, placeLabels, shortTitle, toScreen, zoomAt } from "./view2d";


/** How a work is linked to the paper, in words. */
export function reachedText(d: Discovery, i: number, title: (k: number) => string): string {
  const w = d.works[i];
  if (!w || w.level === 0) return t("discover.this_paper");
  if (w.level === 1) return w.reached === "reference" ? t("discover.cited_by_paper") : t("discover.cites_paper");
  const via = w.via ?? 0;
  return t(w.reached === "reference" ? "discover.reference_of" : "discover.citing_of", { level: w.level, via: title(via) });
}

type Picked = { kind: "work"; index: number } | { kind: "group"; index: number } | { kind: "topic"; name: string } | null;

/** A link of a work, told from that work. */
type WorkLinkTold = { other: number; topic: string | null; how: "cites" | "cited" | "near"; link: LinkTopic };

/** What a link of a walk is about, in words: the kind of thing, and the thing as each work names it. */
export function linkAbout(l: LinkTopic): { tag: "method" | "equation" | "terms"; label: string; text: string } | null {
  if (!l.topic) return null;
  const two = !!l.a_name && !!l.b_name;
  if (l.kind === "method") {
    if (two && l.relation) return { tag: "method", label: t("connections.shared.methods_related"), text: `${l.a_name} ${relationWords(l.relation)} ${l.b_name}` };
    if (two) return { tag: "method", label: t("connections.shared.method_names"), text: `${l.a_name} = ${l.b_name}` };
    return { tag: "method", label: t("connections.shared.method"), text: capital(l.topic) };
  }
  if (l.kind === "equation") return { tag: "equation", label: t("connections.shared.equation"), text: two ? `${capital(l.topic)}: ${l.a_name} ↔ ${l.b_name}` : capital(l.topic) };
  return { tag: "terms", label: t("discover.topic_phrase"), text: capital(l.topic) };
}

/** A journal of the walk: its works, its colour, and the groups it sits in. */
export type Journal = { name: string; works: number[]; colour: string; groups: number[] };
/** At most this many journals get a colour of their own. */
const MOST_JOURNALS = 10;

/** The journals of a walk, the most works first. */
export function journalsOf(d: Discovery, dark: boolean): Journal[] {
  const by = new Map<string, { name: string; works: number[] }>();
  d.works.forEach((w, i) => {
    const name = w.work.venue?.trim();
    if (!name) return;
    const k = name.toLowerCase();
    const j = by.get(k) ?? { name, works: [] };
    j.works.push(i);
    by.set(k, j);
  });
  return [...by.values()]
    .sort((x, y) => y.works.length - x.works.length || x.name.localeCompare(y.name))
    .slice(0, MOST_JOURNALS)
    .map((j, n) => ({
      ...j,
      colour: `hsl(${FIELD_HUES[n % FIELD_HUES.length] ?? 212}, 70%, ${dark ? 62 : 44}%)`,
      groups: [...new Set(j.works.flatMap((i) => (d.works[i]?.cluster ?? null) === null ? [] : [d.works[i]?.cluster as number]))],
    }));
}

/** Whether two records are the same work: by DOI, else by title. */
const sameWork = (a: DiscoveredWork["work"] | undefined, b: DiscoveredWork["work"] | undefined): boolean => {
  if (!a || !b) return false;
  const da = a.ids?.doi?.toLowerCase();
  const db = b.ids?.doi?.toLowerCase();
  if (da && db) return da === db;
  return a.title.trim().toLowerCase() === b.title.trim().toLowerCase();
};
type Mode = "flat" | "depth";

const stored = (): Mode => {
  try {
    return globalThis.localStorage?.getItem("ep.discover-mode") === "depth" ? "depth" : "flat";
  } catch {
    return "flat";
  }
};

export function DiscoverView(props: { paper: { id: string; title?: string | null; original_name?: string }; onClose: () => void }): JSX.Element {
  const [levels, setLevels] = createSignal<"1" | "2" | "3">("1");
  const [perWork, setPerWork] = createSignal<"5" | "10" | "20">("10");
  const [found, setFound] = createSignal<Discovery | null>(null);
  const [running, setRunning] = createSignal(false);
  const [progress, setProgress] = createSignal<{ level: number; read: number; works: number } | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  let callId: string | null = null;

  const run = async (again: boolean): Promise<void> => {
    setRunning(true);
    setError(null);
    setProgress(null);
    callId = crypto.randomUUID();
    try {
      const d = await bus("connections.discover", { paper: props.paper.id, levels: Number(levels()), per_work: Number(perWork()), again, kept_only: false }, { id: callId });
      setFound(d);
      setTopics(null);
      setPicked(null);
      setView(FITTED);
    } catch (e) {
      const code = e instanceof BusError ? (e.error.code === "failed" ? e.error.kind : e.error.code) : "";
      if (code !== "cancelled") setError(code === "network_off" ? t("discover.network_off") : e instanceof Error ? e.message : String(e));
    } finally {
      setRunning(false);
      callId = null;
    }
  };
  const stop = (): void => {
    if (callId) void cancelCall(callId);
  };
  /** Walk on from one work of the map and add what is found to it (design §18.8). */
  const more = async (from: number, moreLevels: number, morePer: number): Promise<void> => {
    const d = found();
    if (!d) return;
    const was = d.works[from]?.work;
    const before = d.works.length;
    setRunning(true);
    setError(null);
    setProgress(null);
    callId = crypto.randomUUID();
    try {
      const g = await bus("connections.discover_more", { paper: props.paper.id, levels: d.levels, per_work: d.per_work, from, more_levels: moreLevels, more_per_work: morePer }, { id: callId });
      const hadTopics = topics() !== null;
      setTopics(null);
      setFound(g);
      const at = g.works.findIndex((w) => sameWork(w.work, was));
      setPicked(at >= 0 ? { kind: "work", index: at } : null);
      const n = g.works.length - before;
      const name = was ? workLabel(was) : "";
      showToast(n > 0 ? t("discover.more_added", { n, name }) : t("discover.more_none", { name }));
      if (hadTopics) void readTopics();
    } catch (e) {
      const code = e instanceof BusError ? (e.error.code === "failed" ? e.error.kind : e.error.code) : "";
      if (code !== "cancelled") showToast(code === "network_off" ? t("discover.network_off") : e instanceof Error ? e.message : String(e));
    } finally {
      setRunning(false);
      callId = null;
    }
  };
  /** What links them: an action of its own (design §18.8). */
  const [topics, setTopics] = createSignal<LinkTopics | null>(null);
  const [topicsBusy, setTopicsBusy] = createSignal(false);
  const readTopics = async (): Promise<void> => {
    const d = found();
    if (!d) return;
    setTopicsBusy(true);
    try {
      setTopics(await bus("connections.discover_links", { paper: props.paper.id, levels: d.levels, per_work: d.per_work }));
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e));
    } finally {
      setTopicsBusy(false);
    }
  };
  const toggleTopics = (): void => {
    if (!topics()) {
      void readTopics();
      return;
    }
    setTopics(null);
    if (picked()?.kind === "topic") setPicked(null);
  };
  /** The links of a work, each with what it is about, the told ones first. */
  const linksOf = (i: number): WorkLinkTold[] | null => {
    const tp = topics();
    if (!tp) return null;
    return tp.links
      .flatMap((l): WorkLinkTold[] => (l.a === i ? [{ other: l.b, topic: l.topic ?? null, how: l.cites ? "cites" : "near", link: l }] : l.b === i ? [{ other: l.a, topic: l.topic ?? null, how: l.cites ? "cited" : "near", link: l }] : []))
      .sort((x, y) => Number(y.topic !== null) - Number(x.topic !== null));
  };
  onMount(() => {
    const off = onBusEvent("connections.discovering", (e) => {
      const d = e.data as { paper: string; level: number; read: number; works: number };
      if (d.paper === props.paper.id) setProgress({ level: d.level, read: d.read, works: d.works });
    });
    onCleanup(() => void off.then((f) => f()));
    // A walk kept before is shown at once (it asks nothing).
    void bus("connections.discover", { paper: props.paper.id, levels: 1, per_work: 10, again: false, kept_only: true })
      .then((d) => {
        if (found() || running()) return;
        setFound(d);
        setLevels(String(d.levels) as "1" | "2" | "3");
        setPerWork(String(d.per_work) as "5" | "10" | "20");
      })
      .catch(() => undefined);
  });

  const title = (i: number): string => found()?.works[i]?.work.title ?? "";
  const label = (i: number): string => {
    const w = found()?.works[i]?.work;
    return w ? workLabel(w) : "";
  };
  /** A group's name; a group whose works share no words is named by its most cited work. */
  const groupName = (g: number): string => {
    const d = found();
    const c = d?.clusters[g];
    if (!d || !c) return "";
    if (c.name.trim()) return capital(c.name);
    const first = byWeight(d, c.works)[0];
    return t("discover.group_around", { name: first === undefined ? "" : shortTitle(title(first), 36) });
  };

  const [mode, setModeSignal] = createSignal<Mode>(stored());
  const setMode = (m: Mode): void => {
    setModeSignal(m);
    try {
      globalThis.localStorage?.setItem("ep.discover-mode", m);
    } catch {
      // Not kept; the choice holds while the view is open.
    }
    setSpinning(m === "depth");
  };
  const [view, setView] = createSignal<View>(FITTED);
  const [camera, setCamera] = createSignal<Camera>(DEFAULT_CAMERA);
  const [spinning, setSpinning] = createSignal(mode() === "depth");
  const [hover, setHover] = createSignal<Picked>(null);
  // The link under the pointer (only links that are drawn can be pointed at).
  const [hoverLink, setHoverLink] = createSignal<LinkTopic | null>(null);
  // Journals (design §19.5): off until asked for; then each work wears a band in its journal's
  // colour, and a journal chosen lights its works.
  const [showJournals, setShowJournals] = createSignal(false);
  const [journal, setJournal] = createSignal<string | null>(null);
  const journals = createMemo((): Journal[] => {
    const d = found();
    return d && showJournals() ? journalsOf(d, isDark(getComputedStyle(document.documentElement).getPropertyValue("--bg").trim())) : [];
  });
  const journalOf = createMemo((): Map<number, Journal> => new Map(journals().flatMap((j) => j.works.map((i) => [i, j] as const))));
  const [picked, setPicked] = createSignal<Picked>(null);
  const [showLinks, setShowLinks] = createSignal(true);
  const [hiddenKinds, setHiddenKinds] = createSignal<ReadonlySet<WorkKind>>(new Set());
  const [query, setQuery] = createSignal("");
  const [focusIndex, setFocusIndex] = createSignal(0);
  const [filter, setFilter] = createSignal<WorkFilter>(NO_FILTER);
  const [showFilters, setShowFilters] = createSignal(false);
  /** How each work's citations rank among its neighbours: its size. */
  const standing = createMemo((): Standing[] => {
    const d = found();
    return d ? localStanding(d) : [];
  });
  /** The works the filter and the kinds shown keep; the paper always. */
  const kept = createMemo((): ReadonlySet<number> => {
    const d = found();
    if (!d) return new Set();
    const f = filter();
    const h = hiddenKinds();
    return new Set(d.works.flatMap((w, i) => (i === 0 || (!h.has(w.kind) && passes(w, f)) ? [i] : [])));
  });
  const toggleKind = (k: WorkKind): void => {
    setHiddenKinds((h) => (h.has(k) ? new Set([...h].filter((x) => x !== k)) : new Set([...h, k])));
  };
  const matches = createMemo((): ReadonlySet<number> => {
    const q = query().trim().toLowerCase();
    const d = found();
    if (!d || q.length < 2) return new Set();
    return new Set(d.works.flatMap((w, i) => (`${w.work.title} ${(w.work.authors ?? []).join(" ")} ${w.work.year ?? ""}`.toLowerCase().includes(q) ? [i] : [])));
  });
  /** Works lit by what is chosen: a work and its nearest, a group's works, what was found. */
  const lit = createMemo((): ReadonlySet<number> | null => {
    const d = found();
    const s = picked() ?? hover();
    if (!d || !s) {
      const j = journals().find((x) => x.name === journal());
      return j ? new Set(j.works) : matches().size ? matches() : null;
    }
    if (s.kind === "group") return new Set(d.clusters[s.index]?.works ?? []);
    if (s.kind === "topic") {
      const out = new Set<number>();
      for (const l of topics()?.links ?? []) {
        if (l.topic?.toLowerCase() !== s.name.toLowerCase()) continue;
        out.add(l.a);
        out.add(l.b);
      }
      return out;
    }
    const out = new Set([s.index]);
    for (const l of d.near) {
      if (l.a === s.index) out.add(l.b);
      if (l.b === s.index) out.add(l.a);
    }
    for (const l of linksOf(s.index) ?? []) out.add(l.other);
    return out;
  });

  let canvas!: HTMLCanvasElement;
  let box!: HTMLDivElement;
  let legend: HTMLDivElement | undefined;
  let size = { w: 800, h: 560 };
  let hits: { id: string; x: number; y: number; r: number; z: number }[] = [];
  let linkSegs: { a: { x: number; y: number }; b: { x: number; y: number }; link: LinkTopic }[] = [];
  let shown: Pt[] = [];
  const regions = document.createElement("canvas");
  const [sized, setSized] = createSignal(0);

  const placesNow = (d: Discovery): { x: number; y: number; z: number; scale: number }[] => {
    const { w, h } = size;
    if (mode() === "flat") {
      sized();
      const flat = d.works.map(flatOf);
      const f = fitTo(flat, w, h, 60);
      return flat.map((q) => ({ ...toScreen(q, f, view(), w, h), z: 0, scale: 1 }));
    }
    return d.works.map((x) => project([x.at[0] ?? 0, x.at[1] ?? 0, x.at[2] ?? 0], camera(), w, h));
  };

  const draw = (): void => {
    const d = found();
    const ctx = canvas?.getContext("2d");
    if (!ctx) return;
    const dpr = window.devicePixelRatio || 1;
    const { w, h } = size;
    if (canvas.width !== Math.round(w * dpr)) canvas.width = Math.round(w * dpr);
    if (canvas.height !== Math.round(h * dpr)) canvas.height = Math.round(h * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    if (!d) return;
    const style = getComputedStyle(box);
    const fg = style.getPropertyValue("--fg").trim() || "#222";
    const muted = style.getPropertyValue("--fg-muted").trim() || "#777";
    const accent = style.getPropertyValue("--accent").trim() || "#4f8cf7";
    const bg = style.getPropertyValue("--bg-sunken").trim() || "#fff";
    const dark = isDark(style.getPropertyValue("--bg").trim());
    const depth = mode() === "depth";
    const fade = (z: number): number => (depth ? Math.max(0.4, Math.min(1, 0.7 + z * 0.35)) : 1);
    const pts = placesNow(d);
    shown = pts;
    const on = lit();
    const sel = picked() ?? hover();
    const focus = sel?.kind === "work" ? sel.index : null;
    const keep = kept();
    const visible = (i: number): boolean => keep.has(i);
    const sizes = standing();

    // Groups: a soft shape around their works, laid over at low strength.
    if (regions.width !== canvas.width || regions.height !== canvas.height) {
      regions.width = canvas.width;
      regions.height = canvas.height;
    }
    const pad = depth ? 22 : 26;
    const rctx = regions.getContext("2d");
    if (rctx) {
      rctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      rctx.clearRect(0, 0, w, h);
      d.clusters.forEach((c, ci) => {
        const ring = hull(c.works.filter(visible).map((i) => pts[i]).filter((p): p is (typeof pts)[number] => !!p));
        if (!ring.length) return;
        const chosen = sel?.kind === "group" && sel.index === ci;
        rctx.fillStyle = rctx.strokeStyle = dark ? "hsl(220, 12%, 55%)" : "hsl(220, 14%, 55%)";
        rctx.globalAlpha = chosen ? 1 : sel?.kind === "group" ? 0.45 : 0.8;
        rctx.lineJoin = "round";
        rctx.lineWidth = pad * 2;
        rctx.beginPath();
        ring.forEach((p, k) => (k ? rctx.lineTo(p.x, p.y) : rctx.moveTo(p.x, p.y)));
        rctx.closePath();
        rctx.fill();
        rctx.stroke();
      });
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.globalAlpha = dark ? 0.2 : 0.15;
      ctx.drawImage(regions, 0, 0);
      ctx.restore();
    }

    // Links of meaning: each work with its nearest; those of the work pointed at stand out.
    if (showLinks()) {
      for (const l of d.near) {
        const a = pts[l.a];
        const b = pts[l.b];
        if (!a || !b || !visible(l.a) || !visible(l.b)) continue;
        const mine = focus !== null && (l.a === focus || l.b === focus);
        ctx.strokeStyle = mine ? accent : muted;
        ctx.globalAlpha = (mine ? 0.9 : focus !== null || sel?.kind === "group" ? 0.06 : 0.1 + 0.3 * l.similarity) * fade((a.z + b.z) / 2);
        ctx.lineWidth = mine ? 1.8 : 0.6 + 1.4 * l.similarity;
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
    }

    // What links them (an action of its own): the links of the work chosen, or of the topic
    // chosen, drawn in the accent colour; a citation solid, a link of meaning dashed.
    const tp = topics();
    const topicSel = sel?.kind === "topic" ? sel.name.toLowerCase() : null;
    const linkNames: { x: number; y: number; text: string }[] = [];
    linkSegs = [];
    if (tp && (focus !== null || topicSel !== null)) {
      for (const l of tp.links) {
        const mine = focus !== null ? l.a === focus || l.b === focus : l.topic?.toLowerCase() === topicSel;
        const a = pts[l.a];
        const b = pts[l.b];
        if (!mine || !a || !b || !visible(l.a) || !visible(l.b)) continue;
        linkSegs.push({ a, b, link: l });
        ctx.strokeStyle = accent;
        ctx.globalAlpha = 0.85 * fade((a.z + b.z) / 2);
        ctx.lineWidth = hoverLink() === l ? 3.2 : 1.8;
        ctx.setLineDash(l.cites ? [] : [5, 4]);
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();
        if (focus !== null && l.topic) linkNames.push({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, text: capital(l.topic) });
      }
      ctx.setLineDash([]);
      ctx.globalAlpha = 1;
    }

    // Works: coloured by kind, sized by citations; the paper ringed in the accent colour, works
    // already in the library ringed.
    hits = [];
    const dots: { x: number; y: number; r: number }[] = [];
    const order = pts.map((q, i) => ({ q, i })).sort((x, y) => x.q.z - y.q.z);
    for (const { q, i } of order) {
      const x = d.works[i];
      if (!x || !visible(i)) continue;
      const rad = workRadius(sizes[i] ?? null, i === 0) * (depth ? q.scale : 1);
      hits.push({ id: `w${i}`, x: q.x, y: q.y, r: rad, z: q.z });
      dots.push({ x: q.x, y: q.y, r: rad + 2 });
      const dim = on !== null && !on.has(i);
      ctx.globalAlpha = (dim ? 0.3 : 1) * fade(q.z);
      ctx.fillStyle = KIND_COLOUR[x.kind];
      ctx.beginPath();
      ctx.arc(q.x, q.y, rad, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = bg;
      ctx.lineWidth = 1.5;
      ctx.stroke();
      if (i === 0 || (x.in_library && x.level > 0)) {
        ctx.strokeStyle = i === 0 ? accent : fg;
        ctx.lineWidth = i === 0 ? 3 : 1.5;
        ctx.beginPath();
        ctx.arc(q.x, q.y, rad + 3.5, 0, Math.PI * 2);
        ctx.stroke();
      }
      const band = journalOf().get(i);
      if (band) {
        // A band in the journal's colour, inside the circle so that rings keep their meaning.
        ctx.strokeStyle = band.colour;
        ctx.lineWidth = Math.max(2.5, rad * 0.38);
        ctx.beginPath();
        ctx.arc(q.x, q.y, Math.max(1, rad - ctx.lineWidth / 2 - 0.5), 0, Math.PI * 2);
        ctx.stroke();
      }
      if (x.expanded) {
        ctx.strokeStyle = fg;
        ctx.lineWidth = 1.3;
        ctx.setLineDash([3, 3]);
        ctx.beginPath();
        ctx.arc(q.x, q.y, rad + 6.5, 0, Math.PI * 2);
        ctx.stroke();
        ctx.setLineDash([]);
      }
      const isOn = focus === i || (focusIndex() === i && document.activeElement === canvas) || matches().has(i);
      if (isOn) {
        ctx.strokeStyle = accent;
        ctx.lineWidth = 2.5;
        ctx.beginPath();
        ctx.arc(q.x, q.y, rad + (i === 0 ? 7 : 3), 0, Math.PI * 2);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
    }

    // Names: groups first, then the paper, the work pointed at, those in the library, the most
    // cited, each only where it covers nothing.
    const blocked = legend ? [legendRect(legend, canvas)] : [];
    ctx.font = "600 12.5px system-ui, sans-serif";
    const groupWishes = d.clusters.flatMap((c, ci) => {
      const ps = c.works
        .filter(visible)
        .map((i) => pts[i])
        .filter((p): p is (typeof pts)[number] => !!p);
      if (!ps.length) return [];
      const text = groupName(ci);
      return [{ id: `g${ci}`, text, x: ps.reduce((s, p) => s + p.x, 0) / ps.length, y: Math.min(...ps.map((p) => p.y)) - pad + 6, r: 0, w: ctx.measureText(text).width, h: 16, must: !depth, above: true }];
    });
    const placedGroups = placeLabels(groupWishes, dots, w, h, blocked);
    ctx.font = "500 11.5px system-ui, sans-serif";
    const rank = (i: number): number => {
      const x = d.works[i];
      return (i === 0 ? 2000 : 0) + (focus === i ? 1000 : 0) + (on?.has(i) ? 500 : 0) + (matches().has(i) ? 400 : 0) + (x?.in_library ? 300 : 0) + (x?.level === 1 ? 20 : 0) + Math.log1p(x?.work.cited_by ?? 0) * 10 + (x?.similarity ?? 0) * 10;
    };
    const wishes = d.works
      .map((_, i) => i)
      .filter((i) => visible(i) && pts[i])
      .sort((a, b) => rank(b) - rank(a))
      .map((i) => {
        const q = pts[i] as (typeof pts)[number];
        const text = i === 0 ? shortTitle(title(0), 48) : label(i);
        const x = d.works[i];
        const rad = x ? workRadius(sizes[i] ?? null, i === 0) * (depth ? q.scale : 1) : 6;
        return { id: `w${i}`, text, x: q.x, y: q.y, r: rad + 2, w: ctx.measureText(text).width, h: 14, must: i === 0 || focus === i };
      });
    const placed = placeLabels(wishes, dots, w, h, [...blocked, ...placedGroups]);
    const texts = new Map([...groupWishes, ...wishes].map((l) => [l.id, l.text]));
    const halo = (text: string, x: number, y: number): void => {
      ctx.strokeStyle = bg;
      ctx.lineWidth = 3.5;
      ctx.lineJoin = "round";
      ctx.strokeText(text, x, y);
      ctx.fillText(text, x, y);
    };
    ctx.textAlign = "left";
    ctx.textBaseline = "top";
    for (const l of placed) {
      const i = Number(l.id.slice(1));
      const strongOne = i === 0 || focus === i;
      ctx.font = `${strongOne ? 650 : 500} 11.5px system-ui, sans-serif`;
      ctx.fillStyle = fg;
      ctx.globalAlpha = on !== null && !on.has(i) ? 0.35 : strongOne ? 1 : 0.85;
      halo(texts.get(l.id) ?? "", l.x, l.y + 1);
    }
    ctx.font = "650 12.5px system-ui, sans-serif";
    for (const l of placedGroups) {
      const ci = Number(l.id.slice(1));
      ctx.fillStyle = fg;
      ctx.globalAlpha = sel?.kind === "group" && sel.index !== ci ? 0.45 : 1;
      halo(texts.get(l.id) ?? "", l.x, l.y + 1);
      hits.push({ id: l.id, x: l.x + l.w / 2, y: l.y + l.h / 2, r: Math.max(l.w, l.h) / 2, z: -1 });
    }
    // The names of the links of the work chosen, each on its link where it covers no other.
    ctx.font = "600 11px system-ui, sans-serif";
    ctx.textBaseline = "middle";
    const taken: { x: number; y: number; w: number; h: number }[] = [];
    for (const n of linkNames) {
      const tw = ctx.measureText(n.text).width + 12;
      const r = { x: n.x - tw / 2, y: n.y - 9, w: tw, h: 18 };
      if (taken.some((o) => r.x < o.x + o.w && o.x < r.x + r.w && r.y < o.y + o.h && o.y < r.y + r.h)) continue;
      taken.push(r);
      ctx.globalAlpha = 1;
      ctx.fillStyle = bg;
      ctx.strokeStyle = accent;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.roundRect(r.x, r.y, r.w, r.h, 9);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = accent;
      ctx.textAlign = "center";
      ctx.fillText(n.text, n.x, n.y + 0.5);
    }
    ctx.textAlign = "left";
    ctx.globalAlpha = 1;
    ctx.textBaseline = "alphabetic";
  };

  // Drawing: on every change; in 3D it turns slowly until touched.
  let frame = 0;
  let dirty = true;
  const tick = (): void => {
    if (mode() === "depth" && spinning() && found()) {
      setCamera((c) => ({ ...c, yaw: c.yaw + 0.0025 }));
      dirty = true;
    }
    if (dirty) {
      dirty = false;
      draw();
    }
    frame = requestAnimationFrame(tick);
  };
  onMount(() => {
    const ro = new ResizeObserver(() => {
      const r = canvas.getBoundingClientRect();
      size = { w: Math.max(200, r.width), h: Math.max(200, r.height) };
      setSized((n) => n + 1);
      dirty = true;
    });
    ro.observe(canvas);
    frame = requestAnimationFrame(tick);
    onCleanup(() => {
      ro.disconnect();
      cancelAnimationFrame(frame);
    });
  });
  createEffect(() => {
    found();
    camera();
    view();
    mode();
    showLinks();
    hiddenKinds();
    kept();
    topics();
    hover();
    hoverLink();
    journalOf();
    journal();
    picked();
    matches();
    focusIndex();
    sized();
    dirty = true;
  });

  // Pointer: drag moves (flat) or turns (3D), the wheel zooms at the pointer, a click chooses.
  let drag: { x: number; y: number; moved: boolean } | null = null;
  const local = (e: MouseEvent): Pt => {
    const r = canvas.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const under = (x: number, y: number): Picked => {
    const id = pick(x, y, hits);
    if (!id) return null;
    return { kind: id.startsWith("w") ? "work" : "group", index: Number(id.slice(1)) };
  };
  const zoomBy = (factor: number, at?: Pt): void => {
    if (mode() === "flat") setView((v) => zoomAt(v, factor, at?.x ?? size.w / 2, at?.y ?? size.h / 2, size.w, size.h));
    else setCamera((c) => clamp({ ...c, zoom: c.zoom * factor }));
  };
  const fitView = (): void => {
    setView(FITTED);
    setCamera(DEFAULT_CAMERA);
  };
  const screenOrder = (): number[] =>
    shown
      .map((p, i) => ({ p, i }))
      .sort((a, b) => Math.round(a.p.y / 40) - Math.round(b.p.y / 40) || a.p.x - b.p.x)
      .map((x) => x.i);
  const keys = (e: KeyboardEvent): void => {
    const n = found()?.works.length ?? 0;
    if (!n) return;
    const order = screenOrder();
    const at = order.indexOf(focusIndex());
    if (e.key === "ArrowRight" || e.key === "ArrowDown") setFocusIndex(order[(at + 1) % n] ?? 0);
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") setFocusIndex(order[(at - 1 + n) % n] ?? 0);
    else if (e.key === "Enter") setPicked({ kind: "work", index: focusIndex() });
    else if (e.key === "+" || e.key === "=") zoomBy(1.25);
    else if (e.key === "-") zoomBy(0.8);
    else if (e.key === "0") fitView();
    else return;
    e.preventDefault();
    setSpinning(false);
  };
  const hoverText = (): string => {
    const s = hover();
    const d = found();
    if (!s || !d || drag) return "";
    if (s.kind === "group") return t("discover.group_of", { name: groupName(s.index), n: d.clusters[s.index]?.works.length ?? 0 });
    if (s.kind === "topic") return capital(s.name);
    const w = d.works[s.index]?.work;
    return w ? `${w.title}${w.year ? ` (${w.year})` : ""}` : "";
  };
  const fresh = (): boolean => found() !== null && found()?.levels === Number(levels()) && found()?.per_work === Number(perWork());

  return (
    <div class="ep-scrim" onPointerDown={(e) => e.target === e.currentTarget && props.onClose()}>
      <div
        class="ep-dialog discover-dialog"
        data-size="wide"
        role="dialog"
        aria-modal="true"
        aria-label={t("discover.title")}
        ref={box}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            if (query()) setQuery("");
            else if (picked() !== null) setPicked(null);
            else props.onClose();
          }
        }}
      >
        <header class="map-head">
          <div class="map-title">
            <h2>{t("discover.title")}</h2>
            <span class="muted small">{props.paper.title ?? props.paper.original_name ?? ""}</span>
          </div>
          <div class="map-tools">
            <input class="ep-input map-find" type="search" placeholder={t("discover.find")} aria-label={t("discover.find")} value={query()} onInput={(e) => setQuery(e.currentTarget.value)} onKeyDown={(e) => {
              if (e.key === "Enter") {
                const first = [...matches()][0];
                if (first !== undefined) setPicked({ kind: "work", index: first });
              }
            }} />
            <Show when={query().trim().length >= 2}>
              <span class="muted small" aria-live="polite">
                {t("map.found", { n: matches().size })}
              </span>
            </Show>
            <Segmented label={t("map.view")} value={mode()} onChange={setMode} options={[{ value: "flat", label: t("map.flat") }, { value: "depth", label: t("map.depth") }]} />
            <button type="button" class="map-box-close" aria-label={t("common.close")} onClick={() => props.onClose()}>
              <Icon name="x" size={16} />
            </button>
          </div>
        </header>
        <div class="discover-walk">
          <span class="muted small">{t("discover.levels")}</span>
          <Segmented label={t("discover.levels")} value={levels()} onChange={setLevels} options={[{ value: "1", label: "1" }, { value: "2", label: "2" }, { value: "3", label: "3" }]} />
          <span class="muted small">{t("discover.per_work")}</span>
          <Segmented label={t("discover.per_work")} value={perWork()} onChange={setPerWork} options={[{ value: "5", label: "5" }, { value: "10", label: "10" }, { value: "20", label: "20" }]} />
          <Show when={!running()} fallback={<Button icon="x" onClick={stop}>{t("discover.stop")}</Button>}>
            <Button variant={found() ? "secondary" : "primary"} icon="globe" onClick={() => void run(fresh())}>
              {fresh() ? t("discover.again") : t("discover.run")}
            </Button>
          </Show>
          <Show when={found()}>{(d) => <span class="muted small">{t(d().levels === 1 ? "discover.count_one" : "discover.count", { n: d().works.length - 1, pool: d().pool - 1, b: d().bibliography, l: d().levels })}{d().capped ? ` · ${t("discover.capped")}` : ""}</span>}</Show>
          <Show when={found() && !fresh() && !running()}>
            <span class="small discover-stale">{t("discover.stale", { l: found()?.levels ?? 1, w: found()?.per_work ?? 10 })}</span>
          </Show>
          <Show when={found()}>
            <div class="discover-walk-end">
              <Button icon="funnel" aria-expanded={showFilters()} onClick={() => setShowFilters((v) => !v)}>
                {filtersSet(filter()) ? t("discover.filter_n", { n: filtersSet(filter()) }) : t("discover.filter")}
              </Button>
              <Button
                icon="book-open"
                aria-pressed={showJournals()}
                onClick={() => {
                  setShowJournals((v) => !v);
                  setJournal(null);
                }}
              >
                {showJournals() ? t("discover.journals_hide") : t("discover.journals")}
              </Button>
              <Button icon="link" aria-pressed={topics() !== null} disabled={topicsBusy() || running()} onClick={toggleTopics}>
                {topicsBusy() ? t("discover.links_reading") : topics() ? t("discover.links_hide") : t("discover.links_action")}
              </Button>
            </div>
          </Show>
        </div>
        <Show when={showFilters() && found()}>{(d) => <FilterBar found={d()} filter={filter()} onChange={setFilter} shown={kept().size - 1} />}</Show>
        <div class="map-body">
          <div class="map-stage discover-stage">
            <Show when={running()}>
              <p class="map-progress" classList={{ "map-progress-over": !!found() }} aria-live="polite">
                {progress() ? t("discover.progress", { level: progress()?.level ?? 1, read: progress()?.read ?? 0, works: progress()?.works ?? 0 }) : t("discover.starting")}
              </p>
            </Show>
            <Show when={error()}>
              <p class="error map-empty">{error()}</p>
            </Show>
            <Show when={!found() && !running() && !error()}>
              <p class="muted map-empty">{t("discover.intro")}</p>
            </Show>
            <canvas
              ref={canvas}
              class="map-canvas"
              tabIndex={0}
              aria-label={mode() === "flat" ? t("discover.canvas_label") : t("discover.canvas_label_3d")}
              onPointerDown={(e) => {
                setSpinning(false);
                setHover(null);
                drag = { ...local(e), moved: false };
                canvas.setPointerCapture(e.pointerId);
              }}
              onPointerMove={(e) => {
                const p = local(e);
                if (drag) {
                  const dx = p.x - drag.x;
                  const dy = p.y - drag.y;
                  if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true;
                  if (drag.moved) {
                    if (mode() === "flat") setView((v) => ({ ...v, x: v.x + dx, y: v.y + dy }));
                    else setCamera((c) => clamp({ ...c, yaw: c.yaw + dx * 0.008, pitch: c.pitch + dy * 0.008 }));
                    drag = { ...p, moved: true };
                  }
                  canvas.style.cursor = "grabbing";
                  return;
                }
                const u = under(p.x, p.y);
                if (JSON.stringify(u) !== JSON.stringify(hover())) setHover(u);
                // A link is pointed at only where no work or group is.
                const near = u ? undefined : linkSegs.map((g) => ({ g, d: toSegment(p.x, p.y, g.a, g.b) })).sort((x, y) => x.d - y.d)[0];
                const l = near && near.d <= 6 ? near.g.link : null;
                if (l !== hoverLink()) setHoverLink(l);
                canvas.style.cursor = u ? "pointer" : "grab";
              }}
              onPointerUp={(e) => {
                const was = drag;
                drag = null;
                canvas.style.cursor = "grab";
                if (was && !was.moved) {
                  const p = local(e);
                  setPicked(under(p.x, p.y));
                }
              }}
              onPointerLeave={() => {
                setHover(null);
                setHoverLink(null);
              }}
              onWheel={(e) => {
                e.preventDefault();
                setSpinning(false);
                zoomBy(Math.exp(-e.deltaY * 0.0015), local(e));
              }}
              onDblClick={(e) => zoomBy(1.6, local(e))}
              onKeyDown={keys}
            />
            <Show when={hoverText() && !hoverLink()}>
              <div class="map-hover-text">{hoverText()}</div>
            </Show>
            <Show when={hoverLink()}>
              {(l) => (
                <div class="map-hover-card" role="status">
                  <div class="map-hover-head">{l().cites ? t("discover.link_citation") : t("discover.link_near")}</div>
                  <div class="map-hover-pair muted small">
                    {shortTitle(found()?.works[l().a]?.work.title ?? "", 40)} {l().cites ? "→" : "↔"} {shortTitle(found()?.works[l().b]?.work.title ?? "", 40)}
                  </div>
                  <ul class="shared-list">
                    <Show when={linkAbout(l())} fallback={<li class="muted small">{t("discover.link_untold")}</li>}>
                      {(about) => (
                        <li class="shared-row">
                          <span class="shared-tag" data-tag={about().tag}>
                            {about().label}
                          </span>
                          <span class="shared-text">{about().text}</span>
                        </li>
                      )}
                    </Show>
                    <Show when={l().shared_refs}>
                      <li class="shared-row">
                        <span class="shared-tag">{t("connections.shared.sources")}</span>
                        <span class="shared-text">{l().shared_refs === 1 ? t("connections.shared.refs_one") : t("connections.shared.refs", { n: l().shared_refs ?? 0 })}</span>
                      </li>
                    </Show>
                  </ul>
                </div>
              )}
            </Show>
            <Show when={found()}>
              <div class="map-zoom">
                <IconButton icon="zoom-in" size="sm" label={t("map.zoom_in")} onClick={() => zoomBy(1.3)} />
                <IconButton icon="zoom-out" size="sm" label={t("map.zoom_out")} onClick={() => zoomBy(1 / 1.3)} />
                <button type="button" class="map-fit" onClick={fitView}>
                  {t("map.fit")}
                </button>
              </div>
            </Show>
            <Show when={found()}>
              {(d) => (
                <div class="map-legend" ref={legend}>
                  <For each={kindsPresent(d())}>
                    {(k) => (
                      <button type="button" class="map-legend-item" aria-pressed={!hiddenKinds().has(k.kind)} onClick={() => toggleKind(k.kind)}>
                        <span class="map-swatch round" style={{ background: KIND_COLOUR[k.kind] }} />
                        {t(`discover.kind.${k.kind}` as MessageKey)} <span class="muted">{k.n}</span>
                      </button>
                    )}
                  </For>
                  <span class="map-legend-item static">
                    <span class="map-swatch ring" />
                    {t("discover.legend_library")}
                  </span>
                  <Show when={d().works.some((w) => w.expanded)}>
                    <span class="map-legend-item static">
                      <span class="map-swatch ring dashed-ring" />
                      {t("discover.legend_expanded")}
                    </span>
                  </Show>
                  <span class="map-legend-item static">
                    <span class="map-swatch sizes" />
                    {t("discover.legend_size")}
                  </span>
                  <button type="button" class="map-legend-item" aria-pressed={showLinks()} onClick={() => setShowLinks((v) => !v)}>
                    {t("discover.legend_links")}
                  </button>
                </div>
              )}
            </Show>
          </div>
          <aside class="map-pane" aria-label={t("map.details")} aria-live="polite">
            <Show when={found()} fallback={<p class="muted small map-pane-body">{t("discover.pane_empty")}</p>}>
              {(d) => (
                <Show when={picked()} keyed fallback={<DiscoverOverview found={d()} groupName={groupName} topics={topics()} journals={showJournals() ? journals() : null} journal={journal()} onJournal={(n) => setJournal((was) => (was === n ? null : n))} onPick={setPicked} />}>
                  {(p) => {
                    const index = p.kind === "topic" ? -1 : p.index;
                    return (
                      <div class="map-pane-body">
                        <button type="button" class="map-back" onClick={() => setPicked(null)}>
                          <Icon name="arrow-left" size={14} />
                          {t("map.overview")}
                        </button>
                        <Show when={p.kind === "work" && d().works[index]}>
                          {(w) => (
                            <WorkPane
                              found={d()}
                              index={index}
                              work={w()}
                              text={reachedText(d(), index, title)}
                              groupName={groupName}
                              standing={standing()[index] ?? null}
                              links={linksOf(index)}
                              busy={running() || topicsBusy()}
                              onLinks={() => void readTopics()}
                              onMore={(l, n) => void more(index, l, n)}
                              onPick={setPicked}
                            />
                          )}
                        </Show>
                        <Show when={p.kind === "group"}>
                          <GroupPane found={d()} index={index} name={groupName(index)} onPick={setPicked} />
                        </Show>
                        <Show when={p.kind === "topic" && topics()}>{(tp) => <TopicPane found={d()} topics={tp()} name={p.kind === "topic" ? p.name : ""} onPick={setPicked} />}</Show>
                      </div>
                    );
                  }}
                </Show>
              )}
            </Show>
          </aside>
        </div>
        <ul class="sr-only">
          <For each={found()?.works ?? []}>{(w, i) => <li>{`${w.work.title}: ${reachedText(found() as Discovery, i(), title)}`}</li>}</For>
        </ul>
      </div>
    </div>
  );
}

/** One work in a list of the pane: its kind's colour, its title, its year and citations. */
function WorkLink(props: { found: Discovery; index: number; onPick: (p: Picked) => void }): JSX.Element {
  const w = (): DiscoveredWork | undefined => props.found.works[props.index];
  return (
    <li>
      <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "work", index: props.index })}>
        <span class="map-swatch round" classList={{ ringed: !!w()?.in_library }} style={{ background: KIND_COLOUR[w()?.kind ?? "other"] }} />
        <span class="map-link-text">
          <span class="map-edge-title">{shortTitle(w()?.work.title ?? "", 80)}</span>
          <span class="muted small">
            {[workLabel(w()?.work ?? { title: "" }) !== shortTitle(w()?.work.title ?? "", 28) ? workLabel(w()?.work ?? { title: "" }) : w()?.work.year, w()?.work.cited_by !== null && w()?.work.cited_by !== undefined ? t("discover.cited_short", { n: w()?.work.cited_by ?? 0 }) : null, w()?.in_library ? t("discover.legend_library") : null].filter(Boolean).join(" · ")}
          </span>
        </span>
      </button>
    </li>
  );
}

/** The pane with nothing chosen: the groups with their works, and what the library holds. */
function DiscoverOverview(props: { found: Discovery; groupName: (g: number) => string; topics: LinkTopics | null; journals: Journal[] | null; journal: string | null; onJournal: (name: string) => void; onPick: (p: Picked) => void }): JSX.Element {
  const loose = (): number[] => byWeight(props.found, props.found.works.flatMap((w, i) => (i > 0 && (w.cluster === null || w.cluster === undefined) ? [i] : [])));
  const inLibrary = (): number[] => props.found.works.flatMap((w, i) => (i > 0 && w.in_library ? [i] : []));
  const references = (): number => props.found.works.filter((w) => w.level === 1 && w.reached === "reference").length;
  const citing = (): number => props.found.works.filter((w) => w.level === 1 && w.reached === "citing").length;
  return (
    <div class="map-pane-body">
      <p class="muted small map-hint">{t("discover.hint")}</p>
      <p class="small">{t("discover.summary", { refs: references(), citing: citing(), lib: inLibrary().length })}</p>
      <Show when={props.journals}>
        {(js) => (
          <>
            <h3 class="map-pane-head">{t("discover.journals")}</h3>
            <p class="muted small">{t("discover.journals_hint")}</p>
            <Show when={js().length} fallback={<p class="muted small">{t("discover.journals_none")}</p>}>
              <ul class="map-topics">
                <For each={js()}>
                  {(j) => (
                    <li>
                      <button type="button" class="map-topic" aria-pressed={props.journal === j.name} onClick={() => props.onJournal(j.name)}>
                        <span class="map-swatch journal-band" style={{ "border-color": j.colour }} />
                        <span class="map-topic-name">
                          {j.name}
                          <Show when={j.groups.length}>
                            <span class="muted small journal-groups">{t("discover.journal_in", { groups: j.groups.map((g) => props.groupName(g)).join(" · ") })}</span>
                          </Show>
                        </span>
                        <span class="muted small">{j.works.length}</span>
                      </button>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </>
        )}
      </Show>
      <Show when={props.topics}>
        {(tp) => (
          <>
            <h3 class="map-pane-head">{t("discover.links_head")}</h3>
            <p class="muted small">{t("discover.links_hint")}</p>
            <Show when={tp().topics.length} fallback={<p class="muted small">{t("discover.links_none")}</p>}>
              <ul class="map-topics">
                <For each={tp().topics.slice(0, 12)}>
                  {(c) => (
                    <li>
                      <button type="button" class="map-topic" onClick={() => props.onPick({ kind: "topic", name: c.name })}>
                        <span class="shared-tag" data-tag={c.kind === "method" ? "method" : c.kind === "equation" ? "equation" : "terms"}>
                          {c.kind === "method" ? t("connections.shared.method") : c.kind === "equation" ? t("connections.shared.equation") : t("discover.topic_phrase")}
                        </span>
                        <span class="map-topic-name">{capital(c.name)}</span>
                        <span class="muted small">{t("discover.link_count", { n: c.links })}</span>
                      </button>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </>
        )}
      </Show>
      <Show when={inLibrary().length}>
        <h3 class="map-pane-head">{t("discover.in_library")}</h3>
        <ul class="map-box-list">
          <For each={inLibrary()}>{(i) => <WorkLink found={props.found} index={i} onPick={props.onPick} />}</For>
        </ul>
      </Show>
      <h3 class="map-pane-head">{t("discover.groups")}</h3>
      <Show when={props.found.clusters.length} fallback={<p class="muted small">{t("discover.groups_none")}</p>}>
        <ul class="map-topics">
          <For each={props.found.clusters}>
            {(c, ci) => (
              <li>
                <button type="button" class="map-topic" onClick={() => props.onPick({ kind: "group", index: ci() })}>
                  <span class="map-swatch round" style={{ background: "var(--fg-muted)" }} />
                  <span class="map-topic-name">{props.groupName(ci())}</span>
                  <span class="muted small">{c.works.length}</span>
                </button>
                <ul class="map-topic-papers">
                  <For each={byWeight(props.found, c.works).slice(0, 4)}>
                    {(i) => (
                      <li>
                        <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "work", index: i })}>
                          {shortTitle(props.found.works[i]?.work.title ?? "", 70)}
                        </button>
                      </li>
                    )}
                  </For>
                  <Show when={c.works.length > 4}>
                    <li>
                      <button type="button" class="map-box-link muted" onClick={() => props.onPick({ kind: "group", index: ci() })}>
                        {t("discover.more", { n: c.works.length - 4 })}
                      </button>
                    </li>
                  </Show>
                </ul>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Show when={loose().length}>
        <h4 class="map-pane-sub">{t("discover.loose")}</h4>
        <ul class="map-box-list">
          <For each={loose()}>{(i) => <WorkLink found={props.found} index={i} onPick={props.onPick} />}</For>
        </ul>
      </Show>
    </div>
  );
}

function GroupPane(props: { found: Discovery; index: number; name: string; onPick: (p: Picked) => void }): JSX.Element {
  const c = () => props.found.clusters[props.index];
  return (
    <Show when={c()}>
      {(g) => (
        <>
          <p class="map-box-kind">
            <span class="map-swatch round" style={{ background: "var(--fg-muted)" }} />
            {t("discover.group")}
          </p>
          <h3 class="map-pane-title">{props.name}</h3>
          <p class="muted small">{g().name.trim() ? t("discover.group_named") : t("discover.group_unnamed")}</p>
          <h4 class="map-pane-sub">
            {t("discover.works")} <span class="muted">{g().works.length}</span>
          </h4>
          <ul class="map-box-list">
            <For each={byWeight(props.found, g().works)}>{(i) => <WorkLink found={props.found} index={i} onPick={props.onPick} />}</For>
          </ul>
        </>
      )}
    </Show>
  );
}

function WorkPane(props: {
  found: Discovery;
  index: number;
  work: DiscoveredWork;
  text: string;
  groupName: (g: number) => string;
  standing: Standing;
  links: WorkLinkTold[] | null;
  busy: boolean;
  onLinks: () => void;
  onMore: (levels: number, perWork: number) => void;
  onPick: (p: Picked) => void;
}): JSX.Element {
  const [moreLevels, setMoreLevels] = createSignal<"1" | "2" | "3">("1");
  const [morePer, setMorePer] = createSignal<"5" | "10" | "20">("10");
  const how = (l: WorkLinkTold): string => t(l.how === "cites" ? "discover.link_cited_here" : l.how === "cited" ? "discover.link_cites_here" : "discover.link_near");
  const w = (): DiscoveredWork["work"] => props.work.work;
  const [adding, setAdding] = createSignal(false);
  const add = async (): Promise<void> => {
    setAdding(true);
    try {
      const id = await fetchCopy(w() as Parameters<typeof fetchCopy>[0]);
      showToast(t("discover.added"), { label: t("connections.open"), run: () => openPaper(id) });
    } catch (e) {
      showToast(e instanceof BusError ? e.message : String(e));
    } finally {
      setAdding(false);
    }
  };
  /** Its nearest in meaning within the walk, the nearest first. */
  const nearest = (): { i: number; s: number }[] =>
    props.found.near
      .flatMap((l) => (l.a === props.index ? [{ i: l.b, s: l.similarity }] : l.b === props.index ? [{ i: l.a, s: l.similarity }] : []))
      .sort((a, b) => b.s - a.s)
      .slice(0, 6);
  const group = (): number | null => props.work.cluster ?? null;
  return (
    <>
      <p class="map-box-kind" style={{ color: KIND_COLOUR[props.work.kind] }}>
        <span class="map-swatch round" style={{ background: KIND_COLOUR[props.work.kind] }} />
        {t(`discover.kind.${props.work.kind}` as MessageKey)}
        <Show when={props.work.level > 0}>
          <span class="muted"> · {t("discover.alike", { n: Math.round(props.work.similarity * 100) })}</span>
        </Show>
      </p>
      <h3 class="map-pane-title">{w().title}</h3>
      <p class="muted small">{byline(w() as Parameters<typeof byline>[0])}</p>
      <p class="small">{props.text}</p>
      <Show when={group() !== null}>
        <button type="button" class="map-chip" onClick={() => props.onPick({ kind: "group", index: group() ?? 0 })}>
          <span class="map-swatch round" style={{ background: "var(--fg-muted)" }} />
          {props.groupName(group() ?? 0)}
        </button>
      </Show>
      <Show when={w().cited_by !== null && w().cited_by !== undefined}>
        <p class="small">
          {props.standing && props.standing.of > 0
            ? t("discover.standing", { n: w().cited_by ?? 0, above: props.standing.above, of: props.standing.of })
            : t("discover.standing_alone", { n: w().cited_by ?? 0 })}
        </p>
      </Show>
      <Show when={props.work.expanded}>
        <p class="small muted">{t("discover.expanded")}</p>
      </Show>
      <div class="connected-actions">
        <Show when={props.work.in_library && props.work.level > 0}>
          <Button icon="book-open" onClick={() => openPaper(props.work.in_library ?? "")}>
            {t("discover.open_in_library")}
          </Button>
        </Show>
        <Show when={!props.work.in_library && w().open_access && w().links?.pdf}>
          <Button icon="file-down" disabled={adding()} onClick={() => void add()}>
            {t("discover.add_copy")}
          </Button>
        </Show>
        <Show when={w().links?.doi ?? w().links?.page}>
          {(u) => (
            <Button variant="quiet" icon="external-link" onClick={() => void openExternal(u())}>
              {t("discover.open_page")}
            </Button>
          )}
        </Show>
      </div>
      <Show when={props.index > 0}>
        <section class="discover-more" aria-label={t("discover.more_head")}>
          <h4 class="map-pane-sub">{t("discover.more_head")}</h4>
          <p class="muted small">{t("discover.more_hint")}</p>
          <div class="discover-more-row">
            <span class="muted small">{t("discover.levels")}</span>
            <Segmented label={t("discover.levels")} value={moreLevels()} onChange={setMoreLevels} options={[{ value: "1", label: "1" }, { value: "2", label: "2" }, { value: "3", label: "3" }]} />
            <span class="muted small">{t("discover.per_work")}</span>
            <Segmented label={t("discover.per_work")} value={morePer()} onChange={setMorePer} options={[{ value: "5", label: "5" }, { value: "10", label: "10" }, { value: "20", label: "20" }]} />
          </div>
          <Button variant="primary" icon="globe" disabled={props.busy} onClick={() => props.onMore(Number(moreLevels()), Number(morePer()))}>
            {t("discover.more_run")}
          </Button>
        </section>
      </Show>
      <Show
        when={props.links}
        fallback={
          <Button variant="quiet" icon="link" disabled={props.busy} onClick={props.onLinks}>
            {t("discover.links_action")}
          </Button>
        }
      >
        {(ls) => (
          <Show when={ls().length}>
            <h4 class="map-pane-sub">
              {t("discover.its_links")} <span class="muted">{ls().length}</span>
            </h4>
            <ul class="map-box-list">
              <For each={ls()}>
                {(l) => (
                  <li>
                    <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "work", index: l.other })}>
                      <span class="map-swatch round" style={{ background: KIND_COLOUR[props.found.works[l.other]?.kind ?? "other"] }} />
                      <span class="map-link-text">
                        <span class="map-edge-title">{shortTitle(props.found.works[l.other]?.work.title ?? "", 70)}</span>
                        <Show when={linkAbout(l.link)} fallback={<span class="small discover-link-topic muted">{t("discover.link_untold")}</span>}>
                          {(about) => (
                            <span class="small discover-link-topic">
                              <span class="shared-tag" data-tag={about().tag}>
                                {about().label}
                              </span>{" "}
                              {about().text}
                            </span>
                          )}
                        </Show>
                        <span class="muted small">
                          {how(l)}
                          {l.link.shared_refs ? ` · ${l.link.shared_refs === 1 ? t("connections.shared.refs_one") : t("connections.shared.refs", { n: l.link.shared_refs })}` : ""}
                        </span>
                      </span>
                    </button>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        )}
      </Show>
      <Show when={w().abstract}>
        <h4 class="map-pane-sub">{t("discover.abstract")}</h4>
        <p class="map-abstract">{w().abstract}</p>
      </Show>
      <Show when={nearest().length}>
        <h4 class="map-pane-sub">{t("discover.nearest")}</h4>
        <ul class="map-box-list">
          <For each={nearest()}>{(n) => <WorkLink found={props.found} index={n.i} onPick={props.onPick} />}</For>
        </ul>
      </Show>
    </>
  );
}

/** A link topic chosen: its links, each naming its two works. */
function TopicPane(props: { found: Discovery; topics: LinkTopics; name: string; onPick: (p: Picked) => void }): JSX.Element {
  const links = () => props.topics.links.filter((l) => l.topic?.toLowerCase() === props.name.toLowerCase());
  const name = (i: number): string => {
    const w = props.found.works[i]?.work;
    return w ? workLabel(w) : "";
  };
  return (
    <>
      <p class="map-box-kind">
        <Icon name="link" size={14} />
        {t("discover.topic")}
      </p>
      <h3 class="map-pane-title">{capital(props.name)}</h3>
      <p class="muted small">{t("discover.links_hint")}</p>
      <h4 class="map-pane-sub">
        {t("discover.topic_links")} <span class="muted">{links().length}</span>
      </h4>
      <ul class="map-box-list discover-topic-links">
        <For each={links()}>
          {(l) => (
            <li>
              <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "work", index: l.a })}>
                {name(l.a)}
              </button>
              <span class="muted small" aria-hidden="true">
                {l.cites ? "→" : "↔"}
              </span>
              <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "work", index: l.b })}>
                {name(l.b)}
              </button>
            </li>
          )}
        </For>
      </ul>
    </>
  );
}

/** The filter of the works (design §18.8): method or topic, years, citations, how reached, in the library. */
function FilterBar(props: { found: Discovery; filter: WorkFilter; onChange: (f: WorkFilter) => void; shown: number }): JSX.Element {
  const set = (o: Partial<WorkFilter>): void => props.onChange({ ...props.filter, ...o });
  const choices = createMemo(() => phraseChoices(props.found));
  const chosen = (name: string): boolean => [...props.filter.phrases].some((p) => phraseKey(p) === phraseKey(name));
  const toggle = (name: string): void => {
    const next = new Set([...props.filter.phrases].filter((p) => phraseKey(p) !== phraseKey(name)));
    if (!chosen(name)) next.add(name);
    set({ phrases: next });
  };
  const year = (v: string): number | null => {
    const n = Number.parseInt(v, 10);
    return Number.isFinite(n) ? n : null;
  };
  const cited = (): "0" | "10" | "100" | "1000" => (["10", "100", "1000"].includes(String(props.filter.minCited)) ? (String(props.filter.minCited) as "10" | "100" | "1000") : "0");
  return (
    <div class="discover-filters" role="group" aria-label={t("discover.filter_title")}>
      <div class="discover-filter-row">
        <span class="discover-filter-label">{t("discover.f_topics")}</span>
        <Show when={choices().length} fallback={<span class="muted small">{t("discover.f_topics_none")}</span>}>
          <For each={choices()}>
            {(c) => (
              <button type="button" class="discover-chip" aria-pressed={chosen(c.name)} onClick={() => toggle(c.name)}>
                {capital(c.name)} <span class="muted">{c.n}</span>
              </button>
            )}
          </For>
        </Show>
      </div>
      <div class="discover-filter-row">
        <span class="discover-filter-label">{t("discover.f_years")}</span>
        <input class="ep-input discover-year" type="number" inputMode="numeric" placeholder={t("discover.f_from")} aria-label={t("discover.f_from")} value={props.filter.from ?? ""} onChange={(e) => set({ from: year(e.currentTarget.value) })} />
        <span class="muted" aria-hidden="true">
          –
        </span>
        <input class="ep-input discover-year" type="number" inputMode="numeric" placeholder={t("discover.f_to")} aria-label={t("discover.f_to")} value={props.filter.to ?? ""} onChange={(e) => set({ to: year(e.currentTarget.value) })} />
        <span class="discover-filter-label">{t("discover.f_cited")}</span>
        <Segmented label={t("discover.f_cited")} value={cited()} onChange={(v) => set({ minCited: Number(v) })} options={[{ value: "0", label: t("discover.f_any") }, { value: "10", label: "10" }, { value: "100", label: "100" }, { value: "1000", label: "1000" }]} />
        <span class="discover-filter-label">{t("discover.f_reached")}</span>
        <Segmented label={t("discover.f_reached")} value={props.filter.reached} onChange={(v) => set({ reached: v })} options={[{ value: "all", label: t("discover.f_all") }, { value: "reference", label: t("discover.f_references") }, { value: "citing", label: t("discover.f_citing") }]} />
        <label class="discover-check">
          <input type="checkbox" checked={props.filter.library} onChange={(e) => set({ library: e.currentTarget.checked })} />
          {t("discover.f_library")}
        </label>
        <span class="muted small discover-filter-count" aria-live="polite">
          {t("discover.f_shown", { n: props.shown, all: props.found.works.length - 1 })}
        </span>
        <Show when={filtersSet(props.filter)}>
          <Button variant="quiet" icon="x" onClick={() => props.onChange(NO_FILTER)}>
            {t("discover.f_clear")}
          </Button>
        </Show>
      </div>
    </div>
  );
}
