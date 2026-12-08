// The Assistant tab: chatting with one paper, several or the whole library (P1.M6.UI.1–3, design
// §17.14). Every [n] of an answer is a chip to the passage it stands on.

import type { ChatTurn, Cite, Paper, PaperScope } from "@electropaper/bindings";
import { Button, Dialog, Icon, IconButton, showToast, t } from "@electropaper/kit";
import { For, type JSX, Show, createEffect, createSignal, on } from "solid-js";

import { openExternal } from "../host";
import { setSettingsOpen } from "../intel/state";
import { quoteToNotes } from "../notes/state";
import { network, setNetwork } from "../references/state";
import {
  ask,
  asking,
  chat,
  chats,
  chooseScope,
  failure,
  loadChats,
  newChat,
  openChat,
  removeChat,
  renameChat,
  scope,
  stopAnswer,
} from "./chat";

export interface ChatPanelProps {
  paper: Paper;
  openPapers: Paper[];
  /** Open the cited paper at the passage and mark it. */
  onCite: (cite: Cite) => void;
}

/** The cites a piece of answer names: `[2]`, `[1, 3]`, `[2–4]`. */
function citeNumbers(inner: string): number[] {
  const out: number[] = [];
  for (const part of inner.split(",")) {
    const m = part.trim().match(/^(\d+)\s*[-–]\s*(\d+)$/);
    if (m) for (let n = Number(m[1]); n <= Number(m[2]) && n - Number(m[1]) < 20; n++) out.push(n);
    else if (/^\d+$/.test(part.trim())) out.push(Number(part.trim()));
  }
  return out;
}

const CITE = /\[(\d+(?:\s*[,–-]\s*\d+)*)\]/g;

function plain(answer: string): string {
  return answer.replace(CITE, "").replace(/\s+([.,;])/g, "$1").trim();
}

