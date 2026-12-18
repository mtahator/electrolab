// Side panels (P1.M2.SH.3): contents, page thumbnails, find results, bookmarks, annotations,
// references (P1.M6.UI.5), connections (Stage E).

import type { Bookmark, DocObject, Hit, OutlineItem, Paper } from "@electropaper/bindings";
import { BusError } from "@electropaper/bindings";
import { Button, Icon, IconButton, Segmented, showToast, t } from "@electropaper/kit";
import { For, type JSX, Match, Show, Switch, createEffect, createMemo, createResource, createSignal, on, onCleanup, onMount } from "solid-js";

import { AnnotationsPanel } from "../annotations/AnnotationsPanel";
import { ConnectedPanel } from "../connections/ConnectedPanel";
import { bus, onBusEvent, renderUrl } from "../host";
import { AiOutlineView } from "../intel/AiOutline";
import { ObjectPicture } from "../intel/ObjectPicture";
import { HistoryPanel } from "../history/HistoryPanel";
import { ReferencesPanel } from "../references/ReferencesPanel";
import { type FindOptions, find, pickHit, setFind, showFindMarks, stepFind } from "../viewer/find";
import { previewWidth } from "../viewer/previews";

export type PanelKind = "outline" | "thumbnails" | "find" | "bookmarks" | "annotations" | "references" | "connected" | "history";


export interface SidePanelProps {
  kind: PanelKind;
  paper: Paper | null;
  pages: number;
  current: number;
  openPapers: Paper[];
  onGoTo: (page: number, y: number | null) => void;
  /** Show hits (`paper` id → hits), and which one is active. */
  onHits: (hits: Hit[], active: number | null) => void;
  findFocus: number;
  /** Ask the person before something is deleted. */
  confirm: (message: string, detail: string) => Promise<boolean>;
}

export function SidePanel(props: SidePanelProps): JSX.Element {
  return (
    <div class="side-panel">
      <Switch>
        <Match when={!props.paper && props.kind !== "find"}>
          <p class="muted">{t("viewer.empty")}</p>
        </Match>
        <Match when={props.kind === "outline"}>
          <Outlines paper={props.paper as Paper} onGoTo={props.onGoTo} />
        </Match>
        <Match when={props.kind === "thumbnails"}>
          <Thumbnails paper={props.paper as Paper} pages={props.pages} current={props.current} onGoTo={props.onGoTo} />
        </Match>
        <Match when={props.kind === "find"}>
          <Find openPapers={props.openPapers} focus={props.findFocus} paper={props.paper} />
        </Match>
        <Match when={props.kind === "annotations"}>
          <AnnotationsPanel paper={props.paper as Paper} current={props.current} onGoTo={props.onGoTo} />
        </Match>
        <Match when={props.kind === "references"}>
          <ReferencesPanel paper={props.paper as Paper} onGoTo={(page, y) => props.onGoTo(page, y)} />
        </Match>
        <Match when={props.kind === "connected"}>
          <ConnectedPanel paper={props.paper as Paper} onGoTo={(page, y) => props.onGoTo(page, y)} />
        </Match>
        <Match when={props.kind === "history"}>
          <HistoryPanel paper={props.paper as Paper} onGoTo={(page, y) => props.onGoTo(page, y)} />
        </Match>
        <Match when={props.kind === "bookmarks"}>
          <Bookmarks paper={props.paper as Paper} current={props.current} onGoTo={props.onGoTo} />
        </Match>
      </Switch>
    </div>
  );
}

