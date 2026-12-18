// History of a paper (design history-2026-12-14; was design §17.17). Two parts:
// - Edits: the annotation history as steps, oldest first, like an image editor's History panel —
//   the state highlighted, undone steps dimmed. A click shows the step's annotation; *Back to
//   here* makes the step the state, and an edit after it starts a branch (nothing is lost, as in
//   git). Steps can be marked; a step where the line branches lists the other branches.
// - AI: what AI said about the paper, newest first. A click opens what it is about: a question or
//   answer its chat, an explanation or summary its page. An entry can be corrected; nothing is
//   deleted here.

import type { AnnotationHistory, AnnotationKind, HistoryStep, Paper, Provenance, ProvenanceKind } from "@electropaper/bindings";
import { Button, Icon, IconButton, type IconName, type MessageKey, Segmented, Skeleton, showToast, t } from "@electropaper/kit";
import { For, type JSX, Show, createResource, createSignal } from "solid-js";

import { find, goToStep, savedAt } from "../annotations/state";
import { openChat } from "../assistant/chat";
import { bus } from "../host";
import { goToPlace, openAssistant } from "../shell/frame";
import { type Row, branchesAt, rowsOf } from "./tree";

const when = (ms: number): string => new Date(ms).toLocaleString([], { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

const KIND_ICON: Record<AnnotationKind, IconName> = {
  highlight: "highlighter",
  underline: "underline",
  strike_out: "strikethrough",
  squiggly: "spline",
  note: "sticky-note",
  free_text: "type",
  ink: "pen-line",
  rectangle: "square",
  ellipse: "circle",
  line: "minus",
  arrow: "move-up-right",
};

/** *Highlight added*, *Note removed*, *3 changes*. */
function titleOf(s: HistoryStep): string {
  if (s.action === "several" || !s.kind) return t("history.step.several", { n: s.changes });
  const kind = t(`annot.kind.${s.kind}` as MessageKey);
  const many = s.changes > 1 ? ` (${s.changes})` : "";
  return t(`history.step.${s.action}` as MessageKey, { kind }) + many;
}

export function HistoryPanel(props: { paper: Paper; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  const [part, setPart] = createSignal<"edits" | "ai">("edits");
  return (
    <div class="history-panel">
      <div class="history-parts">
        <Segmented
          wide
          label={t("history.parts")}
          value={part()}
          onChange={setPart}
          options={[
            { value: "edits", label: t("history.edits") },
            { value: "ai", label: t("history.ai") },
          ]}
        />
      </div>
      <Show when={part() === "edits"} fallback={<AiLog paper={props.paper} onGoTo={props.onGoTo} />}>
        <Edits paper={props.paper} onGoTo={props.onGoTo} />
      </Show>
    </div>
  );
}

function Edits(props: { paper: Paper; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  // Read again after every edit, undo, redo or step (they all set `savedAt`).
  const [tree, { mutate }] = createResource(
    () => [props.paper.id, savedAt()] as const,
    ([paper]) => bus("document.annotations_history", { paper }).catch((): AnnotationHistory | null => null),
  );
  const [naming, setNaming] = createSignal<number | null>(null);
  const [draft, setDraft] = createSignal("");
  const [open, setOpen] = createSignal<number | null>(null);
  const rows = (): Row<HistoryStep>[] => {
    const h = tree();
    return h ? rowsOf({ head: h.head, redo: h.redo, steps: h.steps }) : [];
  };
  const markOf = (step: number): string | undefined => tree()?.marks.find((m) => m.step === step)?.name;

  /** Show what the step is about: its annotation (flashed), else its page. */
  const show = (s: HistoryStep | null): void => {
    if (!s?.page) return;
    const a = s.id ? find(props.paper.id, s.id) : undefined;
    if (a) goToPlace(props.paper.id, a.page, Math.min(a.rect.y0, a.rect.y1), a.id);
    else props.onGoTo(s.page, null);
  };
  const back = async (step: number): Promise<void> => {
    if (await goToStep(props.paper.id, step)) setOpen(null);
  };
  const mark = async (step: number): Promise<void> => {
    try {
      mutate(await bus("document.annotations_mark", { paper: props.paper.id, step, name: draft() }));
      setNaming(null);
    } catch (e) {
      showToast((e as Error).message ?? String(e));
    }
  };

  return (
    <Show when={tree.state !== "pending" || tree()} fallback={<Skeleton lines={4} />}>
      <Show when={(tree()?.marks.length ?? 0) > 0}>
        <h4 class="history-subhead">{t("history.marks")}</h4>
        <ul class="history-marks">
          <For each={tree()?.marks ?? []}>
            {(m) => (
              <li>
                <button type="button" class="history-mark" classList={{ current: m.step === tree()?.head }} onClick={() => void back(m.step)} data-tip={t("history.back_here")}>
                  <Icon name="bookmark" size={14} />
                  <span>{m.name}</span>
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Show when={rows().length > 1} fallback={<p class="muted">{t("history.no_edits")}</p>}>
        <ul class="history-steps" aria-label={t("history.edits")}>
          <For each={rows()}>
            {(r) => (
              <li class="history-step" data-state={r.state} aria-current={r.state === "current" ? "step" : undefined}>
                <div class="history-step-row">
                  <button type="button" class="history-step-main" onClick={() => show(r.of)} disabled={!r.of?.page}>
                    <Icon name={r.of?.kind ? KIND_ICON[r.of.kind] : "book-open"} size={16} />
                    <span class="history-step-text">
                      <span class="history-step-title">{r.of ? titleOf(r.of) : t("history.opened")}</span>
                      <Show when={r.of?.text}>
                        <span class="history-step-words muted small">{r.of?.text}</span>
                      </Show>
                      <Show when={r.of}>
                        {(s) => (
                          <span class="muted small">
                            {s().page ? `${t("terms.page", { page: s().page ?? 0 })} · ` : ""}
                            {when(s().at_ms)}
                          </span>
                        )}
                      </Show>
                      <Show when={markOf(r.step)}>
                        {(n) => (
                          <span class="history-step-mark small">
                            <Icon name="bookmark" size={12} /> {n()}
                          </span>
                        )}
                      </Show>
                    </span>
                  </button>
                  <span class="history-step-actions">
                    <Show when={r.state !== "current"}>
                      <IconButton icon="undo-2" size="sm" label={t("history.back_here")} onClick={() => void back(r.step)} />
                    </Show>
                    <IconButton icon="bookmark-plus" size="sm" label={t("history.mark")} onClick={() => (setDraft(markOf(r.step) ?? ""), setNaming(naming() === r.step ? null : r.step))} />
                  </span>
                </div>
                <Show when={naming() === r.step}>
                  <form
                    class="history-name row"
                    onSubmit={(e) => {
                      e.preventDefault();
                      void mark(r.step);
                    }}
                  >
                    <input class="ep-input" maxLength={80} aria-label={t("history.mark_name")} placeholder={t("history.mark_name")} value={draft()} onInput={(e) => setDraft(e.currentTarget.value)} />
                    <Button type="submit" variant="primary">
                      {draft().trim() ? t("common.save") : t("history.unmark")}
                    </Button>
                  </form>
                </Show>
                <Show when={r.branches > 0}>
                  <button type="button" class="history-branch-chip small" aria-expanded={open() === r.step} onClick={() => setOpen(open() === r.step ? null : r.step)}>
                    <Icon name="network" size={12} />
                    {r.branches === 1 ? t("history.branch_one") : t("history.branches", { n: r.branches })}
                  </button>
                  <Show when={open() === r.step}>
                    <ul class="history-branches">
                      <For each={(() => { const h = tree(); return h ? branchesAt({ head: h.head, redo: h.redo, steps: h.steps }, r.step) : []; })()}>
                        {(b) => (
                          <li>
                            <button type="button" class="history-branch" onClick={() => void back(b.tip)}>
                              <span>{titleOf(b.last)}</span>
                              <span class="muted small">
                                {b.steps === 1 ? t("history.steps_one") : t("history.steps", { n: b.steps })} · {when(b.last.at_ms)}
                              </span>
                            </button>
                          </li>
                        )}
                      </For>
                    </ul>
                  </Show>
                </Show>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </Show>
  );
}

/** An entry with every list and number filled in (the bindings leave defaults optional). */
type Entry = Omit<Provenance, "assets" | "sources"> & { assets: string[]; sources: { paper?: string | null; page: number; quote: string }[] };
const whole = (e: Provenance): Entry => ({
  ...e,
  assets: e.assets ?? [],
  sources: (e.sources ?? []).map((s) => ({ ...s, page: s.page ?? 0 })),
});

/** What AI said; annotation changes are the Edits. */
const AI_KINDS: ProvenanceKind[] = ["question", "answer", "explanation", "summary"];

/** The kept chat a question or answer belongs to: the one with that question (or answer). */
async function chatOf(paper: string, e: Entry): Promise<string | null> {
  const chats = await bus("knowledge.chats", { scope: { papers: [paper] } }).catch(() => []);
  const same = (a: string, b: string): boolean => a.trim().slice(0, 200) === b.trim().slice(0, 200);
  for (const info of chats) {
    const c = await bus("knowledge.chat", { id: info.id }).catch(() => null);
    if (c?.turns.some((turn) => (e.kind === "question" ? same(turn.question, e.text) : same(turn.answer, e.text) || same(turn.question, e.text)))) return info.id;
  }
  return null;
}

function AiLog(props: { paper: Paper; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  const [version, setVersion] = createSignal(0);
  const [only, setOnly] = createSignal<ProvenanceKind | null>(null);
  const [editing, setEditing] = createSignal<string | null>(null);
  const [draft, setDraft] = createSignal("");
  const [entries] = createResource(
    () => [props.paper.id, version()] as const,
    ([paper]) =>
      bus("knowledge.history", { paper, limit: 500 })
        .then((l) => l.map(whole).filter((e) => AI_KINDS.includes(e.kind)))
        .catch((): Entry[] => []),
  );
  const shown = (): Entry[] => (entries() ?? []).filter((e) => !only() || e.kind === only());
  /** The kinds there are; a filter needs two of them to choose between. */
  const kinds = (): ProvenanceKind[] => AI_KINDS.filter((k) => (entries() ?? []).some((e) => e.kind === k));
  const save = async (e: Entry): Promise<void> => {
    try {
      await bus("knowledge.edit_memory", { id: e.id, text: draft() });
      setEditing(null);
      setVersion((v) => v + 1);
    } catch (x) {
      showToast((x as Error).message ?? String(x));
    }
  };
  /** Open what the entry is about. */
  const open = async (e: Entry): Promise<void> => {
    if (e.kind === "question" || e.kind === "answer") {
      const id = await chatOf(props.paper.id, e);
      if (id) {
        await openChat(id);
        openAssistant();
        return;
      }
    }
    const first = e.sources.find((s) => s.page > 0 && (!s.paper || s.paper === props.paper.id));
    if (first) props.onGoTo(first.page, null);
    else showToast(t("history.nothing_to_open"));
  };

  return (
    <>
      <Show when={kinds().length > 1}>
        <div class="history-kinds">
          <Segmented
            label={t("history.kinds")}
            value={only() ?? "all"}
            onChange={(v) => setOnly(v === "all" ? null : v)}
            options={[{ value: "all", label: t("history.all") }, ...kinds().map((k) => ({ value: k, label: t(`history.kind.${k}`) }))]}
          />
        </div>
      </Show>
      <Show when={!entries.loading} fallback={<Skeleton lines={4} />}>
        <Show when={shown().length > 0} fallback={<p class="muted">{t("history.none")}</p>}>
          <ul class="history-list">
            <For each={shown()}>
              {(e) => (
                <li class="history-entry" data-kind={e.kind}>
                  <div class="history-row">
                    <button type="button" class="history-open" onClick={() => void open(e)} data-tip={t(e.kind === "question" || e.kind === "answer" ? "history.open_chat" : "history.open_page")}>
                      <Icon name={e.kind === "question" ? "message-circle" : e.kind === "answer" ? "sparkles" : e.kind === "summary" ? "file-text" : "brain"} size={14} />
                      <span class="history-kind">{t(`history.kind.${e.kind}`)}</span>
                      <span class="muted small">{when(e.at_ms)}</span>
                    </button>
                    <span class="history-actions">
                      <IconButton icon="pencil" size="sm" label={t("history.correct")} onClick={() => (setDraft(e.edited ?? e.text), setEditing(e.id))} />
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
                  <Show when={e.model}>
                    <p class="muted small history-meta">{t("history.model", { model: e.model ?? "" })}</p>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Show>
    </>
  );
}
