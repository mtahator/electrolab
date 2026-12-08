// References panel (P1.M6.UI.5–6, design §17.15): the paper's reference list with what is known
// of each; one click opens a cited paper that is in the library (or adds its free copy when the
// network is allowed); papers citing this one and related papers.

import type { Paper } from "@electropaper/bindings";
import { Button, Icon, t } from "@electropaper/kit";
import { For, type JSX, Show, createResource, createSignal } from "solid-js";

import { openExternal } from "../host";
import { type Entry, type Work, byline, citing, fetchCopy, network, openPaper, referencesOf, related, resolve, search, setNetwork } from "./state";
import { WorkView } from "./WorkView";

/** The open paper as sources know it: found by DOI or by its exact title. */
async function thisWork(p: Paper): Promise<Work | null> {
  const title = p.title ?? "";
  if (!p.doi && title.split(/\s+/).length < 3) return null;
  const found = await search(p.doi ?? title).catch(() => [] as Work[]);
  const norm = (s: string): string => s.toLowerCase().replace(/[^a-z0-9]+/g, " ").trim();
  return found.find((w) => (p.doi && w.ids.doi === p.doi.toLowerCase()) || norm(w.title) === norm(title)) ?? null;
}

export function ReferencesPanel(props: { paper: Paper; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  const [version, setVersion] = createSignal(0);
  const [refs] = createResource(
    () => [props.paper.id, version()] as const,
    ([id]) => referencesOf(id),
  );
  const [open, setOpen] = createSignal<number | null>(null);
  const [busy, setBusy] = createSignal<number | null>(null);
  const [failure, setFailure] = createSignal<string | null>(null);
  const [lookingAll, setLookingAll] = createSignal<{ done: number; of: number } | null>(null);
  const [others, setOthers] = createSignal<{ kind: "citing" | "related"; works: Work[] } | null>(null);
  const [othersBusy, setOthersBusy] = createSignal(false);

  const openOne = async (r: Entry): Promise<void> => {
    if (r.in_library) return openPaper(r.in_library);
    const w = r.work;
    if (w?.open_access && w.links.pdf && network().allowed) {
      setBusy(r.index);
      setFailure(null);
      try {
        openPaper(await fetchCopy(w));
        setVersion(version() + 1);
      } catch (e) {
        setFailure((e as Error).message ?? String(e));
      } finally {
        setBusy(null);
      }
      return;
    }
    setOpen(open() === r.index ? null : r.index);
  };

  const lookUpAll = async (): Promise<void> => {
    const list = (refs() ?? []).filter((r) => !r.resolved);
    setLookingAll({ done: 0, of: list.length });
    for (const [i, r] of list.entries()) {
      if (!lookingAll()) break;
      await resolve(props.paper.id, r.index).catch(() => null);
      setLookingAll({ done: i + 1, of: list.length });
    }
    setLookingAll(null);
    setVersion(version() + 1);
  };

  const showOthers = async (kind: "citing" | "related"): Promise<void> => {
    if (others()?.kind === kind) return void setOthers(null);
    setOthersBusy(true);
    setFailure(null);
    try {
      const w = await thisWork(props.paper);
      if (!w) {
        setOthers({ kind, works: [] });
        setFailure(t("refs.not_found_online"));
        return;
      }
      setOthers({ kind, works: await (kind === "citing" ? citing(w) : related(w)) });
    } catch (e) {
      setFailure((e as Error).message ?? String(e));
    } finally {
      setOthersBusy(false);
    }
  };

  return (
    <div class="refs-panel">
      <div class="refs-head row">
        <span class="muted small">{t("refs.count", { n: refs()?.length ?? 0 })}</span>
        <span class="grow" />
        <Show when={network().allowed} fallback={<Button variant="quiet" icon="cloud" onClick={() => void setNetwork({ allowed: true }).then(() => setVersion(version() + 1))} data-tip={t("refs.allow_tip")}>{t("refs.allow")}</Button>}>
          <Show when={lookingAll()} fallback={<Button variant="quiet" icon="cloud" disabled={!(refs() ?? []).some((r) => !r.resolved)} onClick={() => void lookUpAll()}>{t("refs.look_up_all")}</Button>}>
            {(l) => (
              <Button variant="quiet" icon="x" onClick={() => setLookingAll(null)}>
                {t("refs.looking_up", { done: l().done, of: l().of })}
              </Button>
            )}
          </Show>
        </Show>
      </div>
      <div class="refs-others row">
        <Button variant="quiet" icon="arrow-up-right" aria-pressed={others()?.kind === "citing"} disabled={!network().allowed} onClick={() => void showOthers("citing")}>
          {t("refs.citing_this")}
        </Button>
        <Button variant="quiet" icon="network" aria-pressed={others()?.kind === "related"} disabled={!network().allowed} onClick={() => void showOthers("related")}>
          {t("refs.related")}
        </Button>
        <Show when={othersBusy()}>
          <span class="spinner" aria-hidden="true" />
        </Show>
      </div>
      <Show when={failure()}>{(f) => <p class="error small">{t("refs.failed", { reason: f() })}</p>}</Show>
      <Show when={others()}>
        {(o) => (
          <ul class="refs-list refs-others-list">
            <For each={o().works} fallback={<li class="muted small">{t("refs.none")}</li>}>
              {(w) => (
                <li>
                  <button type="button" class="work-row" disabled={!(w.links.page ?? w.links.doi)} onClick={() => void openExternal(w.links.page ?? w.links.doi ?? "")}>
                    <span class="work-row-title">{w.title}</span>
                    <span class="muted small">{byline(w)}</span>
                  </button>
                </li>
              )}
            </For>
          </ul>
        )}
      </Show>
      <Show when={refs()} fallback={<span class="spinner" aria-hidden="true" />}>
        <ul class="refs-list">
          <For each={refs()} fallback={<li class="muted">{t("refs.no_list")}</li>}>
            {(r) => (
              <li classList={{ open: open() === r.index }}>
                <button type="button" class="work-row" aria-expanded={open() === r.index} onClick={() => void openOne(r)} data-tip={r.in_library ? t("refs.open_tip") : r.work?.open_access && network().allowed ? t("refs.add_tip") : undefined}>
                  <span class="work-row-title">
                    <Show when={r.label}>{(l) => <span class="muted">[{l()}] </span>}</Show>
                    {r.resolved ? r.work?.title : (r.work?.title ?? r.text)}
                  </span>
                  <span class="muted small">
                    <Show when={r.work}>{(w) => byline(w())}</Show>
                  </span>
                  <span class="refs-badges">
                    <Show when={r.in_library}>
                      <span class="chip ok">
                        <Icon name="book-open" size={12} /> {t("refs.in_library")}
                      </span>
                    </Show>
                    <Show when={!r.in_library && r.work?.open_access}>
                      <span class="chip">{t("refs.free_copy")}</span>
                    </Show>
                    <Show when={busy() === r.index}>
                      <span class="spinner" aria-hidden="true" />
                    </Show>
                  </span>
                </button>
                <Show when={open() === r.index}>
                  <WorkView paper={props.paper.id} entry={r} onOpenPaper={openPaper} onGoTo={(page, y) => props.onGoTo(page, y)} />
                </Show>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}
