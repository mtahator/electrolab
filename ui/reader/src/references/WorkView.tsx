// One cited work (P1.M6.UI.4, design §17.15): what is known of it — offline from the entry, enriched
// when scholarly sources may be asked — its links, and what can be done with it.

import { Button, IconButton, showToast, t } from "@electropaper/kit";
import { For, type JSX, Show, createSignal, onMount } from "solid-js";

import { openExternal } from "../host";
import { type Entry, type Work, byline, citation, citing, fetchCopy, network, related, resolve, setNetwork } from "./state";

export interface WorkViewProps {
  /** The citing paper. */
  paper: string;
  entry: Entry;
  onOpenPaper: (id: string) => void;
  onGoTo?: (page: number, y: number) => void;
  /** Look it up at once when allowed (the card); the panel waits for a click. */
  eager?: boolean;
}

type Shown = { kind: "citing" | "related"; works: Work[] } | null;

export function WorkView(props: WorkViewProps): JSX.Element {
  const [work, setWork] = createSignal<Work | null>(props.entry.work ?? null);
  const [looking, setLooking] = createSignal(false);
  const [failure, setFailure] = createSignal<string | null>(null);
  const [list, setList] = createSignal<Shown>(null);
  const [listing, setListing] = createSignal<"citing" | "related" | null>(null);
  const [fetching, setFetching] = createSignal(false);
  const [more, setMore] = createSignal(false);

  const lookUp = async (): Promise<void> => {
    setLooking(true);
    setFailure(null);
    try {
      setWork(await resolve(props.paper, props.entry.index));
    } catch (e) {
      setFailure((e as Error).message ?? String(e));
    } finally {
      setLooking(false);
    }
  };
  onMount(() => {
    if (props.eager && network().allowed && !props.entry.resolved) void lookUp();
  });
  const resolved = (): boolean => props.entry.resolved || (work()?.sources ?? []).some((s) => s !== "entry");

  const show = async (kind: "citing" | "related"): Promise<void> => {
    const w = work();
    if (!w) return;
    if (list()?.kind === kind) return void setList(null);
    setListing(kind);
    setFailure(null);
    try {
      setList({ kind, works: await (kind === "citing" ? citing(w) : related(w)) });
    } catch (e) {
      setFailure((e as Error).message ?? String(e));
    } finally {
      setListing(null);
    }
  };

  const open = async (): Promise<void> => {
    if (props.entry.in_library) return props.onOpenPaper(props.entry.in_library);
    const w = work();
    if (!w) return;
    setFetching(true);
    setFailure(null);
    try {
      props.onOpenPaper(await fetchCopy(w));
    } catch (e) {
      setFailure((e as Error).message ?? String(e));
    } finally {
      setFetching(false);
    }
  };
  const canOpen = (): boolean => !!props.entry.in_library || (!!work()?.open_access && !!work()?.links.pdf && network().allowed);

  return (
    <div class="work">
      <Show when={work()} fallback={<p>{props.entry.text}</p>}>
        {(w) => (
          <>
            <p class="work-title">{w().title}</p>
            <Show when={byline(w())}>{(b) => <p class="muted small">{b()}</p>}</Show>
            <Show when={w().abstract}>
              {(a) => (
                <p class={more() ? "work-abstract" : "work-abstract clamped"} onClick={() => setMore(!more())}>
                  {a()}
                </p>
              )}
            </Show>
            <Show when={!resolved()}>
              <p class="muted small work-entry">{props.entry.text}</p>
            </Show>
          </>
        )}
      </Show>
      <div class="work-links row">
        <Show when={props.onGoTo}>
          {(go) => (
            <Button variant="quiet" icon="arrow-right" onClick={() => go()(props.entry.page, Math.max(0, props.entry.rect.y0 - 40))}>
              {t("intel.go_to")}
            </Button>
          )}
        </Show>
        <Show when={work()?.links.doi}>{(d) => <Button variant="quiet" icon="external-link" onClick={() => void openExternal(d())}>DOI</Button>}</Show>
        <Show when={!work()?.links.doi && work()?.links.page}>{(u) => <Button variant="quiet" icon="external-link" onClick={() => void openExternal(u())}>{t("refs.source_page")}</Button>}</Show>
        <Show when={work()?.open_access && work()?.links.pdf}>
          <span class="chip ok" data-tip={t("refs.free_copy_tip")}>
            {t("refs.free_copy")}
          </span>
        </Show>
      </div>
      <div class="work-actions row">
        <Button icon={props.entry.in_library ? "book-open" : "file-down"} disabled={!canOpen() || fetching()} onClick={() => void open()} data-tip={props.entry.in_library ? t("refs.open_tip") : t("refs.add_tip")}>
          {fetching() ? t("refs.adding") : props.entry.in_library ? t("refs.open") : t("refs.add")}
        </Button>
        <IconButton icon="quote" size="sm" label={t("refs.cite")} disabled={!work()} onClick={() => void navigator.clipboard.writeText(citation(work() as Work)).then(() => showToast(t("refs.cited")))} />
        <IconButton icon="arrow-up-right" size="sm" label={t("refs.citing")} pressed={list()?.kind === "citing"} disabled={!network().allowed || !resolved()} onClick={() => void show("citing")} />
        <IconButton icon="network" size="sm" label={t("refs.related")} pressed={list()?.kind === "related"} disabled={!network().allowed || !resolved()} onClick={() => void show("related")} />
        <span class="ep-spacer" />
        <Show when={looking() || listing()}>
          <span class="spinner" aria-hidden="true" />
        </Show>
      </div>
      <Show when={!resolved() && !looking()}>
        <Show
          when={network().allowed}
          fallback={
            <p class="muted small">
              {t("refs.offline")}{" "}
              <button type="button" class="link-button" onClick={() => void setNetwork({ ...network(), allowed: true }).then(lookUp)} data-tip={t("refs.allow_tip")}>
                {t("refs.allow")}
              </button>
            </p>
          }
        >
          <button type="button" class="link-button small" onClick={() => void lookUp()}>
            {t("refs.look_up")}
          </button>
        </Show>
      </Show>
      <Show when={failure()}>{(f) => <p class="error small">{t("refs.failed", { reason: f() })}</p>}</Show>
      <Show when={list()}>
        {(l) => (
          <div class="work-list">
            <p class="muted small">{l().kind === "citing" ? t("refs.citing_title", { n: l().works.length }) : t("refs.related_title", { n: l().works.length })}</p>
            <ul>
              <For each={l().works} fallback={<li class="muted small">{t("refs.none")}</li>}>
                {(x) => (
                  <li>
                    <button type="button" class="work-row" onClick={() => void openExternal(x.links.page ?? x.links.doi ?? x.links.pdf ?? "")} disabled={!(x.links.page ?? x.links.doi ?? x.links.pdf)}>
                      <span class="work-row-title">{x.title}</span>
                      <span class="muted small">{byline(x)}</span>
                    </button>
                  </li>
                )}
              </For>
            </ul>
          </div>
        )}
      </Show>
    </div>
  );
}
