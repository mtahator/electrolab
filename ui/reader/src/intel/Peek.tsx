// The popover that shows a figure, table, equation, region or reference in place (P1.M4.LNK.3,
// OBJ.5, EQ.3, TAB.2; the citation card of P1.M6.UI.4). One at a time; Esc or a click elsewhere closes it; "Go to" moves the view
// and Back returns to the sentence.

import type { BlobRef, DocObject, Reference, RegionHit } from "@electropaper/bindings";
import { Button, Card, IconButton, type IconName, Skeleton, showToast, t } from "@electropaper/kit";
import { For, type JSX, Show, createResource, createSignal, onCleanup, onMount } from "solid-js";

import { canExplain, explain } from "../assistant/explain";
import { bus, openExternal, renderUrl } from "../host";
import { quoteToNotes } from "../notes/state";
import { type Entry, byline, openPaper, referencesOf } from "../references/state";
import { WorkView } from "../references/WorkView";
import { copyImage, kindOf, nameOf } from "./objects";
import { hoverLeave, hoverStay, type Peek, peek, setPeek, setSettingsOpen, setTableOpen, tableOpen } from "./state";
import { TableView } from "./TableView";
import { TermPeek } from "./TermPeek";

const W = 420;

const KIND: Record<string, { icon: IconName; label: () => string }> = {
  figure: { icon: "image", label: () => t("intel.figure") },
  table: { icon: "table", label: () => t("intel.table") },
  equation: { icon: "sigma", label: () => t("intel.equation") },
  heading: { icon: "list-tree", label: () => t("intel.section") },
  caption: { icon: "image", label: () => t("intel.figure") },
};

function place(at: DOMRect, h = 360): JSX.CSSProperties {
  const left = Math.max(8, Math.min(window.innerWidth - W - 8, at.left + at.width / 2 - W / 2));
  const below = at.bottom + 8;
  const top = below + h > window.innerHeight - 30 ? Math.max(8, at.top - h - 8) : below;
  return { left: `${left}px`, top: `${top}px`, width: `${W}px` };
}

const refsCache = new Map<string, Promise<Reference[]>>();
function plainReferences(file: BlobRef): Promise<Reference[]> {
  let p = refsCache.get(file.hash);
  if (!p) {
    p = bus("document.references", { file }).catch(() => []);
    refsCache.set(file.hash, p);
  }
  return p;
}

export function PeekHost(props: { paper: string; goTo: (page: number, y: number) => void }): JSX.Element {
  let box: HTMLDivElement | undefined;
  onMount(() => {
    const down = (e: PointerEvent): void => {
      if (tableOpen()) return;
      if (peek() && box && !box.contains(e.target as Node) && !(e.target as HTMLElement).closest(".mention")) setPeek(null);
    };
    const key = (e: KeyboardEvent): void => {
      if (e.key === "Escape" && peek() && !tableOpen()) {
        e.stopPropagation();
        setPeek(null);
      }
    };
    // Scrolling or zooming the page closes a hover popover (design language §17.7).
    const moved = (e: Event): void => {
      const p = peek();
      if (!p?.hover) return;
      if (e.type === "wheel" || (e.target instanceof HTMLElement && e.target.classList.contains("scroller"))) setPeek(null);
    };
    window.addEventListener("pointerdown", down, true);
    window.addEventListener("keydown", key, true);
    window.addEventListener("scroll", moved, true);
    window.addEventListener("wheel", moved, { capture: true, passive: true });
    onCleanup(() => {
      window.removeEventListener("pointerdown", down, true);
      window.removeEventListener("keydown", key, true);
      window.removeEventListener("scroll", moved, true);
      window.removeEventListener("wheel", moved, true);
    });
  });
  return (
    <>
    <Show when={tableOpen()} keyed>
      {(o) => <TableView file={o.file} object={o.object} ask={o.ask} onClose={() => setTableOpen(null)} />}
    </Show>
    <Show when={peek()} keyed>
      {(p) => (
        <div class="peek" ref={box} style={place(p.at)} onPointerEnter={hoverStay} onPointerLeave={() => p.hover && hoverLeave()}>
          {p.kind === "citation" ? (
            <CitationPeek p={p} paper={props.paper} goTo={props.goTo} />
          ) : p.kind === "term" ? (
            <TermPeek paper={p.paper} term={p.term} goTo={props.goTo} />
          ) : p.kind === "loading" ? (
            <Card title={p.title} icon="image" onClose={() => setPeek(null)} closeLabel={t("common.close")}>
              <Skeleton lines={4} />
            </Card>
          ) : (
            <RegionPeek p={p} paper={props.paper} goTo={props.goTo} />
          )}
        </div>
      )}
    </Show>
    </>
  );
}

