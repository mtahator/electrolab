// The library view (P1.M2.SH.4, folders P1.M4.RSP.14): home with its folders, all papers, recently
// opened, tags; search by title, authors or DOI; sort; several papers at once: select, move by menu
// or by dragging, remove with Undo, and suggested sorting (design language §17.10).

import type { Paper, PaperSort } from "@electropaper/bindings";
import { Button, EmptyState, Icon, IconButton, Segmented, openMenu, showToast, t, primary } from "@electropaper/kit";
import { For, type JSX, Show, createEffect, createMemo, createSignal, onCleanup, onMount, untrack } from "solid-js";

import { bus, pickFolder, renderUrl } from "../host";

import { type FolderGroup, applyFolders, collections, filter, papers, pathOf, project, refresh, removePapers, renamePaper, setAirGap, setFilter, setPaperTags, tags, titleOf } from "../library";
import { ask, askOpen, makeDigests, refreshDigests, setAskOpen } from "../assistant/ask";
import { canExplain, refreshLanguageModels } from "../assistant/explain";
import { setSettingsOpen } from "../intel/state";
import { attachFiles, attachmentsOf, detach, notAttached, refreshAttachments, supplementPapers, supplements } from "../intel/attachments";
import { AskView } from "./AskView";
import { BrainMark } from "./BrainMark";
import { FolderPath, FolderTiles, FolderTree, dropOn, folderMenu, setDropOn } from "./LibraryFolders";
import { Prompt } from "./Overlays";
import { SortSheet } from "./SortSheet";
import { CiteSheet } from "../references/CiteSheet";
import { SummarySheet } from "./SummarySheet";
import { ZoteroSheet } from "./ZoteroSheet";
import { MatrixSheet } from "./MatrixSheet";
import { HighlightsView } from "./HighlightsView";
import { MapView } from "../connections/MapView";
import { ProjectSheet } from "./ProjectSheet";
import { libraryUndo } from "./undo-slot";

// The library map shown (design connections §17, §17.5, §18.7): kept outside the view, so going
// to a paper and back keeps it, and remembered, so it opens again after a restart. `all` is the
// whole library (from Home, or a list with nothing in it).
type MapOf = { ids: string[]; scope: string; all?: boolean };
const readMap = (): MapOf | null => {
  try {
    const v = JSON.parse(globalThis.localStorage?.getItem("ep.library-map") ?? "null") as MapOf | null;
    return v && Array.isArray(v.ids) && typeof v.scope === "string" ? v : null;
  } catch {
    return null;
  }
};
const [mapOf, setMapSignal] = createSignal<MapOf | null>(readMap());
function setMapOf(m: MapOf | null): void {
  setMapSignal(m);
  try {
    if (m) globalThis.localStorage?.setItem("ep.library-map", JSON.stringify(m));
    else globalThis.localStorage?.removeItem("ep.library-map");
  } catch {
    // A convenience.
  }
}

export interface LibraryViewProps {
  onOpen: (p: Paper) => void;
  /** Open a paper at a place. */
  onOpenAt: (p: Paper, page: number, y: number) => void;
  onAdd: () => void;
  confirm: (message: string) => Promise<boolean>;
  onError: (e: unknown) => void;
  /** A paper left the library (its open tabs close). */
  onRemoved?: (p: Paper) => void;
}

/** How long a change in the Library can be undone from its toast (design language §17.10). */
const UNDO_MS = 10_000;

