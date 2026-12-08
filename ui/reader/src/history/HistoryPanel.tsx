// History of a paper (P1.M6.PRV.2, design §17.17): what AI said about it — questions, answers,
// explanations — and how its annotations changed, newest first, each with its model, prompts and
// the places it stands on. The person corrects an entry (kept beside the original) or deletes it.

import type { Paper, Provenance, ProvenanceKind } from "@electropaper/bindings";
import { Button, IconButton, Skeleton, t } from "@electropaper/kit";
import { For, type JSX, Show, createResource, createSignal } from "solid-js";

import { BusError } from "@electropaper/bindings";

import { bus } from "../host";

/** An entry with every list and number filled in (the bindings leave defaults optional). */
type Entry = Omit<Provenance, "assets" | "sources"> & { assets: string[]; sources: { paper?: string | null; page: number; quote: string }[] };
const whole = (e: Provenance): Entry => ({
  ...e,
  assets: e.assets ?? [],
  sources: (e.sources ?? []).map((s) => ({ ...s, page: s.page ?? 0 })),
});

const KINDS: ProvenanceKind[] = ["question", "answer", "explanation", "summary", "annotation"];

/** Delete entries: the policy asks first, the person confirms. */
async function forget(ids: string[], confirm: (message: string, detail: string) => Promise<boolean>): Promise<boolean> {
  const message = ids.length === 1 ? t("history.forget_one") : t("history.forget_n", { n: ids.length });
  try {
    await bus("knowledge.forget", { ids });
    return true;
  } catch (e) {
    if (!(e instanceof BusError) || e.error.code !== "needs_approval") throw e;
    if (!(await confirm(message, t("history.forget_detail")))) return false;
    await bus("knowledge.forget", { ids }, { approved: [e.error.rule] });
    return true;
  }
}

const when = (ms: number): string =>
  new Date(ms).toLocaleString([], { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

export function HistoryPanel(props: {
  paper: Paper;
  onGoTo: (page: number, y: number | null) => void;
  confirm: (message: string, detail: string) => Promise<boolean>;
}): JSX.Element {
  const [version, setVersion] = createSignal(0);
  const [only, setOnly] = createSignal<ProvenanceKind | null>(null);
  const [editing, setEditing] = createSignal<string | null>(null);
  const [draft, setDraft] = createSignal("");
  const [failure, setFailure] = createSignal<string | null>(null);
  const [entries] = createResource(
    () => [props.paper.id, version()] as const,
    ([paper]) => bus("knowledge.history", { paper, limit: 500 })
      .then((l) => l.map(whole))
      .catch((): Entry[] => []),
  );
  const shown = (): Entry[] => (entries() ?? []).filter((e) => !only() || e.kind === only());
  const reload = (): void => void setVersion((v) => v + 1);
  const save = async (e: Provenance): Promise<void> => {
    try {
      await bus("knowledge.edit_memory", { id: e.id, text: draft() });
      setEditing(null);
      reload();
    } catch (x) {
      setFailure((x as Error).message ?? String(x));
    }
  };
  const remove = async (ids: string[]): Promise<void> => {
    try {
      if (await forget(ids, props.confirm)) reload();
    } catch (x) {
      setFailure((x as Error).message ?? String(x));
    }
  };

  return (
    <div class="history-panel">
      <div class="history-head">
        <p class="muted small">{(entries()?.length ?? 0) === 1 ? t("history.count_one") : t("history.count", { n: entries()?.length ?? 0 })}</p>
        <Show when={shown().length > 0}>
          <Button variant="quiet" icon="trash" onClick={() => void remove(shown().map((e) => e.id))}>
            {only() ? t("history.forget_shown") : t("history.forget_all")}
          </Button>
        </Show>
      </div>
      <div class="history-kinds" role="group" aria-label={t("history.kinds")}>
        <button type="button" class="chip" aria-pressed={only() === null} onClick={() => setOnly(null)}>
          {t("history.all")}
        </button>
        <For each={KINDS.filter((k) => (entries() ?? []).some((e) => e.kind === k))}>
          {(k) => (
            <button type="button" class="chip" aria-pressed={only() === k} onClick={() => setOnly(only() === k ? null : k)}>
              {t(`history.kind.${k}`)}
            </button>
          )}
        </For>
      </div>
      <Show when={failure()}>{(f) => <p class="error small">{f()}</p>}</Show>
      <Show when={!entries.loading} fallback={<Skeleton lines={4} />}>
        <Show when={shown().length > 0} fallback={<p class="muted">{t("history.none")}</p>}>
          <ul class="history-list">
            <For each={shown()}>
              {(e) => (
                <li class="history-entry" data-kind={e.kind}>
                  <div class="history-row">
                    <span class="history-kind">{t(`history.kind.${e.kind}`)}</span>
                    <span class="muted small">{when(e.at_ms)}</span>
                    <span class="history-actions">
                      <Show when={e.kind !== "annotation"}>
                        <IconButton icon="pencil" size="sm" label={t("history.correct")} onClick={() => (setDraft(e.edited ?? e.text), setEditing(e.id))} />
                      </Show>
                      <IconButton icon="trash" size="sm" label={t("history.delete")} onClick={() => void remove([e.id])} />
                    </span>
                  </div>
                  <Show
                    when={editing() === e.id}
                    fallback={
                      <>
                        <Show when={e.edited}>
                          {(x) => (
                            <p class="history-text">
                              <span class="history-edited">{t("history.your_correction")}</span> {x()}
                            </p>
                          )}
                        </Show>
                        <p class="history-text" classList={{ "history-original": !!e.edited }}>
                          {e.text}
                        </p>
                      </>
                    }
                  >
                    <textarea class="history-edit" aria-label={t("history.correct")} value={draft()} onInput={(x) => setDraft(x.currentTarget.value)} rows={3} />
                    <div class="row">
                      <Button variant="primary" onClick={() => void save(e)}>
                        {t("common.save")}
                      </Button>
                      <Button variant="quiet" onClick={() => setEditing(null)}>
                        {t("common.cancel")}
                      </Button>
                    </div>
                  </Show>
                  <Show when={e.sources.length > 0}>
                    <div class="history-sources">
                      <For each={e.sources.slice(0, 6)}>
                        {(s) => (
                          <Show when={s.page > 0 && (!s.paper || s.paper === props.paper.id)} fallback={<span class="muted small">{s.quote.slice(0, 60)}</span>}>
                            <button type="button" class="loc-chip" data-tip={s.quote} onClick={() => props.onGoTo(s.page, null)}>
                              {t("terms.page", { page: s.page })}
                            </button>
                          </Show>
                        )}
                      </For>
                    </div>
                  </Show>
                  <Show when={e.model || e.assets.length > 0}>
                    <p class="muted small history-meta">
                      {[e.model ? t("history.model", { model: e.model }) : "", e.assets.join(", ")].filter(Boolean).join(" · ")}
                    </p>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Show>
    </div>
  );
}