function CitationPeek(props: { p: Extract<Peek, { kind: "citation" }>; paper: string; goTo: (page: number, y: number) => void }): JSX.Element {
  // What the Knowledge engine knows of each entry (UI.4); the reference list of the file when it
  // cannot say (no library open).
  const [refs] = createResource(() => referencesOf(props.paper));
  const [plain] = createResource(() => plainReferences(props.p.file));
  const entries = (): Entry[] => (refs() ?? []).filter((r) => props.p.marker.entries.includes(r.index));
  const [picked, setPicked] = createSignal<number | null>(null);
  const goTo = (page: number, y: number): void => (setPeek(null), props.goTo(page, y));
  const open = (id: string): void => (setPeek(null), openPaper(id));
  return (
    <Card title={props.p.marker.text} icon="quote" onClose={() => setPeek(null)} closeLabel={t("common.close")}>
      <Show when={refs() && plain()} fallback={<Skeleton lines={3} />}>
        <Show
          when={entries().length > 0}
          fallback={
            <ul class="peek-refs">
              <For each={(plain() ?? []).filter((r) => props.p.marker.entries.includes(r.index))}>
                {(r) => (
                  <li>
                    <p>{r.text}</p>
                    <Button variant="quiet" icon="arrow-right" onClick={() => goTo(r.page, Math.max(0, r.rect.y0 - 40))}>
                      {t("intel.go_to")}
                    </Button>
                  </li>
                )}
              </For>
            </ul>
          }
        >
          <Show
            when={entries().length === 1 || picked() !== null}
            fallback={
              <ul class="peek-refs ref-choices">
                <For each={entries()}>
                  {(r) => (
                    <li>
                      <button type="button" class="work-row" onClick={() => setPicked(r.index)}>
                        <span class="work-row-title">
                          <Show when={r.label}>{(l) => <span class="muted">[{l()}] </span>}</Show>
                          {r.work?.title ?? r.text}
                        </span>
                        <Show when={r.work}>{(w) => <span class="muted small">{byline(w())}</span>}</Show>
                      </button>
                    </li>
                  )}
                </For>
              </ul>
            }
          >
            <Show when={entries().find((r) => r.index === (picked() ?? entries()[0]?.index))} keyed>
              {(r) => (
                <>
                  <Show when={entries().length > 1}>
                    <button type="button" class="link-button small" onClick={() => setPicked(null)}>
                      {t("refs.back_to_list", { n: entries().length })}
                    </button>
                  </Show>
                  <WorkView paper={props.paper} entry={r} eager onOpenPaper={open} onGoTo={goTo} />
                </>
              )}
            </Show>
          </Show>
        </Show>
      </Show>
    </Card>
  );
}