export function LibraryView(props: LibraryViewProps): JSX.Element {
  // List or covers, remembered (design language §17.10).
  const readView = (): "list" | "covers" => {
    try {
      return globalThis.localStorage?.getItem("ep.library-view") === "covers" ? "covers" : "list";
    } catch {
      return "list";
    }
  };
  const [view, setViewSignal] = createSignal<"list" | "covers">(readView());
  const setView = (v: "list" | "covers"): void => {
    setViewSignal(v);
    try {
      globalThis.localStorage?.setItem("ep.library-view", v);
    } catch {
      // A convenience.
    }
  };
  const [renaming, setRenaming] = createSignal<string | null>(null);
  const safe = (f: () => Promise<unknown>): void => void f().catch(props.onError);
  const act = { safe, confirm: (m: string) => props.confirm(m) };

  // ---- selecting several papers ----------------------------------------------------------------
  const [selected, setSelected] = createSignal<ReadonlySet<string>>(new Set());
  let anchor: string | null = null;
  const chosen = createMemo(() => papers().filter((p) => selected().has(p.id)));
  onMount(() => void refreshAttachments());
  // An SI PDF is listed under the paper it belongs to, not on its own (plan C7).
  const listed = createMemo(() => {
    const si = supplementPapers();
    return si.size === 0 ? papers() : papers().filter((p) => !si.has(p.id));
  });
  // Only what is shown can be selected: nothing unseen is moved or removed.
  createEffect(() => {
    const here = new Set(papers().map((p) => p.id));
    if ([...untrack(selected)].some((x) => !here.has(x))) setSelected((v) => new Set([...v].filter((x) => here.has(x))));
  });
  const toggle = (id: string): void => {
    setSelected((v) => (v.has(id) ? new Set([...v].filter((x) => x !== id)) : new Set([...v, id])));
    anchor = id;
  };
  const range = (id: string): void => {
    const ids = papers().map((p) => p.id);
    const [i, j] = [ids.indexOf(anchor ?? id), ids.indexOf(id)].sort((x, y) => x - y) as [number, number];
    setSelected((v) => new Set([...v, ...ids.slice(Math.max(0, i), j + 1)]));
  };
  const clear = (): void => void setSelected(new Set<string>());
  /** A click on a paper: opens it, or selects while something is selected. */
  const click = (e: MouseEvent, p: Paper): void => {
    if (dragged) return;
    if (e.shiftKey) range(p.id);
    else if (primary(e) || selected().size > 0) toggle(p.id);
    else props.onOpen(p);
  };
  const Check = (c: { paper: Paper }): JSX.Element => (
    <input
      type="checkbox"
      class="paper-check"
      checked={selected().has(c.paper.id)}
      aria-label={t("library.select", { title: titleOf(c.paper) })}
      onClick={(e) => {
        e.stopPropagation();
        if (e.shiftKey) {
          e.preventDefault();
          range(c.paper.id);
        } else toggle(c.paper.id);
      }}
    />
  );

  // ---- moving and removing, each with Undo -------------------------------------------------------
  // Undo is offered 10 s in a toast that waits while it is pointed at or focused (design language
  // §17.10), and Ctrl+Z on the Library does the same (`libraryUndo`), once.
  const undoable = (message: string, undo: () => Promise<void>): void => {
    const run = libraryUndo.keep(undo);
    showToast(message, { label: t("common.undo"), run: () => void run().catch(props.onError) }, UNDO_MS);
  };
  const move = (ids: string[], to: string | null): void =>
    safe(async () => {
      const undo = await applyFolders([to ? { papers: ids, collection: to } : { papers: ids }]);
      clear();
      undoable(to ? t("library.moved", { n: ids.length, to: pathOf(to) }) : t("library.moved_out", { n: ids.length }), undo);
    });
  const remove = (list: Paper[]): void =>
    safe(async () => {
      const undo = await removePapers(list.map((p) => p.id));
      for (const p of list) props.onRemoved?.(p);
      clear();
      undoable(list.length === 1 ? t("library.removed", { title: titleOf(list[0]) }) : t("library.removed_many", { n: list.length }), undo);
    });
  const [namingFor, setNamingFor] = createSignal<string[] | null>(null);
  const moveMenu = (at: DOMRect, ids: string[]): void => folderMenu(t("library.move_to"), at, (to) => move(ids, to), { top: t("library.no_folder"), make: () => setNamingFor(ids) });
  const intoNew = (name: string): void => {
    const ids = namingFor() ?? [];
    setNamingFor(null);
    safe(async () => {
      const undo = await applyFolders([{ papers: ids, new: { name, parent: filter().collection } }]);
      clear();
      undoable(t("library.moved", { n: ids.length, to: name }), undo);
    });
  };
  const [summaryOf, setSummaryOf] = createSignal<Paper | null>(null);
  const [citeOf, setCiteOf] = createSignal<Paper | null>(null);
  const [matrixOf, setMatrixOf] = createSignal<Paper[] | null>(null);
  const [projectOf, setProjectOf] = createSignal<string[] | null>(null);
  const [zoteroOpen, setZoteroOpen] = createSignal(false);
  /** The library, or the papers chosen, written to a folder as files (plan C10). */
  const exportFiles = (ids?: string[]): void =>
    safe(async () => {
      const folder = await pickFolder(t("export_files.choose"));
      if (!folder) return;
      showToast(t("export_files.writing"));
      const r = await bus("publishing.export_library", ids ? { folder, papers: ids } : { folder });
      showToast(t("export_files.done", { n: r.papers, folder: r.folder }));
    });
  /** Summaries of the selected papers, in the background. */
  const summarise = (): void =>
    safe(async () => {
      await refreshLanguageModels();
      if (!canExplain()) return void showToast(t("explain.no_model"), { label: t("explain.open_settings"), run: () => setSettingsOpen(true) });
      const ids = [...selected()];
      await makeDigests({ full: false, papers: ids });
      clear();
      showToast(t("summary.started", { n: ids.length }), { label: t("summary.show"), run: () => setAskOpen(true) });
    });
  const [sorting, setSorting] = createSignal<Paper[] | null>(null);
  const applySorting = (groups: FolderGroup[]): void => {
    setSorting(null);
    safe(async () => {
      const undo = await applyFolders(groups);
      clear();
      undoable(t("sort.done", { n: groups.reduce((a, g) => a + g.papers.length, 0), folders: groups.length }), undo);
    });
  };

  // ---- dragging onto a folder (mouse and pen; a touch scrolls) -----------------------------------
  const [drag, setDrag] = createSignal<{ ids: string[]; x: number; y: number } | null>(null);
  let press: { id: string; x: number; y: number } | null = null;
  let dragged = false;
  const folderAt = (x: number, y: number): string | null => document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-folder]")?.dataset.folder ?? null;
  const onPress = (e: PointerEvent, p: Paper): void => {
    dragged = false;
    if (e.button !== 0 || e.pointerType === "touch" || renaming() || (e.target as HTMLElement).closest("input, select, .row-action, .cover-menu")) return;
    press = { id: p.id, x: e.clientX, y: e.clientY };
  };
  onMount(() => {
    void refreshDigests().catch(() => {});
    const onMove = (e: PointerEvent): void => {
      if (!press) return;
      if (!drag() && Math.hypot(e.clientX - press.x, e.clientY - press.y) < 8) return;
      dragged = true;
      const ids = selected().has(press.id) ? [...selected()] : [press.id];
      setDrag({ ids, x: e.clientX, y: e.clientY });
      setDropOn(folderAt(e.clientX, e.clientY));
    };
    const onUp = (e: PointerEvent): void => {
      const d = drag();
      press = null;
      setDrag(null);
      setDropOn(null);
      if (!d || e.type === "pointercancel") return;
      const to = folderAt(e.clientX, e.clientY);
      if (to !== null) move(d.ids, to || null);
      // The click that follows a drag does not open the paper.
      window.setTimeout(() => {
        dragged = false;
      }, 0);
    };
    const onKey = (e: KeyboardEvent): void => {
      const el = e.target as HTMLElement;
      if (askOpen() || mapOf()) return;
      if (el.closest("input:not(.paper-check), textarea, select, .ep-dialog, .ep-menu")) return;
      if (e.key === "Escape" && drag()) {
        press = null;
        setDrag(null);
        setDropOn(null);
      } else if (e.key === "Escape" && selected().size > 0) clear();
      else if (primary(e) && e.key.toLowerCase() === "a") {
        e.preventDefault();
        setSelected(new Set(papers().map((p) => p.id)));
      } else if (e.key === "Delete" && selected().size > 0) {
        e.preventDefault();
        e.stopPropagation();
        remove(chosen());
      }
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
    window.addEventListener("keydown", onKey);
    onCleanup(() => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
      window.removeEventListener("keydown", onKey);
    });
  });

  // Attach files to a paper: each on its own, the ones that did not go are named in one message.
  const attach = async (p: Paper): Promise<void> => {
    const r = await attachFiles(p.id, t("supplement.attach"));
    if (r.attached > 0) showToast(r.attached === 1 ? t("supplement.attached_one") : t("supplement.attached", { n: r.attached }));
    if (r.failed.length > 0) props.onError(new Error(notAttached(r.failed)));
  };

  const menu = (at: DOMRect, p: Paper): void =>
    openMenu(
      titleOf(p),
      [
        { label: t("library.open"), icon: "file-plus", run: () => props.onOpen(p) },
        { label: t("summary.title"), icon: "list-tree", run: () => setSummaryOf(p) },
        { label: t("cite.title"), icon: "quote", run: () => setCiteOf(p) },
        ...(p.external ?? [])
          .filter((e) => e.citekey)
          .slice(0, 1)
          .map((e) => ({ label: t("zotero.copy_citekey", { key: e.citekey ?? "" }), icon: "copy" as const, run: () => void navigator.clipboard.writeText(e.citekey ?? "").then(() => showToast(t("cite.copied"))) })),
        { label: t("library.rename"), icon: "pen-line", shortcut: "F2", run: () => setRenaming(p.id) },
        { label: t("library.move_to"), icon: "folder", run: () => moveMenu(at, [p.id]) },
        { label: t("supplement.attach"), icon: "file-plus", run: () => void attach(p).catch(props.onError) },
        { label: p.air_gapped ? t("library.stop_offline") : t("library.keep_offline"), icon: "cloud-off", run: () => void setAirGap({ paper: p.id }, !p.air_gapped).catch(props.onError) },
        { separator: true },
        { label: t("library.remove"), icon: "trash", shortcut: "Delete", run: () => remove([p]) },
      ],
      at,
    );
  const keys = (e: KeyboardEvent, p: Paper): void => {
    if (renaming() || editingTags()) return;
    if (e.key === "F2") {
      e.preventDefault();
      setRenaming(p.id);
    } else if (e.key === "Delete" && selected().size === 0) {
      e.preventDefault();
      remove([p]);
    }
  };
  const [editingTags, setEditingTags] = createSignal<string | null>(null);
  const recentSelected = (): boolean => filter().sort === "opened" && !filter().collection && !filter().tag && !filter().unfiled;
  /** A filter of the list; it leaves asking. */
  const [marksOpen, setMarksOpen] = createSignal(false);
  /** The map of the papers shown or selected (design connections §17). */

  const shownScope = (): string => {
    const f = filter();
    if (f.collection) return pathOf(f.collection);
    if (f.tag) return `#${f.tag}`;
    if (f.unfiled) return t("library.home");
    return f.sort === "opened" ? t("library.recent") : t("library.all");
  };
  const openMap = (chosenOnly: boolean): void => {
    setAskOpen(false);
    setMarksOpen(false);
    if (chosenOnly && chosen().length > 0) setMapOf({ ids: chosen().map((p) => p.id), scope: t("library.selected", { n: chosen().length }) });
    // Home holds only the papers in no folder, and a list may be empty: the map is then of the
    // whole library, so it never opens on nothing.
    else if (homeSelected() || listed().length === 0) setMapOf({ ids: [], all: true, scope: t("library.all") });
    else setMapOf({ ids: listed().map((p) => p.id), scope: shownScope() });
  };
  const show = (f: Parameters<typeof setFilter>[0]): void => {
    setAskOpen(false);
    setMarksOpen(false);
    setMapOf(null);
    setFilter(f);
  };
  const homeSelected = (): boolean => filter().unfiled && !filter().collection && !filter().tag;

  return (
    <div class="library-view">
      <nav class="library-nav">
        <h2>{project()?.name ?? t("library.title")}</h2>
        <button type="button" class="nav-item nav-ask" classList={{ active: askOpen() }} title={`${t("ask.title")} (Ctrl+Shift+L)`} onClick={() => (setMarksOpen(false), setMapOf(null), setAskOpen(true))}>
          <span class="nav-name">{t("ask.title")}</span>
          <Icon name="sparkles" size={16} />
        </button>
        <button type="button" class="nav-item nav-map" classList={{ active: mapOf() !== null && !askOpen() }} title={t("map.nav_hint")} onClick={() => openMap(false)}>
          <span class="nav-name">{t("map.title")}</span>
          <Icon name="network" size={16} />
        </button>
        <button type="button" class="nav-item nav-highlights" classList={{ active: marksOpen() && !askOpen() }} onClick={() => (setAskOpen(false), setMapOf(null), setMarksOpen(true))}>
          <span class="nav-name">{t("highlights.title")}</span>
          <Icon name="highlighter" size={16} />
        </button>
        <button type="button" class="nav-item" data-folder="" classList={{ active: !askOpen() && homeSelected(), drop: dropOn() === "" }} onClick={() => show({ collection: null, unfiled: true, tag: null })}>
          {t("library.home")}
        </button>
        <button type="button" class="nav-item" classList={{ active: !askOpen() && !filter().collection && !filter().tag && !filter().unfiled && !recentSelected() }} onClick={() => show({ collection: null, unfiled: false, tag: null, sort: "added" })}>
          {t("library.all")}
        </button>
        <button type="button" class="nav-item" classList={{ active: !askOpen() && recentSelected() }} onClick={() => show({ collection: null, unfiled: false, tag: null, sort: "opened" })}>
          {t("library.recent")}
        </button>
        <h3>{t("library.folders")}</h3>
        <FolderTree {...act} />
        <Show when={tags().length > 0}>
          <h3>{t("library.tags")}</h3>
          <div class="tag-cloud">
            <For each={tags()}>
              {(tg) => (
                <button type="button" class="tag" classList={{ active: !askOpen() && filter().tag === tg.tag }} onClick={() => show({ tag: filter().tag === tg.tag ? null : tg.tag, collection: null, unfiled: false })}>
                  {tg.tag} <span class="muted">{tg.papers}</span>
                </button>
              )}
            </For>
          </div>
        </Show>
      </nav>
      <Show when={askOpen()}>
        <AskView onOpenAt={props.onOpenAt} onError={props.onError} />
      </Show>
      <Show when={marksOpen() && !askOpen()}>
        <HighlightsView onOpenAt={props.onOpenAt} onError={props.onError} />
      </Show>
      <Show when={!askOpen() && !marksOpen() && mapOf()} keyed>
        {(m) => <MapView ids={m.ids} all={m.all} scope={m.scope} onOpen={props.onOpen} />}
      </Show>
      <section class="library-main" classList={{ away: askOpen() || marksOpen() || mapOf() !== null }}>
        <Show when={selected().size > 0}>
          <div class="library-selection" role="toolbar" aria-label={t("library.selection")}>
            <strong>{t("library.selected", { n: selected().size })}</strong>
            <Button icon="folder" onClick={(e) => moveMenu((e.currentTarget as HTMLElement).getBoundingClientRect(), [...selected()])}>
              {t("library.move_to")}
            </Button>
            <Button icon="sparkles" onClick={() => setSorting(chosen())}>
              {t("sort.action")}
            </Button>
            <Button icon="folder" onClick={() => setProjectOf([...selected()])}>
              {t("project_add.short")}
            </Button>
            <Button icon="table" onClick={() => setMatrixOf(chosen())}>
              {t("matrix.action")}
            </Button>
            <Button icon="network" onClick={() => openMap(true)}>
              {t("map.title")}
            </Button>
            <Button icon="file-down" onClick={() => exportFiles([...selected()])}>
              {t("export_files.short")}
            </Button>
            <Button icon="list-tree" onClick={summarise}>
              {t("summary.make_short")}
            </Button>
            <Button icon="trash" onClick={() => remove(chosen())}>
              {t("library.remove_short")}
            </Button>
            <Button variant="quiet" onClick={() => setSelected(new Set(papers().map((p) => p.id)))}>
              {t("library.select_all")}
            </Button>
            <Button variant="quiet" icon="x" onClick={clear}>
              {t("library.clear")}
            </Button>
          </div>
        </Show>
        <div class="library-tools" classList={{ away: selected().size > 0 }}>
          <input class="ep-input grow" type="search" aria-label={t("library.search")} placeholder={t("library.search")} value={filter().query} onInput={(e) => setFilter({ query: e.currentTarget.value })} />
          <label class="field">
            {t("library.sort")}
            <select class="ep-select" value={filter().sort} onChange={(e) => setFilter({ sort: e.currentTarget.value as PaperSort })}>
              <option value="added">{t("library.sort_added")}</option>
              <option value="opened">{t("library.sort_opened")}</option>
              <option value="title">{t("library.sort_title")}</option>
            </select>
          </label>
          <Segmented
            label={t("library.view")}
            value={view()}
            options={[
              { value: "list", label: t("library.view_list"), icon: "list-checks" },
              { value: "covers", label: t("library.view_covers"), icon: "layout-grid" },
            ]}
            onChange={setView}
          />
          <IconButton icon="library" label={t("zotero.import")} onClick={() => setZoteroOpen(true)} />
          <IconButton icon="file-down" label={t("export_files.action")} onClick={() => exportFiles()} />
          <Button variant="primary" icon="file-plus" onClick={props.onAdd}>
            {t("library.add")}
          </Button>
        </div>
        <FolderPath />
        <FolderTiles {...act} />
        <Show
          when={papers().length > 0}
          fallback={
            <EmptyState icon="library" text={filter().query || filter().tag ? t("library.no_match") : filter().collection ? t("library.empty_folder") : collections().length > 0 && filter().unfiled ? t("library.all_filed") : t("library.empty")} />
          }
        >
          <Show
            when={view() === "covers"}
            fallback={
              <ul class="paper-list">
                <For each={listed()}>
                  {(p) => (
                    <li class="paper-item" classList={{ selected: selected().has(p.id) }} data-paper={p.id} tabIndex={-1} onKeyDown={(e) => keys(e, p)} onPointerDown={(e) => onPress(e, p)}>
                      <Check paper={p} />
                      <Show
                        when={renaming() === p.id}
                        fallback={
                          <button type="button" class="paper-open" onClick={(e) => click(e, p)}>
                            <span class="paper-title">{p.title ?? p.original_name ?? t("library.untitled")}</span>
                            <Show when={p.air_gapped}>
                              <span class="offline-mark" title={t("library.offline")} aria-label={t("library.offline")}>
                                <Icon name="cloud-off" size={13} />
                              </span>
                            </Show>
                            <span class="muted">
                              {(p.authors ?? []).slice(0, 4).join(", ")}
                              {p.pages ? ` · ${t("library.pages", { n: p.pages })}` : ""}
                              {p.doi ? ` · ${p.doi}` : ""}
                            </span>
                          </button>
                        }
                      >
                        <RenameField paper={p} onDone={() => setRenaming(null)} onError={props.onError} />
                      </Show>
                      <BrainMark paper={p} onOpen={setSummaryOf} />
                      <div class="paper-meta">
                        <Show
                          when={editingTags() === p.id}
                          fallback={
                            <button type="button" class="tags-line" onClick={() => setEditingTags(p.id)} title={t("library.edit_tags")}>
                              <For each={p.tags ?? []}>{(tg) => <span class="tag small">{tg}</span>}</For>
                              <span class="muted small">{(p.tags ?? []).length ? "" : t("library.add_tags")}</span>
                            </button>
                          }
                        >
                          <input
                            class="ep-input"
                            value={(p.tags ?? []).join(", ")}
                            placeholder={t("library.edit_tags")}
                            ref={(el) => queueMicrotask(() => el.focus())}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") {
                                const v = e.currentTarget.value;
                                setEditingTags(null);
                                safe(() => setPaperTags(p.id, v));
                              }
                              if (e.key === "Escape") setEditingTags(null);
                            }}
                            onBlur={() => setEditingTags(null)}
                          />
                        </Show>
                        <IconButton icon="ellipsis" size="sm" class="row-action" label={t("library.paper_menu")} onClick={(e) => menu(e.currentTarget.getBoundingClientRect(), p)} />
                      </div>
                      <Show when={attachmentsOf(p.id).length > 0}>
                        <ul class="paper-files" aria-label={t("supplement.files")}>
                          <For each={attachmentsOf(p.id)}>
                            {(a) => (
                              <li>
                                <button type="button" class="paper-file" aria-label={t("supplement.open", { name: a.name })} onClick={() => supplements.open(a, null)}>
                                  <Icon name={a.kind === "pdf" ? "file-text" : "table"} size={13} />
                                  {a.name}
                                </button>
                                <IconButton icon="x" size="sm" class="row-action" label={t("supplement.detach")} onClick={() => void detach(p.id, a.file).catch(props.onError)} />
                              </li>
                            )}
                          </For>
                        </ul>
                      </Show>
                    </li>
                  )}
                </For>
              </ul>
            }
          >
            <ul class="paper-covers">
              <For each={listed()}>
                {(p) => (
                  <li class="paper-cover" classList={{ selected: selected().has(p.id) }} data-paper={p.id} tabIndex={-1} onKeyDown={(e) => keys(e, p)} onPointerDown={(e) => onPress(e, p)}>
                    <Check paper={p} />
                    <button type="button" class="cover-open" onClick={(e) => click(e, p)} aria-label={p.title ?? p.original_name}>
                      <Cover paper={p} />
                    </button>
                    <BrainMark paper={p} onOpen={setSummaryOf} />
                    <div class="cover-text">
                      <Show
                        when={renaming() === p.id}
                        fallback={
                          <span class="cover-title" title={p.title ?? p.original_name}>
                            {p.title ?? p.original_name ?? t("library.untitled")}
                          </span>
                        }
                      >
                        <RenameField paper={p} onDone={() => setRenaming(null)} onError={props.onError} />
                      </Show>
                      <span class="muted small cover-authors">{(p.authors ?? []).slice(0, 3).join(", ") || (p.pages ? t("library.pages", { n: p.pages }) : "")}</span>
                    </div>
                    <IconButton icon="ellipsis" size="sm" class="cover-menu" label={t("library.paper_menu")} onClick={(e) => menu(e.currentTarget.getBoundingClientRect(), p)} />
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </Show>
      </section>
      <Show when={drag()}>
        {(d) => (
          <div class="drag-ghost" aria-hidden="true" style={{ left: `${d().x + 12}px`, top: `${d().y + 12}px` }}>
            {d().ids.length === 1 ? titleOf(papers().find((p) => p.id === d().ids[0])) : t("library.selected", { n: d().ids.length })}
          </div>
        )}
      </Show>
      <Show when={namingFor()}>
        <Prompt message={t("library.new_folder")} placeholder={t("library.folder_name")} action={t("library.make_and_move")} onAnswer={(name) => (name ? intoNew(name) : setNamingFor(null))} />
      </Show>
      <Show when={zoteroOpen()}>
        <ZoteroSheet onClose={() => setZoteroOpen(false)} onImported={() => void refresh().catch(props.onError)} />
      </Show>
      <Show when={projectOf()} keyed>
        {(ids) => <ProjectSheet papers={ids} onClose={() => setProjectOf(null)} onError={props.onError} />}
      </Show>
      <Show when={matrixOf()} keyed>
        {(ps) => <MatrixSheet papers={ps} onClose={() => setMatrixOf(null)} onOpenAt={props.onOpenAt} onError={props.onError} />}
      </Show>
      <Show when={citeOf()} keyed>
        {(p) => <CiteSheet title={titleOf(p)} sources={[{ paper: p.id }]} onClose={() => setCiteOf(null)} />}
      </Show>
      <Show when={summaryOf()} keyed>
        {(p) => (
          <SummarySheet
            paper={p}
            onClose={() => setSummaryOf(null)}
            onError={props.onError}
            onOpenAt={(page, y) => props.onOpenAt(p, page, y)}
            onAsk={(q) => {
              setSummaryOf(null);
              setAskOpen(true);
              void ask(q);
            }}
          />
        )}
      </Show>
      <Show when={sorting()}>{(list) => <SortSheet papers={list()} parent={filter().collection} onApply={applySorting} onClose={() => setSorting(null)} />}</Show>
    </div>
  );
}

