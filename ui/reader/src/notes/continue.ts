// Continue (design `docs/design/notes-writing.md` §4, guideline §11): on request only (Ctrl+J or
// the sparkles button), the next sentence or two is suggested in grey at the cursor from the notes
// and the paper. Nothing is written until Tab keeps it (with a chip to the passage it rests on);
// Esc, typing or moving away drops it and stops the answer.

import { Annotation, type EditorState, type Extension, Prec, StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, WidgetType, keymap } from "@codemirror/view";
import { type BlobRef, BusError, type Evidence } from "@electropaper/bindings";
import { showToast, t } from "@electropaper/kit";

import { bus, cancelCall, onBusEvent } from "../host";
import { chip } from "./state";
import { joined, nextWord } from "./writing";

interface Ghost {
  id: string;
  at: number;
  text: string;
  evidence: Evidence[];
  done: boolean;
}

const set = StateEffect.define<Ghost | null>();
const keeping = Annotation.define<boolean>();

class GhostWidget extends WidgetType {
  constructor(
    readonly text: string,
    readonly done: boolean,
  ) {
    super();
  }
  override eq(o: GhostWidget): boolean {
    return o.text === this.text && o.done === this.done;
  }
  toDOM(): HTMLElement {
    const s = document.createElement("span");
    s.className = "cm-ghost";
    s.setAttribute("aria-live", "polite");
    const mark = document.createElement("span");
    mark.className = "cm-ghost-mark";
    mark.textContent = "✦";
    mark.setAttribute("aria-label", t("notes.suggested"));
    s.append(mark, this.text || t("notes.continuing"));
    if (this.done && this.text) {
      const k = document.createElement("span");
      k.className = "cm-ghost-keys";
      k.textContent = t("notes.continue_keys");
      s.append(k);
    }
    return s;
  }
  override ignoreEvent(): boolean {
    return false;
  }
}

const ghost = StateField.define<Ghost | null>({
  create: () => null,
  update(g, tr) {
    for (const e of tr.effects) if (e.is(set)) g = e.value;
    if (!g) return g;
    if (tr.docChanged && !tr.annotation(keeping)) return null;
    if (tr.selection && tr.state.selection.main.head !== g.at) return null;
    return g;
  },
  provide: (f) =>
    EditorView.decorations.from(f, (g): DecorationSet => (g ? Decoration.set([Decoration.widget({ widget: new GhostWidget(g.text, g.done), side: 1 }).range(g.at)]) : Decoration.none)),
});

const views = new Map<string, EditorView>();

void onBusEvent("understanding.explaining", (e) => {
  const d = e.data as { id: string; text: string };
  const view = views.get(d.id);
  const g = view?.state.field(ghost);
  if (!view || !g || g.id !== d.id || g.done || !d.text) return;
  view.dispatch({ effects: set.of({ ...g, text: joined(view.state.doc.sliceString(g.at - 1, g.at), d.text) }) });
});

function problem(e: unknown): string {
  const err = e instanceof BusError ? e.error : null;
  const kind = err?.code === "failed" ? err.kind : (err?.code ?? "");
  if (kind === "no_model" || kind === "no_runtime") return t("explain.no_model");
  if (kind === "nothing_to_continue") return t("notes.nothing_to_continue");
  if (kind === "cancelled") return "";
  return t("notes.continue_failed");
}

/** Ask for a suggestion at the cursor. */
export function startContinue(view: EditorView, file: BlobRef | undefined): boolean {
  if (!file) return false;
  const old = view.state.field(ghost);
  if (old && !old.done) return true;
  const at = view.state.selection.main.head;
  const doc = view.state.doc;
  const id = crypto.randomUUID();
  views.set(id, view);
  view.dispatch({ effects: set.of({ id, at, text: "", evidence: [], done: false }) });
  const here = (): Ghost | null => {
    const g = view.state.field(ghost, false);
    return g?.id === id ? g : null;
  };
  void bus(
    "understanding.continue_notes",
    { file, before: doc.sliceString(Math.max(0, at - 1500), at), after: doc.sliceString(at, at + 300), stream: { id } },
    { id },
  )
    .then((c) => {
      const g = here();
      if (!g) return;
      const text = joined(doc.sliceString(at - 1, at), c.text);
      if (!text.trim()) {
        view.dispatch({ effects: set.of(null) });
        showToast(t("notes.nothing_suggested"));
        return;
      }
      view.dispatch({ effects: set.of({ ...g, text, evidence: c.evidence, done: true }) });
    })
    .catch((e: unknown) => {
      if (!here()) return;
      view.dispatch({ effects: set.of(null) });
      const say = problem(e);
      if (say) showToast(say);
    })
    .finally(() => views.delete(id));
  return true;
}

/** Keep the suggestion (all of it, with a chip to its passage, or its next word). */
function keep(all: boolean) {
  return (view: EditorView): boolean => {
    const g = view.state.field(ghost);
    if (!g?.text) return false;
    if (!g.done) void cancelCall(g.id);
    const n = all ? g.text.length : nextWord(g.text);
    const first = g.evidence[0];
    const rest = g.text.slice(n);
    const insert = g.text.slice(0, n) + (all && g.done && first ? ` ${chip(first.page, Math.round(first.y))}` : "");
    const left: Ghost | null = rest.trim() ? { ...g, at: g.at + insert.length, text: rest, done: true } : null;
    view.dispatch({
      changes: { from: g.at, insert },
      selection: { anchor: g.at + insert.length },
      effects: set.of(left),
      annotations: keeping.of(true),
      scrollIntoView: true,
    });
    return true;
  };
}

function drop(view: EditorView): boolean {
  const g = view.state.field(ghost);
  if (!g) return false;
  view.dispatch({ effects: set.of(null) });
  return true;
}

/** Stop an answer whose suggestion was dropped (by Esc, typing or moving away). */
const stopDropped = EditorView.updateListener.of((u) => {
  const was = u.startState.field(ghost);
  const now = u.state.field(ghost);
  if (was && !was.done && now?.id !== was.id) void cancelCall(was.id);
});

export function continuing(file: () => BlobRef | undefined): Extension {
  return [
    ghost,
    stopDropped,
    Prec.highest(
      keymap.of([
        { key: "Mod-j", run: (v) => startContinue(v, file()) },
        { key: "Tab", run: keep(true) },
        { key: "Mod-ArrowRight", run: keep(false) },
        { key: "Escape", run: drop },
      ]),
    ),
  ];
}

/** Whether a suggestion is shown (for tests and the button). */
export const suggesting = (state: EditorState): boolean => !!state.field(ghost, false);
