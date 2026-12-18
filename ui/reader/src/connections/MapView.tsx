// The library map (design connections-2026-12-16 §17, §17.5): the papers of the folder shown, or
// of the papers selected. Papers about the same thing sit together, in shaded topics named by
// what their papers share; connections are coloured by kind. It is flat by default, fitted to
// the window, moved by dragging and zoomed at the pointer; 3D is one click away. Only the
// strongest links show until a paper is pointed at, and names never cover each other. The pane
// beside it gives the topics, the methods and equations papers share, and, for what is chosen,
// its connections with the quotes they stand on and the model's sentence on why.

import type { Edge, EdgeKind, LibraryMap, MapMark, Paper } from "@electropaper/bindings";
import { BusError } from "@electropaper/bindings";
import { Button, Icon, IconButton, Segmented, t } from "@electropaper/kit";
import { For, type JSX, Show, createEffect, createMemo, createResource, createSignal, onCleanup, onMount } from "solid-js";

import { bus } from "../host";
import { type Camera, DEFAULT_CAMERA, clamp, pick, project, toSegment } from "./scene";
import { SharedList, sharedBrief } from "./Shared";
import { explain, kindLabel, strength } from "./state";
import { FITTED, type Pt, type View, fitTo, hull, nameSides, placeLabels, shortTitle, strongEdges, toScreen, zoomAt } from "./view2d";

/** Edge colours by kind (design §17.3); the same in every theme. */
export const KIND_COLOUR: Record<EdgeKind, string> = {
  same_equation: "#4f8cf7",
  special_case: "#9b6cf0",
  same_method: "#35b36b",
  same_method_other_names: "#1fb3a6",
  method_applied_to_problem: "#e5a43a",
  same_problem: "#e0699b",
  cross_field_analogy: "#d66cf0",
  shared_data: "#8a8f98",
  shared_source: "#8a8f98",
  related: "#8a8f98",
};
/** Topic hues, one per field in order; far apart so neighbouring topics differ. */
export const FIELD_HUES = [212, 150, 32, 280, 350, 190, 60, 0, 250, 110];
const hueOf = (field: number): number => FIELD_HUES[field % FIELD_HUES.length] ?? 212;

type Picked = { kind: "paper"; index: number } | { kind: "edge"; index: number } | { kind: "mark"; index: number } | { kind: "field"; index: number } | null;
type Mode = "flat" | "depth";
type Links = "strong" | "all";

const stored = <T extends string>(key: string, ok: readonly T[], fallback: T): T => {
  try {
    const v = globalThis.localStorage?.getItem(key) as T | null;
    return v && ok.includes(v) ? v : fallback;
  } catch {
    return fallback;
  }
};
const keep = (key: string, v: string): void => {
  try {
    globalThis.localStorage?.setItem(key, v);
  } catch {
    // Not kept; the choice holds for this map.
  }
};

/** "1 paper" or "3 papers". */
const count = (n: number, one: "map.n_papers_one" | "map.n_topics_one" | "map.n_links_one", many: "map.n_papers" | "map.n_topics" | "map.n_links"): string => (n === 1 ? t(one) : t(many, { n }));