function RegionPeek(props: { p: Exclude<Peek, { kind: "citation" } | { kind: "loading" } | { kind: "term" }>; paper: string; goTo: (page: number, y: number) => void }): JSX.Element {
  let image: HTMLImageElement | undefined;
  const request = (): { page: number; rect?: unknown; point?: unknown } => {
    const p = props.p;
    if (p.kind === "object") return { page: p.object.rect.page, rect: p.object.rect };
    const r = p.rect;
    return r.x1 - r.x0 < 1 && r.y1 - r.y0 < 1 ? { page: p.page, point: { x: r.x0, y: r.y0 } } : { page: p.page, rect: { page: p.page, ...r } };
  };
  const [hit] = createResource(async (): Promise<RegionHit | { error: string }> => {
    try {
      const q = request();
      return await bus("document.region", { file: props.p.file, page: q.page, ...(q.rect ? { rect: q.rect as RegionHit["rect"] } : {}), ...(q.point ? { point: q.point as { x: number; y: number } } : {}), width_px: 840 });
    } catch (e) {
      return { error: String((e as Error).message ?? e) };
    }
  });
  const object = (): DocObject | null | undefined => {
    const h = hit();
    return h && "rect" in h ? h.object : props.p.kind === "object" ? props.p.object : null;
  };
  const kind = (): { icon: IconName; label: () => string } => KIND[object()?.kind ?? ""] ?? { icon: "square", label: () => t("intel.region") };
  const [eq] = createResource(
    () => (object()?.kind === "equation" ? object() : null),
    (o) => bus("document.equation", { file: props.p.file, object: { page: o.rect.page, id: o.id } }).catch(() => null),
  );
  const title = (): string => {
    const o = object();
    return o ? nameOf(o) : kind().label();
  };
  // Explain what is shown: the object, or the region that was picked.
  const explainIt = (h: RegionHit): void => {
    const o = object();
    const at = props.p.kind === "object" ? props.p.at : (image?.getBoundingClientRect() ?? props.p.at);
    setPeek(null);
    void explain({
      paper: props.paper,
      file: props.p.file,
      page: h.rect.page,
      y: h.rect.y0,
      at,
      title: title(),
      kind: o ? kindOf(o) : "here",
      ...(o ? { object: o.id } : { rect: h.rect }),
    });
  };
  return (
    <Card
      title={title()}
      icon={kind().icon}
      meta={object() ? `${t("viewer.page_box")} ${object()?.rect.page}` : ""}
      onClose={() => setPeek(null)}
      closeLabel={t("common.close")}
      footer={
        <Show when={hit() && "rect" in (hit() as object) ? (hit() as RegionHit) : null}>
          {(h) => (
            <>
              <Show when={props.p.kind === "object"}>
                <Button variant="quiet" icon="arrow-right" onClick={() => (setPeek(null), props.goTo(h().rect.page, Math.max(0, h().rect.y0 - 40)))}>
                  {t("intel.go_to")}
                </Button>
              </Show>
              <span class="ep-spacer" />
              <Show when={canExplain()}>
                <IconButton icon="sparkles" size="sm" label={t("explain.action")} onClick={() => explainIt(h())} />
              </Show>
              <Show when={object()?.kind === "table" ? object() : null}>
                {(o) => <IconButton icon="table" size="sm" label={t("intel.open_table")} onClick={() => setTableOpen({ file: props.p.file, object: o(), ask: false })} />}
              </Show>
              <Show when={object()?.kind === "equation"}>
                <IconButton
                  icon="sigma"
                  size="sm"
                  label={eq()?.latex ? t("intel.copy_latex") : (eq()?.note ?? t("intel.copy_latex"))}
                  disabled={!eq()?.latex}
                  onClick={() => void navigator.clipboard.writeText(eq()?.latex ?? "").then(() => showToast(t("intel.copied_latex")))}
                />
              </Show>
              <IconButton icon="copy" size="sm" label={t("intel.copy_text")} disabled={!h().text} onClick={() => void navigator.clipboard.writeText(h().text).then(() => showToast(t("intel.copied_text")))} />
              <IconButton icon="image" size="sm" label={t("intel.copy_image")} onClick={() => void copyImage(h().image.hash).catch(() => showToast(t("intel.copy_failed")))} />
              <IconButton
                icon="notebook-pen"
                size="sm"
                label={t("notes.add_to_notes")}
                onClick={() => {
                  setPeek(null);
                  void quoteToNotes(props.paper, { text: object()?.text ?? h().text, page: h().rect.page, y: h().rect.y0 });
                }}
              />
            </>
          )}
        </Show>
      }
    >
      <Show when={hit()} fallback={<Skeleton lines={5} />}>
        {(h) => (
          <Show when={"rect" in h() ? (h() as RegionHit) : null} fallback={<p class="muted">{t("intel.nothing_here")}</p>}>
            {(r) => (
              <>
                <img class="peek-image" ref={image} src={renderUrl(r().image.hash)} alt={title()} />
                <Show when={object()?.kind === "equation"}>
                  <Show
                    when={!eq.loading}
                    fallback={<p class="muted small">{t("intel.reading_formula")}</p>}
                  >
                    <Show
                      when={eq()?.latex}
                      fallback={
                        <button type="button" class="link-button small" onClick={() => (setPeek(null), setSettingsOpen(true))}>
                          {t("intel.latex_offer")}
                        </button>
                      }
                    >
                      {(l) => (
                        <pre class="latex" aria-label={t("intel.latex")}>
                          {l()}
                        </pre>
                      )}
                    </Show>
                  </Show>
                </Show>
                <Show when={object()?.text && object()?.kind !== "equation"}>
                  <p class="peek-caption">{object()?.text}</p>
                </Show>
              </>
            )}
          </Show>
        )}
      </Show>
    </Card>
  );
}