/** The section outline, or the AI outline (P1.M7.UI.3). */
function Outlines(props: { paper: Paper; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  // Which one was chosen last is kept, so the AI outline is there when the panel opens again.
  const [ai, setAiSignal] = createSignal(globalThis.localStorage?.getItem("ep.outline-ai") === "1");
  const setAi = (on: boolean): void => {
    setAiSignal(on);
    try {
      globalThis.localStorage?.setItem("ep.outline-ai", on ? "1" : "0");
    } catch {
      // A convenience.
    }
  };
  return (
    <>
      <div class="outline-switch">
        <Segmented
          wide
          label={t("panel.outline")}
          value={ai() ? "ai" : "sections"}
          onChange={(v) => setAi(v === "ai")}
          options={[
            { value: "sections", label: t("ai_outline.sections") },
            { value: "ai", label: t("ai_outline.title") },
          ]}
        />
      </div>
      <Show when={ai()} fallback={<Outline paper={props.paper} onGoTo={props.onGoTo} />}>
        <AiOutlineView paper={props.paper} onError={(e) => showToast(e instanceof BusError ? e.message : String(e))} />
      </Show>
    </>
  );
}

function Outline(props: { paper: Paper; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  const [items] = createResource(() => props.paper.file, (file) => bus("document.outline", { file }));
  const Node = (p: { item: OutlineItem; depth: number }): JSX.Element => {
    const [open, setOpen] = createSignal(p.depth < 1);
    const target = p.item.target;
    const children = p.item.children ?? [];
    return (
      <li>
        <div class="outline-row" style={{ "padding-inline-start": `${p.depth * 12}px` }}>
          <Show when={children.length > 0} fallback={<span class="twisty" />}>
            <button type="button" class="twisty" onClick={() => setOpen(!open())} aria-expanded={open()} aria-label={p.item.title}>
              <Icon name={open() ? "chevron-down" : "chevron-right"} size={14} />
            </button>
          </Show>
          <button
            type="button"
            class="outline-title"
            disabled={!target || target.kind !== "page"}
            onClick={() => target && target.kind === "page" && props.onGoTo(target.page, target.top ?? null)}
          >
            {p.item.title}
          </button>
        </div>
        <Show when={open() && children.length > 0}>
          <ul>
            <For each={children}>{(c) => <Node item={c} depth={p.depth + 1} />}</For>
          </ul>
        </Show>
      </li>
    );
  };
  // The paper's own bookmarks, else the outline found from its headings (P1.M4.OBJ.4), then
  // jump lists of figures, tables and equations. Refreshed when preparation finishes.
  const [contents, { refetch }] = createResource(() => props.paper.file, (file) => bus("document.contents", { file }).catch(() => null));
  const off = onBusEvent("document.prepared", (e) => {
    if ((e.data as { file?: { hash?: string } }).file?.hash === props.paper.file.hash) void refetch();
  });
  onCleanup(() => void off.then((f) => f()));
  const sections = (): OutlineItem[] => (items()?.length ? (items() as OutlineItem[]) : (contents()?.sections ?? []));
  const Jump = (q: { title: string; list: DocObject[] }): JSX.Element => {
    const [open, setOpen] = createSignal(false);
    return (
      <Show when={q.list.length > 0}>
        <div class="jump">
          <button type="button" class="jump-head" aria-expanded={open()} onClick={() => setOpen(!open())}>
            <Icon name={open() ? "chevron-down" : "chevron-right"} size={14} />
            <span>{q.title}</span>
            <span class="muted small">{q.list.length}</span>
          </button>
          <Show when={open()}>
            <ul class="outline">
              <For each={q.list}>
                {(o) => (
                  <li>
                    <button type="button" class="outline-title jump-item" classList={{ equation: o.kind === "equation" }} onClick={() => props.onGoTo(o.rect.page, Math.max(0, o.rect.y0 - 40))}>
                      <ObjectPicture file={props.paper.file} rect={o.rect} label={o.label} equation={o.kind === "equation"} />
                      <span class="jump-label">
                        <strong>{o.label}</strong>
                        {/* Equations are shown as their picture, never as math-font text. */}
                        <Show when={o.kind !== "equation"}>
                          <span class="muted small">{(o.text ?? "").replace(o.label ?? "", "").replace(/^[\s:.]+/, "").slice(0, 90)}</span>
                        </Show>
                      </span>
                    </button>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </div>
      </Show>
    );
  };
  return (
    <Show when={items() !== undefined} fallback={<p class="muted">{t("viewer.loading")}</p>}>
      <Show when={sections().length > 0} fallback={<p class="muted">{t("panel.no_outline")}</p>}>
        <Show when={!items()?.length}>
          <p class="muted small">{t("intel.generated_outline")}</p>
        </Show>
        <ul class="outline">
          <For each={sections()}>{(item) => <Node item={item} depth={0} />}</For>
        </ul>
      </Show>
      <Show when={contents()}>
        {(c) => (
          <div class="jumps">
            <Jump title={t("intel.figures")} list={c().figures} />
            <Jump title={t("intel.tables")} list={c().tables} />
            <Jump title={t("intel.equations")} list={c().equations} />
          </div>
        )}
      </Show>
    </Show>
  );
}

function Thumbnails(props: { paper: Paper; pages: number; current: number; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  let list!: HTMLDivElement;
  // Keyed by document: another paper starts anew, with its own pages and pictures.
  const [urls, setUrls] = createSignal<Record<string, string>>({});
  const items = createMemo(() => {
    const { file } = props.paper;
    return Array.from({ length: props.pages }, (_, i) => ({ file, page: i + 1, key: `${file.hash}:${i + 1}` }));
  });
  const shown = new WeakMap<Element, { file: Paper["file"]; page: number; key: string }>();
  let io: IntersectionObserver | undefined;
  onMount(() => {
    io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          const it = shown.get(e.target);
          if (!e.isIntersecting || !it) continue;
          io?.unobserve(e.target);
          void bus("document.render", { file: it.file, page: it.page, width_px: previewWidth() })
            .then((r) => setUrls((u) => ({ ...u, [it.key]: renderUrl(r.image.hash) })))
            .catch(() => {});
        }
      },
      { root: list, rootMargin: "300px" },
    );
    onCleanup(() => io?.disconnect());
  });
  createEffect(
    on(
      () => props.current,
      (p) => list.querySelector(`[data-page="${p}"]`)?.scrollIntoView({ block: "nearest" }),
    ),
  );
  return (
    <div class="thumbs" ref={list}>
      <For each={items()}>
        {(it) => (
          <button
            type="button"
            class="thumb"
            classList={{ active: it.page === props.current }}
            data-page={it.page}
            ref={(el) => {
              shown.set(el, it);
              queueMicrotask(() => io?.observe(el));
            }}
            onClick={() => props.onGoTo(it.page, null)}
          >
            <Show when={urls()[it.key]} fallback={<div class="thumb-placeholder" />}>
              {(src) => <img src={src()} alt="" draggable={false} />}
            </Show>
            <span>{it.page}</span>
          </button>
        )}
      </For>
    </div>
  );
}

function Find(props: { openPapers: Paper[]; focus: number; paper: Paper | null }): JSX.Element {
  let input!: HTMLInputElement;
  createEffect(on(() => props.focus, () => queueMicrotask(() => input?.select())));
  onMount(showFindMarks);
  const paperName = (hash: string): string => {
    const p = props.openPapers.find((x) => x.file.hash === hash);
    return p?.title ?? p?.original_name ?? "";
  };
  return (
    <div class="find">
      <input
        ref={input}
        class="ep-input"
        type="search"
        placeholder={t("find.placeholder")}
        value={find.query}
        onInput={(e) => setFind({ query: e.currentTarget.value })}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            stepFind(e.shiftKey ? -1 : 1);
          }
        }}
      />
      <div class="find-options">
        <label class="field">
          {t("find.mode")}
          <select class="ep-select" value={find.mode} onChange={(e) => setFind({ mode: e.currentTarget.value as FindOptions["mode"] })}>
            <option value="word_forms">{t("find.mode_word_forms")}</option>
            <option value="exact">{t("find.mode_exact")}</option>
            <option value="fuzzy">{t("find.mode_fuzzy")}</option>
          </select>
        </label>
        <label class="check">
          <input type="checkbox" checked={find.caseSensitive} onChange={(e) => setFind({ caseSensitive: e.currentTarget.checked })} />
          {t("find.case")}
        </label>
        <label class="check">
          <input type="checkbox" checked={find.wholeWord} onChange={(e) => setFind({ wholeWord: e.currentTarget.checked })} />
          {t("find.whole")}
        </label>
        <label class="check">
          <input type="checkbox" checked={find.allTabs} onChange={(e) => setFind({ allTabs: e.currentTarget.checked })} />
          {t("find.all_tabs")}
        </label>
      </div>
      <Show when={find.error}>
        <p class="error">{find.error}</p>
      </Show>
      <Show when={find.total !== null}>
        <p class="muted find-summary">
          <Show when={find.progress}>
            {(pr) => <span class="spinner" role="img" aria-label={t("find.searching", { done: pr().done, total: pr().total })} />}
          </Show>
          {find.total === 0 && !find.progress ? t("find.none") : t("find.results", { n: find.total ?? 0 })}
        </p>
      </Show>
      <ol class="find-results">
        <For each={find.hits}>
          {(h, i) => (
            <li>
              <button type="button" class="find-hit" classList={{ active: find.active === i() }} onClick={() => pickHit(i())}>
                <span class="muted">
                  <Show when={find.allTabs}>{paperName(h.paper)} · </Show>p. {h.page}
                </span>
                <span>
                  {h.before} <mark>{h.matched}</mark> {h.after}
                </span>
              </button>
            </li>
          )}
        </For>
      </ol>
    </div>
  );
}