export function MapView(props: { ids: string[]; all?: boolean; scope: string; onOpen: (p: Paper) => void }): JSX.Element {
  const [version, setVersion] = createSignal(0);
  // No papers named is the whole library (a map of nothing is never drawn).
  const [map] = createResource(
    () => [props.ids, props.all === true || props.ids.length === 0, version()] as const,
    ([papers, all]) => bus("connections.map", all ? {} : { papers }),
  );
  // Every paper of the library, for titles and opening (the map may outlive the list shown).
  const [library] = createResource(() =>
    bus("workspace.list_papers", { limit: 1000, offset: 0, query: null, collection: null, unfiled: false, tag: null, sort: "added" }),
  );
  const byId = createMemo(() => new Map((library() ?? []).map((p) => [p.id, p])));
  const title = (id: string): string => {
    const p = byId().get(id);
    return p?.title ?? p?.original_name ?? id.slice(0, 8);
  };
  const short = (id: string, max = 40): string => shortTitle(title(id), max);
  const open = (id: string): void => {
    const p = byId().get(id);
    if (p) props.onOpen(p);
  };
  const [reading, setReading] = createSignal(false);
  const readMissing = async (): Promise<void> => {
    setReading(true);
    try {
      await bus("connections.profile_library", { papers: map()?.not_profiled ?? [], force: false });
      setVersion((v) => v + 1);
    } finally {
      setReading(false);
    }
  };

  const [mode, setModeSignal] = createSignal<Mode>(stored("ep.map-mode", ["flat", "depth"], "flat"));
  const setMode = (m: Mode): void => {
    setModeSignal(m);
    keep("ep.map-mode", m);
    setSpinning(m === "depth");
  };
  const [links, setLinksSignal] = createSignal<Links>(stored("ep.map-links", ["strong", "all"], "strong"));
  const setLinks = (l: Links): void => {
    setLinksSignal(l);
    keep("ep.map-links", l);
  };
  const [view, setView] = createSignal<View>(FITTED);
  const [camera, setCamera] = createSignal<Camera>(DEFAULT_CAMERA);
  const [spinning, setSpinning] = createSignal(mode() === "depth");
  const [hidden, setHidden] = createSignal<ReadonlySet<EdgeKind>>(new Set());
  const [hover, setHover] = createSignal<Picked>(null);
  const [picked, setPicked] = createSignal<Picked>(null);
  const [query, setQuery] = createSignal("");
  const [focusIndex, setFocusIndex] = createSignal(0);
  const kinds = createMemo(() => [...new Set((map()?.edges ?? []).map((e) => e.kind))]);
  const index = createMemo(() => new Map((map()?.papers ?? []).map((p, i) => [p.paper, i])));
  const degree = createMemo(() => {
    const d = new Map<string, number>();
    for (const e of map()?.edges ?? []) {
      d.set(e.a, (d.get(e.a) ?? 0) + 1);
      d.set(e.b, (d.get(e.b) ?? 0) + 1);
    }
    return d;
  });
  const strong = createMemo(() => strongEdges(map()?.edges ?? []));
  const matches = createMemo((): ReadonlySet<number> => {
    const q = query().trim().toLowerCase();
    if (q.length < 2) return new Set();
    return new Set((map()?.papers ?? []).flatMap((p, i) => (title(p.paper).toLowerCase().includes(q) ? [i] : [])));
  });
  /** The paper the drawing is about: picked, else under the pointer. */
  const focusPaper = (): number | null => {
    const s = picked() ?? hover();
    return s?.kind === "paper" ? s.index : null;
  };
  /** Papers lit by what is chosen: a paper and its neighbours, an edge's two, a mark's, a topic's. */
  const lit = createMemo((): ReadonlySet<number> | null => {
    const m = map();
    const s = picked() ?? hover();
    if (!m || !s) return matches().size ? matches() : null;
    if (s.kind === "paper") {
      const id = m.papers[s.index]?.paper;
      const out = new Set([s.index]);
      for (const e of m.edges) {
        if (hidden().has(e.kind)) continue;
        if (e.a === id) out.add(index().get(e.b) ?? -1);
        if (e.b === id) out.add(index().get(e.a) ?? -1);
      }
      return out;
    }
    if (s.kind === "edge") {
      const e = m.edges[s.index];
      return new Set(e ? [index().get(e.a) ?? -1, index().get(e.b) ?? -1] : []);
    }
    if (s.kind === "mark") return new Set(m.marks[s.index]?.uses.map((u) => u.paper) ?? []);
    return new Set(m.fields[s.index]?.papers ?? []);
  });

  let canvas!: HTMLCanvasElement;
  let box!: HTMLElement;
  let legend: HTMLDivElement | undefined;
  let size = { w: 800, h: 600 };
  let hits: { id: string; x: number; y: number; r: number; z: number }[] = [];
  let segments: { index: number; a: Pt; b: Pt }[] = [];
  let shown: Pt[] = [];
  const regions = document.createElement("canvas");

  const colours = (): { fg: string; muted: string; bg: string; accent: string; dark: boolean } => {
    const s = getComputedStyle(box);
    const bg = s.getPropertyValue("--bg-sunken").trim() || "#fff";
    return { fg: s.getPropertyValue("--fg").trim() || "#222", muted: s.getPropertyValue("--fg-muted").trim() || "#777", bg, accent: s.getPropertyValue("--accent").trim() || "#4f8cf7", dark: isDark(s.getPropertyValue("--bg").trim()) };
  };
  const [sized, setSized] = createSignal(0);

  /** Where each paper is drawn, with its depth and size factor. */
  const placesNow = (m: LibraryMap): { x: number; y: number; z: number; scale: number }[] => {
    const { w, h } = size;
    if (mode() === "flat") {
      sized();
      const flat = m.papers.map(flatOf);
      const f = fitTo(flat, w, h, 70);
      return flat.map((q) => ({ ...toScreen(q, f, view(), w, h), z: 0, scale: 1 }));
    }
    return m.papers.map((p) => project([p.at[0] ?? 0, p.at[1] ?? 0, p.at[2] ?? 0], camera(), w, h));
  };

  const draw = (): void => {
    const m = map();
    const ctx = canvas?.getContext("2d");
    if (!m || !ctx) return;
    const dpr = window.devicePixelRatio || 1;
    const { w, h } = size;
    if (canvas.width !== Math.round(w * dpr)) canvas.width = Math.round(w * dpr);
    if (canvas.height !== Math.round(h * dpr)) canvas.height = Math.round(h * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const c = colours();
    const pts = placesNow(m);
    shown = pts;
    const on = lit();
    const fp = focusPaper();
    const sel = picked() ?? hover();
    const depth = mode() === "depth";
    const fade = (z: number): number => (depth ? Math.max(0.4, Math.min(1, 0.7 + z * 0.35)) : 1);

    // Topics: each a soft shape around its papers, drawn once and laid over at low strength.
    if (regions.width !== canvas.width || regions.height !== canvas.height) {
      regions.width = canvas.width;
      regions.height = canvas.height;
    }
    const rctx = regions.getContext("2d");
    const pad = depth ? 26 : 30;
    if (rctx) {
      rctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      rctx.clearRect(0, 0, w, h);
      m.fields.forEach((f, fi) => {
        const ring = hull(f.papers.map((i) => pts[i]).filter((p): p is (typeof pts)[number] => !!p));
        if (!ring.length) return;
        const chosen = sel?.kind === "field" && sel.index === fi;
        rctx.fillStyle = rctx.strokeStyle = `hsl(${hueOf(fi)}, ${c.dark ? 55 : 70}%, ${c.dark ? 45 : 60}%)`;
        rctx.globalAlpha = chosen ? 1 : sel?.kind === "field" ? 0.45 : 0.8;
        rctx.lineJoin = "round";
        rctx.lineCap = "round";
        rctx.lineWidth = pad * 2;
        rctx.beginPath();
        ring.forEach((p, k) => (k ? rctx.lineTo(p.x, p.y) : rctx.moveTo(p.x, p.y)));
        rctx.closePath();
        rctx.fill();
        rctx.stroke();
      });
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.globalAlpha = c.dark ? 0.2 : 0.16;
      ctx.drawImage(regions, 0, 0);
      ctx.restore();
    }

    // Edges: the strongest, or all; every edge of the paper pointed at, and the edge chosen.
    segments = [];
    m.edges.forEach((e, i) => {
      if (hidden().has(e.kind)) return;
      const ia = index().get(e.a) ?? -1;
      const ib = index().get(e.b) ?? -1;
      const a = pts[ia];
      const b = pts[ib];
      if (!a || !b) return;
      const mine = fp !== null && (ia === fp || ib === fp);
      const chosen = sel?.kind === "edge" && sel.index === i;
      const base = links() === "all" || strong().has(i);
      if (!base && !mine && !chosen) return;
      const quiet = (fp !== null && !mine) || (sel?.kind === "edge" && !chosen) || (sel?.kind === "field" || sel?.kind === "mark");
      ctx.strokeStyle = KIND_COLOUR[e.kind];
      ctx.globalAlpha = (mine || chosen ? 0.95 : quiet ? 0.1 : 0.25 + 0.5 * e.confidence) * fade((a.z + b.z) / 2);
      ctx.lineWidth = mine || chosen ? 1.5 + 2 * e.confidence : 0.8 + 1.8 * e.confidence;
      if (e.kind === "related") ctx.setLineDash([5, 4]);
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      // A slight bow, so edges that cross are told apart.
      const mx = (a.x + b.x) / 2 + (b.y - a.y) * 0.06;
      const my = (a.y + b.y) / 2 - (b.x - a.x) * 0.06;
      ctx.quadraticCurveTo(mx, my, b.x, b.y);
      ctx.stroke();
      ctx.setLineDash([]);
      segments.push({ index: i, a, b });
    });
    ctx.globalAlpha = 1;

    // A shared method or equation, when chosen: a diamond among its papers, dotted to each.
    hits = [];
    const markOn = sel?.kind === "mark" ? m.marks[sel.index] : undefined;
    if (markOn) {
      const ps = markOn.uses.map((u) => pts[u.paper]).filter((p): p is (typeof pts)[number] => !!p);
      const cx = ps.reduce((s, p) => s + p.x, 0) / Math.max(1, ps.length);
      const cy = ps.reduce((s, p) => s + p.y, 0) / Math.max(1, ps.length) - 18;
      ctx.setLineDash([2, 4]);
      ctx.strokeStyle = c.fg;
      ctx.globalAlpha = 0.6;
      ctx.lineWidth = 1.2;
      for (const p of ps) {
        ctx.beginPath();
        ctx.moveTo(cx, cy);
        ctx.lineTo(p.x, p.y);
        ctx.stroke();
      }
      ctx.setLineDash([]);
      ctx.globalAlpha = 1;
      const s = 8;
      ctx.fillStyle = markOn.kind === "equation" ? KIND_COLOUR.same_equation : KIND_COLOUR.same_method;
      ctx.beginPath();
      ctx.moveTo(cx, cy - s);
      ctx.lineTo(cx + s, cy);
      ctx.lineTo(cx, cy + s);
      ctx.lineTo(cx - s, cy);
      ctx.closePath();
      ctx.fill();
      ctx.strokeStyle = c.bg;
      ctx.lineWidth = 2;
      ctx.stroke();
    }

    // Papers: coloured by topic, sized a little by their connections; what is not chosen fades.
    const order = pts.map((q, i) => ({ q, i })).sort((x, y) => x.q.z - y.q.z);
    const dots: { x: number; y: number; r: number }[] = [];
    for (const { q, i } of order) {
      const p = m.papers[i];
      if (!p) continue;
      const deg = degree().get(p.paper) ?? 0;
      const rad = (5 + Math.min(4, deg * 0.5)) * (depth ? q.scale : 1);
      const field = p.field ?? null;
      const isOn = (picked()?.kind === "paper" && picked()?.index === i) || (hover()?.kind === "paper" && hover()?.index === i) || (focusIndex() === i && document.activeElement === canvas);
      const dim = on !== null && !on.has(i);
      hits.push({ id: `p${i}`, x: q.x, y: q.y, r: rad, z: q.z });
      dots.push({ x: q.x, y: q.y, r: rad + 2 });
      ctx.globalAlpha = (dim ? 0.3 : 1) * fade(q.z);
      ctx.fillStyle = field === null ? (c.dark ? "hsl(220, 8%, 55%)" : "hsl(220, 8%, 62%)") : `hsl(${hueOf(field)}, ${c.dark ? 60 : 65}%, ${c.dark ? 58 : 48}%)`;
      ctx.beginPath();
      ctx.arc(q.x, q.y, rad, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = c.bg;
      ctx.lineWidth = 1.5;
      ctx.stroke();
      if (isOn || matches().has(i)) {
        ctx.strokeStyle = c.accent;
        ctx.lineWidth = 2.5;
        ctx.beginPath();
        ctx.arc(q.x, q.y, rad + 2.5, 0, Math.PI * 2);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
    }

    // Names: topics first, then the papers most wanted, each only where it covers nothing.
    const blocked = legend ? [legendRect(legend, canvas)] : [];
    ctx.font = "600 12.5px system-ui, sans-serif";
    const topicWishes = m.fields.map((f, fi) => {
      const ps = f.papers.map((i) => pts[i]).filter((p): p is (typeof pts)[number] => !!p);
      const top = Math.min(...ps.map((p) => p.y));
      const cx = ps.reduce((s, p) => s + p.x, 0) / Math.max(1, ps.length);
      const text = f.name;
      return { id: `f${fi}`, text, x: cx, y: top - pad + 6, r: 0, w: ctx.measureText(text).width, h: 16, must: !depth, above: true };
    });
    const placedTopics = placeLabels(topicWishes, dots, w, h, blocked);
    ctx.font = "500 11.5px system-ui, sans-serif";
    const rank = (i: number): number => {
      const isPicked = picked()?.kind === "paper" && picked()?.index === i;
      const isHover = hover()?.kind === "paper" && hover()?.index === i;
      return (isPicked ? 1000 : 0) + (isHover ? 900 : 0) + (on?.has(i) ? 500 : 0) + (matches().has(i) ? 400 : 0) + (degree().get(m.papers[i]?.paper ?? "") ?? 0);
    };
    const wantOrder = m.papers.map((p, i) => ({ p, i })).sort((x, y) => rank(y.i) - rank(x.i));
    const paperWishes = wantOrder
      .filter(({ i }) => on === null || on.has(i) || m.papers.length <= 40)
      .map(({ p, i }) => {
        const q = pts[i] as (typeof pts)[number];
        const text = short(p.paper, on?.has(i) && on.size <= 8 ? 56 : 34);
        const must = (picked()?.kind === "paper" && picked()?.index === i) || (hover()?.kind === "paper" && hover()?.index === i);
        return { id: `p${i}`, text, x: q.x, y: q.y, r: 7, w: ctx.measureText(text).width, h: 14, must };
      });
    const firstPass = placeLabels(paperWishes, dots, w, h, [...blocked, ...placedTopics]);
    // A name with no room at its length gets a second try, shorter.
    const got = new Set(firstPass.map((l) => l.id));
    const shorter = paperWishes
      .filter((l) => !got.has(l.id) && l.text.length > 24)
      .map((l) => {
        const text = short(m.papers[Number(l.id.slice(1))]?.paper ?? "", 22);
        return { ...l, text, w: ctx.measureText(text).width };
      });
    const placedPapers = [...firstPass, ...placeLabels(shorter, dots, w, h, [...blocked, ...placedTopics, ...firstPass])];
    const texts = new Map([...topicWishes, ...paperWishes, ...shorter].map((l) => [l.id, l.text]));
    const halo = (text: string, x: number, y: number): void => {
      ctx.strokeStyle = c.bg;
      ctx.lineWidth = 3.5;
      ctx.lineJoin = "round";
      ctx.strokeText(text, x, y);
      ctx.fillText(text, x, y);
    };
    ctx.textAlign = "left";
    ctx.textBaseline = "top";
    for (const l of placedPapers) {
      const i = Number(l.id.slice(1));
      const dim = on !== null && !on.has(i);
      const strongOne = (picked()?.kind === "paper" && picked()?.index === i) || (hover()?.kind === "paper" && hover()?.index === i);
      ctx.font = `${strongOne ? 650 : 500} 11.5px system-ui, sans-serif`;
      ctx.fillStyle = c.fg;
      ctx.globalAlpha = dim ? 0.35 : strongOne ? 1 : 0.85;
      halo(texts.get(l.id) ?? "", l.x, l.y + 1);
    }
    ctx.font = "650 12.5px system-ui, sans-serif";
    for (const l of placedTopics) {
      const fi = Number(l.id.slice(1));
      ctx.fillStyle = `hsl(${hueOf(fi)}, ${c.dark ? 65 : 60}%, ${c.dark ? 72 : 36}%)`;
      ctx.globalAlpha = sel?.kind === "field" && sel.index !== fi ? 0.45 : 1;
      halo(texts.get(l.id) ?? "", l.x, l.y + 1);
      hits.push({ id: l.id, x: l.x + l.w / 2, y: l.y + l.h / 2, r: Math.max(l.w, l.h) / 2, z: -1 });
    }
    ctx.globalAlpha = 1;
    ctx.textBaseline = "alphabetic";
  };

  // Drawing: on every change; in 3D it turns slowly until touched.
  let frame = 0;
  let dirty = true;
  const tick = (): void => {
    if (mode() === "depth" && spinning()) {
      setCamera((cam) => ({ ...cam, yaw: cam.yaw + 0.0025 }));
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
    map();
    library();
    view();
    camera();
    hidden();
    hover();
    picked();
    links();
    mode();
    matches();
    focusIndex();
    sized();
    dirty = true;
  });
  // A new map starts fitted, with nothing chosen.
  createEffect(() => {
    map();
    setView(FITTED);
    setPicked(null);
  });

  // Pointer: drag moves (flat) or turns (3D), the wheel zooms at the pointer, a click chooses.
  let drag: { x: number; y: number; moved: boolean } | null = null;
  const local = (e: PointerEvent | WheelEvent | MouseEvent): Pt => {
    const r = canvas.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const under = (x: number, y: number): Picked => {
    const id = pick(x, y, hits);
    if (id) {
      const n = Number(id.slice(1));
      return id.startsWith("p") ? { kind: "paper", index: n } : { kind: "field", index: n };
    }
    let best: { d: number; index: number } | null = null;
    for (const s of segments) {
      const d = toSegment(x, y, s.a, s.b);
      if (d < 5 && (!best || d < best.d)) best = { d, index: s.index };
    }
    return best ? { kind: "edge", index: best.index } : null;
  };
  const zoomBy = (factor: number, at?: Pt): void => {
    if (mode() === "flat") setView((v) => zoomAt(v, factor, at?.x ?? size.w / 2, at?.y ?? size.h / 2, size.w, size.h));
    else setCamera((cam) => clamp({ ...cam, zoom: cam.zoom * factor }));
  };
  const fitView = (): void => {
    setView(FITTED);
    setCamera(DEFAULT_CAMERA);
  };
  const down = (e: PointerEvent): void => {
    setSpinning(false);
    setHover(null);
    drag = { ...local(e), moved: false };
    canvas.setPointerCapture(e.pointerId);
  };
  const move = (e: PointerEvent): void => {
    const p = local(e);
    if (drag) {
      const dx = p.x - drag.x;
      const dy = p.y - drag.y;
      if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true;
      if (drag.moved) {
        if (mode() === "flat") setView((v) => ({ ...v, x: v.x + dx, y: v.y + dy }));
        else setCamera((cam) => clamp({ ...cam, yaw: cam.yaw + dx * 0.008, pitch: cam.pitch + dy * 0.008 }));
        drag = { ...p, moved: true };
      }
      canvas.style.cursor = "grabbing";
      return;
    }
    const u = under(p.x, p.y);
    const was = hover();
    if (JSON.stringify(u) !== JSON.stringify(was)) setHover(u);
    canvas.style.cursor = u ? "pointer" : "grab";
  };
  const up = (e: PointerEvent): void => {
    const was = drag;
    drag = null;
    canvas.style.cursor = "grab";
    if (was && !was.moved) {
      const p = local(e);
      setPicked(under(p.x, p.y));
    }
  };
  const wheel = (e: WheelEvent): void => {
    e.preventDefault();
    setSpinning(false);
    zoomBy(Math.exp(-e.deltaY * 0.0015), local(e));
  };
  /** Papers in reading order on the screen: top to bottom, left to right. */
  const screenOrder = (): number[] =>
    shown
      .map((p, i) => ({ p, i }))
      .sort((a, b) => Math.round(a.p.y / 40) - Math.round(b.p.y / 40) || a.p.x - b.p.x)
      .map((x) => x.i);
  const keys = (e: KeyboardEvent): void => {
    const n = map()?.papers.length ?? 0;
    if (!n) return;
    const order = screenOrder();
    const at = order.indexOf(focusIndex());
    if (e.key === "ArrowRight" || e.key === "ArrowDown") setFocusIndex(order[(at + 1) % n] ?? 0);
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") setFocusIndex(order[(at - 1 + n) % n] ?? 0);
    else if (e.key === "Enter") setPicked({ kind: "paper", index: focusIndex() });
    else if (e.key === "Escape") setPicked(null);
    else if (e.key === "+" || e.key === "=") zoomBy(1.25);
    else if (e.key === "-") zoomBy(0.8);
    else if (e.key === "0") fitView();
    else return;
    e.preventDefault();
    setSpinning(false);
  };
  const toggleKind = (k: EdgeKind): void => {
    setHidden((h) => (h.has(k) ? new Set([...h].filter((x) => x !== k)) : new Set([...h, k])));
  };
  const findKeys = (e: KeyboardEvent): void => {
    if (e.key === "Enter") {
      const first = [...matches()][0];
      if (first !== undefined) setPicked({ kind: "paper", index: first });
    } else if (e.key === "Escape") setQuery("");
  };
  const hoverText = (): string => {
    const m = map();
    const s = hover();
    if (!m || !s || drag) return "";
    if (s.kind === "paper") return title(m.papers[s.index]?.paper ?? "");
    if (s.kind === "field") return t("map.topic_of", { name: m.fields[s.index]?.name ?? "", n: m.fields[s.index]?.papers.length ?? 0 });
    if (s.kind === "mark") return m.marks[s.index]?.names.join(" · ") ?? "";
    // A link has a card of its own: what kind it is and what it stands on.
    return "";
  };
  const hoverEdge = (): Edge | null => {
    const s = hover();
    return s?.kind === "edge" && !drag ? (map()?.edges[s.index] ?? null) : null;
  };
  const summary = (): string => {
    const m = map();
    if (!m) return props.scope;
    // No topics is said in the pane, not here.
    const topics = m.fields.length ? [count(m.fields.length, "map.n_topics_one", "map.n_topics")] : [];
    return [props.scope, count(m.papers.length, "map.n_papers_one", "map.n_papers"), count(m.edges.length, "map.n_links_one", "map.n_links"), ...topics].join(" · ");
  };

  return (
    <section class="map-view" aria-label={t("map.title")} ref={box}>
      <header class="map-head">
        <div class="map-title">
          <h2>{t("map.title")}</h2>
          <span class="muted small">{summary()}</span>
        </div>
        <div class="map-tools">
          <input class="ep-input map-find" type="search" placeholder={t("map.find")} aria-label={t("map.find")} value={query()} onInput={(e) => setQuery(e.currentTarget.value)} onKeyDown={findKeys} />
          <Show when={query().trim().length >= 2}>
            <span class="muted small" aria-live="polite">
              {t("map.found", { n: matches().size })}
            </span>
          </Show>
          <Segmented label={t("map.links")} value={links()} onChange={setLinks} options={[{ value: "strong", label: t("map.links_strong") }, { value: "all", label: t("map.links_all") }]} />
          <Segmented label={t("map.view")} value={mode()} onChange={setMode} options={[{ value: "flat", label: t("map.flat") }, { value: "depth", label: t("map.depth") }]} />
          <Show when={(map()?.not_profiled.length ?? 0) > 0}>
            <Button icon="network" disabled={reading()} onClick={() => void readMissing()}>
              {reading() ? t("connections.finding") : (map()?.not_profiled.length ?? 0) === 1 ? t("map.read_missing_one") : t("map.read_missing", { n: map()?.not_profiled.length ?? 0 })}
            </Button>
          </Show>
        </div>
      </header>
      <div class="map-body">
        <div class="map-stage">
          <Show when={map.error}>
            <p class="error map-empty">{map.error instanceof BusError ? map.error.message : String(map.error)}</p>
          </Show>
          <Show when={map() && map()?.papers.length === 0}>
            <p class="muted map-empty">{t("map.empty")}</p>
          </Show>
          <canvas
            ref={canvas}
            class="map-canvas"
            tabIndex={0}
            aria-label={mode() === "flat" ? t("map.canvas_label") : t("map.canvas_label_3d")}
            onPointerDown={down}
            onPointerMove={move}
            onPointerUp={up}
            onPointerLeave={() => setHover(null)}
            onWheel={wheel}
            onKeyDown={keys}
            onDblClick={(e) => zoomBy(1.6, local(e))}
          />
          <Show when={hoverText()}>
            <div class="map-hover-text">{hoverText()}</div>
          </Show>
          <Show when={hoverEdge()}>
            {(e) => (
              <div class="map-hover-card" role="status">
                <div class="map-hover-head" style={{ color: KIND_COLOUR[e().kind] }}>
                  <span class="map-swatch" classList={{ dashed: e().kind === "related" }} style={{ background: KIND_COLOUR[e().kind] }} />
                  {kindLabel(e().kind)} · {strength(e().confidence)}
                </div>
                <div class="map-hover-pair muted small">
                  {short(e().a, 40)} ↔ {short(e().b, 40)}
                </div>
                <SharedList shared={e().shared} most={5} />
                <Show when={!e().shared?.length}>
                  <span class="muted small">{t("connections.shared.none")}</span>
                </Show>
              </div>
            )}
          </Show>
          <div class="map-zoom">
            <IconButton icon="zoom-in" size="sm" label={t("map.zoom_in")} onClick={() => zoomBy(1.3)} />
            <IconButton icon="zoom-out" size="sm" label={t("map.zoom_out")} onClick={() => zoomBy(1 / 1.3)} />
            <button type="button" class="map-fit" onClick={fitView}>
              {t("map.fit")}
            </button>
          </div>
          <div class="map-legend" aria-label={t("map.legend")} ref={legend}>
            <For each={kinds()}>
              {(k) => (
                <button type="button" class="map-legend-item" aria-pressed={!hidden().has(k)} onClick={() => toggleKind(k)}>
                  <span class="map-swatch" classList={{ dashed: k === "related" }} style={{ background: KIND_COLOUR[k] }} />
                  {kindLabel(k)}
                </button>
              )}
            </For>
          </div>
        </div>
        <aside class="map-pane" aria-label={t("map.details")} aria-live="polite">
          <Show when={map()}>
            {(m) => (
              <Show
                when={picked()}
                keyed
                fallback={<Overview map={m()} short={short} onPick={setPicked} />}
              >
                {(p) => (
                  <div class="map-pane-body">
                    <button type="button" class="map-back" onClick={() => setPicked(null)}>
                      <Icon name="arrow-left" size={14} />
                      {t("map.overview")}
                    </button>
                    <Show when={p.kind === "paper"}>
                      <PaperPane index={p.index} map={m()} title={title} short={short} onPick={setPicked} onOpen={open} />
                    </Show>
                    <Show when={p.kind === "edge" && m().edges[p.index]}>
                      {(e) => <EdgePane edge={e()} short={short} title={title} onPick={setPicked} index={index()} onOpen={open} />}
                    </Show>
                    <Show when={p.kind === "mark" && m().marks[p.index]}>
                      {(k) => <MarkPane mark={k()} map={m()} short={short} onPick={setPicked} onOpen={open} />}
                    </Show>
                    <Show when={p.kind === "field"}>
                      <FieldPane index={p.index} map={m()} short={short} onPick={setPicked} />
                    </Show>
                  </div>
                )}
              </Show>
            )}
          </Show>
        </aside>
      </div>
      {/* The same map as a list, for a screen reader. */}
      <ul class="sr-only">
        <For each={map()?.papers ?? []}>
          {(p) => (
            <li>
              {title(p.paper)}
              {p.field !== undefined && p.field !== null ? ` (${map()?.fields[p.field]?.name ?? ""})` : ""}:{" "}
              {(map()?.edges ?? [])
                .filter((e) => e.a === p.paper || e.b === p.paper)
                .map((e) => `${kindLabel(e.kind)} ${title(e.a === p.paper ? e.b : e.a)}${sharedBrief(e.shared) ? ` (${sharedBrief(e.shared)})` : ""}`)
                .join("; ")}
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}

/** A paper's place on the flat map: the engine's plane, else its 3D place seen from the front. */
export function flatOf(p: { at: number[]; flat?: number[] }): Pt {
  const [x, y] = p.flat ?? [];
  return x !== undefined && y !== undefined ? { x, y } : { x: p.at[0] ?? 0, y: p.at[1] ?? 0 };
}

/** Whether a colour (as CSS gives it) is dark. */
export function isDark(css: string): boolean {
  const m = /^#([0-9a-f]{6})$/i.exec(css) ?? null;
  if (m) {
    const n = Number.parseInt(m[1] ?? "ffffff", 16);
    return ((n >> 16) & 255) * 0.299 + ((n >> 8) & 255) * 0.587 + (n & 255) * 0.114 < 128;
  }
  const rgb = /rgba?\(\s*(\d+)[ ,]+(\d+)[ ,]+(\d+)/.exec(css);
  if (rgb) return Number(rgb[1]) * 0.299 + Number(rgb[2]) * 0.587 + Number(rgb[3]) * 0.114 < 128;
  return false;
}

/** The legend's box in the canvas's pixels, kept free of names. */
export function legendRect(el: HTMLElement, canvas: HTMLCanvasElement): { x: number; y: number; w: number; h: number } {
  const a = el.getBoundingClientRect();
  const b = canvas.getBoundingClientRect();
  return { x: a.left - b.left, y: a.top - b.top, w: a.width, h: a.height };
}

/** What a topic is named by, in words. */
function namedBy(by: string): string {
  if (by === "method") return t("map.named_method");
  if (by === "equation") return t("map.named_equation");
  if (by === "title") return t("map.named_title");
  return t("map.named_terms");
}

function Swatch(props: { field: number | null | undefined }): JSX.Element {
  return <span class="map-swatch round" style={{ background: props.field === null || props.field === undefined ? "var(--fg-muted)" : `hsl(${hueOf(props.field)}, 65%, 50%)` }} />;
}

/** The pane with nothing chosen: the topics with their papers, and what papers share. */
function Overview(props: { map: LibraryMap; short: (id: string, max?: number) => string; onPick: (p: Picked) => void }): JSX.Element {
  const loose = (): number[] => props.map.papers.flatMap((p, i) => (p.field === undefined || p.field === null ? [i] : []));
  const topicsOf = (k: MapMark): number => new Set(k.uses.map((u) => props.map.papers[u.paper]?.field ?? `p${u.paper}`)).size;
  return (
    <div class="map-pane-body">
      <p class="muted small map-hint">{t("map.hint")}</p>
      <h3 class="map-pane-head">{t("map.topics")}</h3>
      <Show when={props.map.fields.length} fallback={<p class="muted small">{t("map.topics_none")}</p>}>
        <ul class="map-topics">
          <For each={props.map.fields}>
            {(f, fi) => (
              <li>
                <button type="button" class="map-topic" onClick={() => props.onPick({ kind: "field", index: fi() })}>
                  <Swatch field={fi()} />
                  <span class="map-topic-name">{f.name}</span>
                  <span class="muted small">{f.papers.length}</span>
                </button>
                <ul class="map-topic-papers">
                  <For each={f.papers}>
                    {(i) => (
                      <li>
                        <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "paper", index: i })}>
                          {props.short(props.map.papers[i]?.paper ?? "", 60)}
                        </button>
                      </li>
                    )}
                  </For>
                </ul>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Show when={loose().length}>
        <h4 class="map-pane-sub">{t("map.loose")}</h4>
        <ul class="map-topic-papers">
          <For each={loose()}>
            {(i) => (
              <li>
                <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "paper", index: i })}>
                  {props.short(props.map.papers[i]?.paper ?? "", 60)}
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <h3 class="map-pane-head">{t("map.shared")}</h3>
      <Show when={props.map.marks.length} fallback={<p class="muted small">{t("map.shared_none")}</p>}>
        <ul class="map-box-list">
          <For each={props.map.marks}>
            {(k, ki) => (
              <li>
                <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "mark", index: ki() })}>
                  <span class="map-diamond" style={{ background: k.kind === "equation" ? KIND_COLOUR.same_equation : KIND_COLOUR.same_method }} />
                  <span class="map-link-text">{k.name}</span>
                  <span class="muted small">{topicsOf(k) === 1 ? t("map.shared_by_one", { n: k.uses.length }) : t("map.shared_by", { n: k.uses.length, f: topicsOf(k) })}</span>
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}

/** A connection as a row: its kind, the other paper, and the model's sentence when made. */
function EdgeRow(props: { edge: Edge; from: string; short: (id: string, max?: number) => string; onPick: () => void }): JSX.Element {
  const other = (): string => (props.edge.a === props.from ? props.edge.b : props.edge.a);
  const parts = (): { text: string; side?: "a" | "b" }[] => nameSides(props.edge.explanation ?? "", props.edge.a === props.from ? t("map.this_paper") : props.short(props.edge.a, 32), props.edge.b === props.from ? t("map.this_paper") : props.short(props.edge.b, 32));
  return (
    <li class="map-edge-row">
      <button type="button" class="map-box-link" onClick={() => props.onPick()}>
        <span class="map-swatch" classList={{ dashed: props.edge.kind === "related" }} style={{ background: KIND_COLOUR[props.edge.kind] }} />
        <span class="map-link-text">
          <span class="map-edge-title">{props.short(other(), 70)}</span>
          <span class="muted small">
            {kindLabel(props.edge.kind)} · {strength(props.edge.confidence)}
          </span>
          <Show when={sharedBrief(props.edge.shared)}>
            <span class="small map-edge-shared">{sharedBrief(props.edge.shared)}</span>
          </Show>
          <Show when={props.edge.explanation}>
            <span class="map-edge-why small">
              <For each={parts()}>{(s) => (s.side ? <em>{s.text}</em> : s.text)}</For>
            </span>
          </Show>
        </span>
      </button>
    </li>
  );
}

function PaperPane(props: { index: number; map: LibraryMap; title: (id: string) => string; short: (id: string, max?: number) => string; onPick: (p: Picked) => void; onOpen: (id: string) => void }): JSX.Element {
  const p = (): LibraryMap["papers"][number] | undefined => props.map.papers[props.index];
  const id = (): string => p()?.paper ?? "";
  const edges = (): { e: Edge; i: number }[] =>
    props.map.edges
      .map((e, i) => ({ e, i }))
      .filter(({ e }) => e.a === id() || e.b === id())
      .sort((x, y) => y.e.confidence - x.e.confidence);
  const marks = (): { k: MapMark; i: number }[] => props.map.marks.map((k, i) => ({ k, i })).filter(({ k }) => k.uses.some((u) => u.paper === props.index));
  return (
    <>
      <h3 class="map-pane-title">{props.title(id())}</h3>
      <Show when={p()?.field !== undefined && p()?.field !== null}>
        <button type="button" class="map-chip" onClick={() => props.onPick({ kind: "field", index: p()?.field ?? 0 })}>
          <Swatch field={p()?.field} />
          {props.map.fields[p()?.field ?? 0]?.name}
        </button>
      </Show>
      <div class="connected-actions">
        <Button icon="book-open" onClick={() => props.onOpen(id())}>
          {t("connections.open")}
        </Button>
      </div>
      <h4 class="map-pane-sub">
        {t("map.connections")} <span class="muted">{edges().length}</span>
      </h4>
      <Show when={edges().length} fallback={<p class="muted small">{t("map.no_edges")}</p>}>
        <ul class="map-box-list">
          <For each={edges()}>{({ e, i }) => <EdgeRow edge={e} from={id()} short={props.short} onPick={() => props.onPick({ kind: "edge", index: i })} />}</For>
        </ul>
      </Show>
      <Show when={marks().length}>
        <h4 class="map-pane-sub">{t("map.its_shared")}</h4>
        <ul class="map-box-list">
          <For each={marks()}>
            {({ k, i }) => (
              <li>
                <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "mark", index: i })}>
                  <span class="map-diamond" style={{ background: k.kind === "equation" ? KIND_COLOUR.same_equation : KIND_COLOUR.same_method }} />
                  <span class="map-link-text">{k.name}</span>
                  <span class="muted small">{t("map.with_others", { n: k.uses.length - 1 })}</span>
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </>
  );
}

function EdgePane(props: { edge: Edge; title: (id: string) => string; short: (id: string, max?: number) => string; index: Map<string, number>; onPick: (p: Picked) => void; onOpen: (id: string) => void }): JSX.Element {
  // The model is asked once for each connection; the engine keeps the sentence.
  const [why] = createResource(
    () => props.edge.id,
    async (id) => {
      try {
        const e = await explain(id);
        return { text: e.explanation ?? t("connections.no_explanation"), made: !!e.explanation, failed: false };
      } catch (err) {
        const kind = err instanceof BusError ? (err.error.code === "failed" ? err.error.kind : err.error.code) : "";
        return { text: kind === "no_model" ? t("map.no_model") : t("map.model_failed"), made: false, failed: true };
      }
    },
  );
  const a = (): string => props.short(props.edge.a, 48);
  const b = (): string => props.short(props.edge.b, 48);
  const side = (s: string, source: string): string => (s === "a" ? a() : s === "b" ? b() : source === "known" ? t("connections.quote_known") : t("connections.quote_pack"));
  return (
    <>
      <p class="map-box-kind" style={{ color: KIND_COLOUR[props.edge.kind] }}>
        <span class="map-swatch" classList={{ dashed: props.edge.kind === "related" }} style={{ background: KIND_COLOUR[props.edge.kind] }} />
        {kindLabel(props.edge.kind)} · {strength(props.edge.confidence)}
      </p>
      <ul class="map-box-list map-pair">
        <For each={[props.edge.a, props.edge.b]}>
          {(p) => (
            <li>
              <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "paper", index: props.index.get(p) ?? 0 })}>
                <Icon name="file-text" size={14} />
                <span class="map-link-text">{props.title(p)}</span>
              </button>
            </li>
          )}
        </For>
      </ul>
      <h4 class="map-pane-sub">{t("connections.shared.head")}</h4>
      <Show when={props.edge.shared?.length} fallback={<p class="muted small">{t("connections.shared.none")}</p>}>
        <SharedList shared={props.edge.shared} />
      </Show>
      <h4 class="map-pane-sub">{t("map.why")}</h4>
      <div class="map-why">
        <Show when={!why.loading} fallback={<p class="muted">{t("connections.explaining")}</p>}>
          <p classList={{ muted: !why()?.made }}>
            <Show when={why()?.made} fallback={why()?.text}>
              <For each={nameSides(why()?.text ?? "", a(), b())}>{(s) => (s.side ? <em>{s.text}</em> : s.text)}</For>
            </Show>
          </p>
        </Show>
      </div>
      <ul class="connected-quotes">
        <For each={props.edge.evidence ?? []}>
          {(q) => (
            <li>
              <span class="muted small">
                {side(q.side, q.source)}
                {q.page ? ` · ${t("map.page", { n: q.page })}` : ""}
              </span>
              <blockquote>{q.quote}</blockquote>
            </li>
          )}
        </For>
      </ul>
      <div class="connected-actions">
        <Button icon="book-open" onClick={() => props.onOpen(props.edge.a)}>
          {t("map.open_named", { name: props.short(props.edge.a, 22) })}
        </Button>
        <Button icon="book-open" onClick={() => props.onOpen(props.edge.b)}>
          {t("map.open_named", { name: props.short(props.edge.b, 22) })}
        </Button>
      </div>
    </>
  );
}

function MarkPane(props: { mark: MapMark; map: LibraryMap; short: (id: string, max?: number) => string; onPick: (p: Picked) => void; onOpen: (id: string) => void }): JSX.Element {
  const others = (): string[] => props.mark.names.filter((n) => n !== props.mark.name);
  return (
    <>
      <p class="map-box-kind">{props.mark.kind === "equation" ? t("map.equation") : t("map.method")}</p>
      <h3 class="map-pane-title">{props.mark.name}</h3>
      <Show when={others().length}>
        <p class="small">
          <span class="muted">{t("connections.also_called")}:</span> {others().slice(0, 8).join(" · ")}
        </p>
      </Show>
      <ul class="connected-quotes">
        <For each={props.mark.uses}>
          {(u) => (
            <li>
              <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "paper", index: u.paper })}>
                <Swatch field={props.map.papers[u.paper]?.field} />
                <span class="map-link-text">
                  <strong>{props.short(props.map.papers[u.paper]?.paper ?? "", 60)}</strong>
                  <span class="muted small"> · {t("map.page", { n: u.page })}</span>
                </span>
              </button>
              <blockquote>{u.quote}</blockquote>
            </li>
          )}
        </For>
      </ul>
    </>
  );
}