/** Rename in place: Enter saves, Escape cancels (design language §17.10). */
function RenameField(props: { paper: Paper; onDone: () => void; onError: (e: unknown) => void }): JSX.Element {
  let done = false;
  const save = (v: string): void => {
    if (done) return;
    done = true;
    props.onDone();
    if (v.trim() && v.trim() !== (props.paper.title ?? props.paper.original_name)) void renamePaper(props.paper.id, v).catch(props.onError);
  };
  return (
    <input
      class="ep-input rename-field"
      aria-label={t("library.rename")}
      value={props.paper.title ?? props.paper.original_name ?? ""}
      ref={(el) =>
        queueMicrotask(() => {
          el.focus();
          el.select();
        })
      }
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") save(e.currentTarget.value);
        if (e.key === "Escape") {
          done = true;
          props.onDone();
        }
      }}
      onBlur={(e) => save(e.currentTarget.value)}
    />
  );
}

/** The first page as a cover, drawn when it comes into view. */
function Cover(props: { paper: Paper }): JSX.Element {
  let box!: HTMLSpanElement;
  const [url, setUrl] = createSignal<string | null>(null);
  onMount(() => {
    const io = new IntersectionObserver(
      (entries) => {
        if (!entries.some((x) => x.isIntersecting)) return;
        io.disconnect();
        void bus("document.render", { file: props.paper.file, page: 1, width_px: Math.round(220 * (window.devicePixelRatio || 1)), background: true })
          .then((r) => setUrl(renderUrl(r.image.hash)))
          .catch(() => {});
      },
      { rootMargin: "300px" },
    );
    io.observe(box);
    onCleanup(() => io.disconnect());
  });
  return (
    <span class="cover-page" ref={box}>
      <Show when={url()} fallback={<span class="cover-wait" />}>
        {(u) => <img src={u()} alt="" draggable={false} />}
      </Show>
    </span>
  );
}