function Bookmarks(props: { paper: Paper; current: number; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  const [list, setList] = createSignal<Bookmark[]>([]);
  const load = async (): Promise<void> => {
    const st = await bus("workspace.get_reading_state", { paper: props.paper.id });
    setList(st.bookmarks ?? []);
  };
  createEffect(on(() => props.paper.id, () => void load()));
  const add = async (): Promise<void> => {
    await bus("workspace.add_bookmark", { name: "", location: { paper: props.paper.id, page: props.current } });
    await load();
  };
  const remove = async (b: Bookmark): Promise<void> => {
    await bus("workspace.remove_bookmark", { id: b.id });
    await load();
  };
  return (
    <div class="bookmarks">
      <Button icon="bookmark-plus" onClick={() => void add()}>{t("panel.add_bookmark")}</Button>
      <Show when={list().length > 0} fallback={<p class="muted">{t("panel.no_bookmarks")}</p>}>
        <ul>
          <For each={list()}>
            {(b) => (
              <li class="bookmark-row">
                <button type="button" class="outline-title" onClick={() => props.onGoTo(b.location.page, b.location.target?.y0 ?? null)}>
                  {b.name}
                </button>
                <IconButton icon="trash" size="sm" class="row-action" label={t("panel.remove_bookmark")} onClick={() => void remove(b)} />
              </li>
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}