export function ChatPanel(props: ChatPanelProps): JSX.Element {
  const [question, setQuestion] = createSignal("");
  const [listOpen, setListOpen] = createSignal(false);
  const [scopeOpen, setScopeOpen] = createSignal(false);
  const [removing, setRemoving] = createSignal<{ id: string; title: string } | null>(null);
  const [renaming, setRenaming] = createSignal<{ id: string; title: string } | null>(null);
  let input: HTMLTextAreaElement | undefined;
  let end: HTMLDivElement | undefined;

  // A new paper in view: a new chat about it, unless the chat in view is about it.
  createEffect(
    on(
      () => props.paper.id,
      (id) => {
        const c = chat();
        if (!c || !(c.scope.papers ?? []).includes(id)) {
          newChat();
          chooseScope({ papers: [id] });
        }
        void loadChats(id);
      },
    ),
  );
  createEffect(
    on(
      () => [chat()?.turns.length, asking()?.text],
      () => end?.scrollIntoView({ block: "end" }),
    ),
  );

  const several = (): boolean => (scope()?.papers?.length ?? 2) > 1;
  const scopeLabel = (): string => {
    const s = scope();
    if (!s || (!s.papers && !s.collection)) return t("chat.library");
    const n = s.papers?.length ?? 0;
    return n === 1 ? t("chat.this_paper") : t("chat.papers", { n });
  };
  const titleOf = (paper: string): string => {
    const p = props.openPapers.find((x) => x.id === paper) ?? (props.paper.id === paper ? props.paper : undefined);
    const name = p?.title ?? p?.original_name ?? "";
    return name.length > 24 ? `${name.slice(0, 22)}…` : name;
  };
  const chipLabel = (c: Cite): string => (several() && titleOf(c.paper) ? `${titleOf(c.paper)}, ${t("explain.page_chip", { n: c.page })}` : t("explain.page_chip", { n: c.page }));

  const send = (): void => {
    const q = question();
    if (!q.trim() || asking()) return;
    setQuestion("");
    void ask(q).then(() => loadChats(props.paper.id));
  };
  /** The papers could not answer: ask outside sources (the click allows the network). */
  const askOutside = async (q: string): Promise<void> => {
    if (asking()) return;
    if (!network().allowed) await setNetwork({ allowed: true });
    await ask(q, true);
    void loadChats(props.paper.id);
  };
  const pick = (s: PaperScope | null): void => {
    setScopeOpen(false);
    newChat();
    chooseScope(s);
    input?.focus();
  };

  /** The answer with its cites as chips. */
  const Answer = (p: { turn: ChatTurn }): JSX.Element => {
    const parts = (): (string | Cite[])[] => {
      const out: (string | Cite[])[] = [];
      let last = 0;
      for (const m of p.turn.answer.matchAll(CITE)) {
        out.push(p.turn.answer.slice(last, m.index));
        out.push(citeNumbers(m[1] ?? "").flatMap((n) => p.turn.cites.filter((c) => c.n === n)));
        last = (m.index ?? 0) + m[0].length;
      }
      out.push(p.turn.answer.slice(last));
      return out;
    };
    const ordered = (): Cite[] => {
      const seen = new Set<string>();
      return [...p.turn.cites]
        .sort((a, b) => a.paper.localeCompare(b.paper) || a.page - b.page)
        .filter((c) => {
          const k = `${c.paper}:${c.page}`;
          if (seen.has(k)) return false;
          seen.add(k);
          return true;
        });
    };
    const status = (): string | null => {
      switch (p.turn.status) {
        case "cannot_answer":
          return t("chat.not_found");
        case "partly":
          return t("chat.partly");
        case "unsupported":
          return p.turn.model ? t("chat.unsupported") : t("chat.no_model");
        case "stopped":
          return t("chat.stopped");
        case "outside":
          return null;
        default:
          return null;
      }
    };
    return (
      <div class="chat-answer ai-text" data-status={p.turn.status}>
        <Show when={p.turn.status === "outside"}>
          <p class="chat-outside-label" data-tip={t("chat.outside_note")}>
            <Icon name="cloud" size={14} />
            {t("chat.outside")}
          </p>
          <p>
            {p.turn.answer.replace(CITE, (_m, ns: string) => ` [${citeNumbers(ns).join(", ")}]`)}
          </p>
          <ol class="chat-outside-sources">
            <For each={p.turn.outside}>
              {(o) => (
                <li>
                  <Show when={o.url} fallback={o.title}>
                    {(u) => (
                      <button type="button" class="link-button" onClick={() => void openExternal(u())}>
                        {o.title}
                      </button>
                    )}
                  </Show>
                </li>
              )}
            </For>
          </ol>
          <p class="explain-status muted">{t("chat.outside_note")}</p>
        </Show>
        <Show when={p.turn.status !== "cannot_answer" && p.turn.status !== "outside" && p.turn.answer}>
          <p>
            <For each={parts()}>
              {(x) =>
                typeof x === "string" ? (
                  x
                ) : (
                  <For each={x}>
                    {(c) => (
                      <button type="button" class="loc-chip" data-tip={c.quote} onClick={() => props.onCite(c)}>
                        {chipLabel(c)}
                      </button>
                    )}
                  </For>
                )
              }
            </For>
          </p>
        </Show>
        <Show when={status()}>
          <p class="chat-status muted" role="status">
            {status()}
            <Show when={p.turn.status === "cannot_answer"}>
              {" "}
              <button type="button" class="link-button" data-tip={t("chat.ask_outside_tip")} disabled={!!asking()} onClick={() => void askOutside(p.turn.question)}>
                <Icon name="cloud" size={14} />
                {t("chat.ask_outside")}
              </button>
            </Show>
            <Show when={p.turn.status === "unsupported" && !p.turn.model}>
              {" "}
              <button type="button" class="link" onClick={() => setSettingsOpen(true)}>
                {t("explain.open_settings")}
              </button>
            </Show>
          </p>
        </Show>
        <Show when={ordered().length > 0}>
          <div class="explain-evidence">
            <For each={ordered()}>
              {(c) => (
                <button type="button" class="loc-chip" data-tip={c.quote} onClick={() => props.onCite(c)}>
                  {chipLabel(c)}
                </button>
              )}
            </For>
          </div>
        </Show>
        <Show when={p.turn.model}>
          <p class="explain-status muted">{t("explain.generated", { model: p.turn.model ?? "" })}</p>
        </Show>
        <Show when={p.turn.answer && p.turn.status !== "cannot_answer"}>
          <div class="row chat-actions">
            <IconButton
              icon="copy"
              size="sm"
              label={t("chat.copy")}
              onClick={() => void navigator.clipboard.writeText(plain(p.turn.answer)).then(() => showToast(t("explain.copied"))).catch(() => {})}
            />
            <Show when={p.turn.cites[0]}>
              {(c) => (
                <IconButton
                  icon="notebook-pen"
                  size="sm"
                  label={t("chat.pin")}
                  onClick={() => void quoteToNotes(c().paper, { text: plain(p.turn.answer), page: c().page, y: c().quads[0]?.p[0]?.y ?? 0 })}
                />
              )}
            </Show>
            <Button variant="quiet" onClick={() => (setQuestion(t("chat.more_question")), send())} disabled={!!asking()}>
              {t("chat.more")}
            </Button>
          </div>
        </Show>
      </div>
    );
  };

  const stepText = (): string => {
    const a = asking();
    if (!a) return "";
    return a.step === "finding" ? t("chat.step.finding_any") : t(`chat.step.${a.step === "done" ? "checking" : a.step}`);
  };

  return (
    <div class="chat-panel">
      <div class="chat-head row">
        <Icon name="sparkles" size={14} />
        <button type="button" class="chat-scope" aria-expanded={scopeOpen()} onClick={() => setScopeOpen(!scopeOpen())} data-tip={t("chat.change")}>
          {scopeLabel()}
          <Icon name="chevron-down" size={12} />
        </button>
        <span class="grow" />
        <IconButton icon="messages-square" size="sm" label={t("chat.list")} pressed={listOpen()} onClick={() => setListOpen(!listOpen())} />
        <IconButton icon="plus" size="sm" label={t("chat.new")} onClick={() => (newChat(), chooseScope({ papers: [props.paper.id] }), setListOpen(false))} />
      </div>
      <Show when={scopeOpen()}>
        <div class="chat-menu" role="menu">
          <button type="button" role="menuitem" onClick={() => pick({ papers: [props.paper.id] })}>
            {t("chat.this_paper")}
          </button>
          <Show when={props.openPapers.length > 1}>
            <button type="button" role="menuitem" onClick={() => pick({ papers: props.openPapers.map((p) => p.id) })}>
              {t("chat.open_papers")} ({props.openPapers.length})
            </button>
          </Show>
          <button type="button" role="menuitem" onClick={() => pick(null)}>
            {t("chat.library")}
          </button>
        </div>
      </Show>
      <Show when={listOpen()}>
        <div class="chat-list">
          <Show when={chats().length > 0} fallback={<p class="muted">{t("chat.no_chats")}</p>}>
            <For each={chats()}>
              {(c) => (
                <div class="chat-row row" classList={{ active: chat()?.id === c.id }}>
                  <button type="button" class="chat-row-title" onClick={() => (void openChat(c.id), setListOpen(false))}>
                    <span>{c.title}</span>
                    <span class="muted">{t("chat.turns", { n: c.turns })}</span>
                  </button>
                  <IconButton icon="pencil" size="sm" label={t("chat.rename")} onClick={() => setRenaming({ id: c.id, title: c.title })} />
                  <IconButton icon="trash" size="sm" label={t("chat.remove")} onClick={() => setRemoving({ id: c.id, title: c.title })} />
                </div>
              )}
            </For>
          </Show>
        </div>
      </Show>
      <div class="chat-turns" aria-live="polite">
        <Show when={!chat()?.turns.length && !asking()}>
          <p class="muted chat-empty">{t("chat.empty")}</p>
        </Show>
        <For each={chat()?.turns ?? []}>
          {(turn) => (
            <div class="chat-turn">
              <p class="chat-question">{turn.question}</p>
              <Answer turn={turn} />
            </div>
          )}
        </For>
        <Show when={asking()}>
          {(a) => (
            <div class="chat-turn">
              <p class="chat-question">{a().question}</p>
              <div class="chat-answer ai-text">
                <Show when={a().text}>
                  <p>{plain(a().text)}</p>
                </Show>
                <p class="chat-status muted" role="status">
                  <span class="spinner" aria-hidden="true" />
                  {stepText()}
                </p>
              </div>
            </div>
          )}
        </Show>
        <Show when={failure()}>{(f) => <p class="chat-status">{t("chat.failed", { reason: f() })}</p>}</Show>
        <div ref={end} />
      </div>
      <div class="chat-ask">
        <textarea
          ref={input}
          rows={2}
          value={question()}
          placeholder={several() ? t("chat.ask_papers") : t("chat.ask")}
          aria-label={t("chat.ask")}
          onInput={(e) => setQuestion(e.currentTarget.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              send();
            }
          }}
        />
        <Show
          when={asking()}
          fallback={
            <Button icon="send" onClick={send} disabled={!question().trim()}>
              {t("chat.send")}
            </Button>
          }
        >
          <Button variant="quiet" icon="x" onClick={stopAnswer}>
            {t("explain.stop")}
          </Button>
        </Show>
      </div>
      <Show when={removing()}>
        {(r) => (
          <Dialog
            title={t("chat.remove")}
            onCancel={() => setRemoving(null)}
            actions={
              <>
                <Button variant="quiet" onClick={() => setRemoving(null)}>
                  {t("common.cancel")}
                </Button>
                <Button variant="danger" onClick={() => void removeChat(r().id).then(() => setRemoving(null))}>
                  {t("common.delete")}
                </Button>
              </>
            }
          >
            <p>{t("chat.remove_ask", { title: r().title })}</p>
          </Dialog>
        )}
      </Show>
      <Show when={renaming()}>
        {(r) => (
          <Dialog
            title={t("chat.rename")}
            onCancel={() => setRenaming(null)}
            actions={
              <Button onClick={() => void renameChat(r().id, r().title).then(() => setRenaming(null))} disabled={!r().title.trim()}>
                {t("common.ok")}
              </Button>
            }
          >
            <input class="field" value={r().title} aria-label={t("chat.rename")} onInput={(e) => setRenaming({ ...r(), title: e.currentTarget.value })} />
          </Dialog>
        )}
      </Show>
    </div>
  );
}