function FieldPane(props: { index: number; map: LibraryMap; short: (id: string, max?: number) => string; onPick: (p: Picked) => void }): JSX.Element {
  const f = (): LibraryMap["fields"][number] | undefined => props.map.fields[props.index];
  const inside = (): ReadonlySet<number> => new Set(f()?.papers ?? []);
  const at = createMemo(() => new Map(props.map.papers.map((p, i) => [p.paper, i])));
  const fieldOf = (id: string): number | null => props.map.papers[at().get(id) ?? -1]?.field ?? null;
  const within = (): { e: Edge; i: number }[] =>
    props.map.edges
      .map((e, i) => ({ e, i }))
      .filter(({ e }) => inside().has(at().get(e.a) ?? -1) && inside().has(at().get(e.b) ?? -1))
      .sort((x, y) => y.e.confidence - x.e.confidence)
      .slice(0, 6);
  const outward = (): { field: number | null; n: number }[] => {
    const n = new Map<number | null, number>();
    for (const e of props.map.edges) {
      const ia = inside().has(at().get(e.a) ?? -1);
      const ib = inside().has(at().get(e.b) ?? -1);
      if (ia === ib) continue;
      const other = fieldOf(ia ? e.b : e.a);
      n.set(other, (n.get(other) ?? 0) + 1);
    }
    return [...n].map(([field, k]) => ({ field, n: k })).sort((x, y) => y.n - x.n);
  };
  const shared = (): { k: MapMark; i: number }[] => props.map.marks.map((k, i) => ({ k, i })).filter(({ k }) => k.uses.filter((u) => inside().has(u.paper)).length >= 2);
  return (
    <Show when={f()}>
      {(field) => (
        <>
          <p class="map-box-kind">
            <Swatch field={props.index} />
            {t("map.topic")}
          </p>
          <h3 class="map-pane-title">{field().name}</h3>
          <p class="muted small">{namedBy(field().named_by)}</p>
          <h4 class="map-pane-sub">
            {t("map.topic_papers")} <span class="muted">{field().papers.length}</span>
          </h4>
          <ul class="map-box-list">
            <For each={field().papers}>
              {(i) => (
                <li>
                  <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "paper", index: i })}>
                    <Icon name="file-text" size={14} />
                    <span class="map-link-text">{props.short(props.map.papers[i]?.paper ?? "", 70)}</span>
                  </button>
                </li>
              )}
            </For>
          </ul>
          <Show when={shared().length}>
            <h4 class="map-pane-sub">{t("map.topic_shared")}</h4>
            <ul class="map-box-list">
              <For each={shared()}>
                {({ k, i }) => (
                  <li>
                    <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "mark", index: i })}>
                      <span class="map-diamond" style={{ background: k.kind === "equation" ? KIND_COLOUR.same_equation : KIND_COLOUR.same_method }} />
                      <span class="map-link-text">{k.name}</span>
                    </button>
                  </li>
                )}
              </For>
            </ul>
          </Show>
          <Show when={within().length}>
            <h4 class="map-pane-sub">{t("map.topic_links")}</h4>
            <ul class="map-box-list">
              <For each={within()}>
                {({ e, i }) => (
                  <li>
                    <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "edge", index: i })}>
                      <span class="map-swatch" classList={{ dashed: e.kind === "related" }} style={{ background: KIND_COLOUR[e.kind] }} />
                      <span class="map-link-text">
                        {props.short(e.a, 30)} ↔ {props.short(e.b, 30)}
                        <span class="muted small"> · {kindLabel(e.kind)}</span>
                      </span>
                    </button>
                  </li>
                )}
              </For>
            </ul>
          </Show>
          <Show when={outward().length}>
            <h4 class="map-pane-sub">{t("map.topic_out")}</h4>
            <ul class="map-box-list">
              <For each={outward()}>
                {(o) => (
                  <li>
                    <Show
                      when={o.field !== null}
                      fallback={
                        <span class="map-box-link static">
                          <Swatch field={null} />
                          <span class="map-link-text">{t("map.loose")}</span>
                          <span class="muted small">{o.n}</span>
                        </span>
                      }
                    >
                      <button type="button" class="map-box-link" onClick={() => props.onPick({ kind: "field", index: o.field ?? 0 })}>
                        <Swatch field={o.field} />
                        <span class="map-link-text">{props.map.fields[o.field ?? 0]?.name}</span>
                        <span class="muted small">{o.n}</span>
                      </button>
                    </Show>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </>
      )}
    </Show>
  );
}
