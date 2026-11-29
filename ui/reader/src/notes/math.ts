// Formulas in notes (design `docs/design/notes-writing.md` §2–3): drawn by the Understanding engine
// (LaTeX to MathML, nothing downloaded) on lines that are not being edited, and hints while one is
// typed, the paper's own symbols first.

import { type Completion, type CompletionContext, type CompletionResult, autocompletion, snippet } from "@codemirror/autocomplete";
import { type Extension, StateEffect } from "@codemirror/state";
import { type EditorView, WidgetType } from "@codemirror/view";
import type { BlobRef, DrawnFormula } from "@electropaper/bindings";
import { t } from "@electropaper/kit";

import { bus } from "../host";
import { type Hint, hintsFor, insideMath, snippetOf } from "./writing";

// --- Drawn formulas ---------------------------------------------------------------------------

const drawn = new Map<string, DrawnFormula>();
const asked = new Set<string>();
let waiting: { latex: string; display: boolean }[] = [];
const waitingViews = new Set<EditorView>();
/** A drawing arrived: lines are formatted again. */
export const redrawn = StateEffect.define<null>();
const keyOf = (latex: string, display: boolean): string => `${display ? "d" : "i"}${latex}`;

/** The drawing of a formula, or nothing yet: then it is asked for (with the others of this
 *  moment, in one call) and the view is redrawn when it arrives. */
export function drawingOf(view: EditorView, latex: string, display: boolean): DrawnFormula | undefined {
  const key = keyOf(latex, display);
  const d = drawn.get(key);
  if (d) return d;
  waitingViews.add(view);
  if (asked.has(key)) return undefined;
  asked.add(key);
  if (waiting.length === 0) setTimeout(askWaiting, 0);
  waiting.push({ latex, display });
  return undefined;
}

function askWaiting(): void {
  const formulas = waiting.splice(0, 500);
  const views = [...waitingViews];
  waitingViews.clear();
  void bus("understanding.math_markup", { formulas })
    .then((r) => {
      r.drawn.forEach((d, i) => {
        const f = formulas[i];
        if (f) drawn.set(keyOf(f.latex, f.display), d);
      });
    })
    .catch(() => {
      // Not drawn: the formula stays as typed; asked again next time the app starts.
    })
    .finally(() => {
      for (const v of views) if (v.dom.isConnected) v.dispatch({ effects: redrawn.of(null) });
      if (waiting.length) setTimeout(askWaiting, 0);
    });
}

export class MathWidget extends WidgetType {
  constructor(
    readonly latex: string,
    readonly d: DrawnFormula,
    readonly display: boolean,
  ) {
    super();
  }
  override eq(o: MathWidget): boolean {
    return o.latex === this.latex && o.display === this.display && o.d === this.d;
  }
  toDOM(): HTMLElement {
    const s = document.createElement("span");
    s.className = this.display ? "cm-math-drawn cm-math-display" : "cm-math-drawn";
    // The engine's MathML: its text is escaped there, and it holds no links or scripts.
    s.innerHTML = this.d.mathml;
    if (this.d.unknown.length) {
      s.classList.add("cm-math-unknown");
      s.dataset.tip = t("notes.not_drawn", { commands: this.d.unknown.join(", ") });
    }
    return s;
  }
  // A click puts the cursor there, so the line shows the formula as typed.
  override ignoreEvent(): boolean {
    return false;
  }
}

// --- Hints while a formula is typed ------------------------------------------------------------

const words = new Map<string, Promise<{ commands: Hint[]; paper: Hint[] }>>();

function wordsFor(file: BlobRef | undefined): Promise<{ commands: Hint[]; paper: Hint[] }> {
  const key = file?.hash ?? "";
  let w = words.get(key);
  if (!w) {
    w = bus("understanding.math_words", { file: file ?? null }).then((r) => ({
      commands: r.commands.map((c) => ({ latex: c.latex, about: c.about, insert: c.insert, preview: c.preview })),
      paper: r.paper.map((p) => ({ latex: p.latex, about: p.meaning, page: p.page, insert: p.latex, preview: p.preview })),
    }));
    w.catch(() => words.delete(key));
    words.set(key, w);
  }
  return w;
}

const previews = new WeakMap<Completion, string>();

function source(file: BlobRef | undefined) {
  return async (ctx: CompletionContext): Promise<CompletionResult | null> => {
    const line = ctx.state.doc.lineAt(ctx.pos);
    if (!insideMath(line.text.slice(0, ctx.pos - line.from))) return null;
    const typed = ctx.matchBefore(/\\[A-Za-z]*/);
    if (!typed && !ctx.explicit) return null;
    const { commands, paper } = await wordsFor(file).catch(() => ({ commands: [], paper: [] }));
    const hints = hintsFor(typed?.text ?? "", commands, paper);
    if (!hints.length) return null;
    const options = hints.map((h, i): Completion => {
      const c: Completion = {
        label: h.latex,
        detail: h.page ? `${h.about} · ${t("notes.page", { page: h.page })}` : h.about,
        apply: snippet(snippetOf(h.insert)),
        boost: -i,
        section: h.page ? { name: t("notes.this_paper"), rank: 0 } : { name: t("notes.commands"), rank: 1 },
      };
      previews.set(c, h.preview);
      return c;
    });
    return { from: typed?.from ?? ctx.pos, options, filter: false };
  };
}

/** The hints: shown inside `$…$` after a backslash, or with Ctrl+Space. */
export function mathHints(file: BlobRef | undefined): Extension {
  return autocompletion({
    override: [source(file)],
    icons: false,
    addToOptions: [
      {
        position: 20,
        render: (c) => {
          const s = document.createElement("span");
          s.className = "cm-hint-preview";
          s.innerHTML = previews.get(c) ?? "";
          return s;
        },
      },
    ],
  });
}
