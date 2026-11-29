// The paper's notebook (P1.MD.NOTE.2–3, guideline §10.2): Markdown shown formatted while typing,
// no permanent toolbar, saved as you type; location chips (`[p. 4](loc:4/120)`) show as small
// buttons that go back to the place in the paper.

import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { HighlightStyle, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { EditorSelection, EditorState, type Extension, type Range } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, MatchDecorator, ViewPlugin, type ViewUpdate, WidgetType, keymap, placeholder } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import type { BlobRef } from "@electropaper/bindings";
import { t } from "@electropaper/kit";
import { type JSX, createEffect, on, onCleanup, onMount } from "solid-js";

import { goToPlace } from "../shell/frame";
import { continuing, startContinue } from "./continue";
import { MathWidget, drawingOf, mathHints, redrawn } from "./math";
import { edit, flush, incoming, notesOf, parseLoc } from "./state";
import { formulasIn } from "./writing";

const style = HighlightStyle.define([
  { tag: tags.heading1, fontSize: "1.35em", fontWeight: "600" },
  { tag: tags.heading2, fontSize: "1.18em", fontWeight: "600" },
  { tag: tags.heading3, fontSize: "1.05em", fontWeight: "600" },
  { tag: tags.strong, fontWeight: "600" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  { tag: tags.quote, color: "var(--fg-muted)" },
  { tag: tags.link, color: "var(--accent)" },
  { tag: tags.url, color: "var(--fg-muted)" },
  { tag: tags.monospace, fontFamily: "var(--font-mono)", fontSize: "0.92em" },
  { tag: tags.processingInstruction, color: "var(--fg-muted)" },
  { tag: tags.list, color: "var(--fg-muted)" },
]);

class Chip extends WidgetType {
  constructor(
    readonly label: string,
    readonly href: string,
    readonly paper: string,
  ) {
    super();
  }
  override eq(o: Chip): boolean {
    return o.label === this.label && o.href === this.href;
  }
  toDOM(): HTMLElement {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "loc-chip";
    b.textContent = this.label;
    b.dataset.tip = t("notes.go_to_place");
    b.setAttribute("aria-label", `${t("notes.go_to_place")}: ${this.label}`);
    b.addEventListener("mousedown", (e) => e.preventDefault());
    b.addEventListener("click", () => {
      const loc = parseLoc(this.href);
      if (loc) goToPlace(this.paper, loc.page, loc.y, loc.annotation);
    });
    return b;
  }
  override ignoreEvent(): boolean {
    return true;
  }
}

function chips(paper: string): Extension {
  const deco = new MatchDecorator({
    regexp: /\[(p\. \d+)\]\((loc:[^)\s]+)\)/g,
    decoration: (m) => Decoration.replace({ widget: new Chip(m[1] ?? "", m[2] ?? "", paper) }),
  });
  return ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(view: EditorView) {
        this.decorations = deco.createDeco(view);
      }
      update(u: ViewUpdate): void {
        this.decorations = deco.updateDeco(u, this.decorations);
      }
    },
    {
      decorations: (v) => v.decorations,
      provide: (p) => EditorView.atomicRanges.of((view) => view.plugin(p)?.decorations ?? Decoration.none),
    },
  );
}

class Bullet extends WidgetType {
  override eq(): boolean {
    return true;
  }
  toDOM(): HTMLElement {
    const s = document.createElement("span");
    s.className = "cm-bullet";
    s.textContent = "•";
    return s;
  }
}

const MARKS = new Set(["HeaderMark", "EmphasisMark", "CodeMark", "StrikethroughMark", "QuoteMark"]);
const CODE = new Set(["InlineCode", "FencedCode", "CodeBlock"]);

/** Formatted when not being edited (design `notes-writing.md` §1): on lines without the cursor,
 *  and on every line when the notebook is not being typed in, Markdown marks (#, **, `, >) are
 *  hidden, links show their words, list marks are bullets, and formulas are drawn; the line being
 *  edited shows what was typed. */
const livePreview = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = this.build(view);
    }
    update(u: ViewUpdate): void {
      const arrived = u.transactions.some((tr) => tr.effects.some((e) => e.is(redrawn)));
      if (arrived || u.docChanged || u.selectionSet || u.viewportChanged || u.focusChanged) this.decorations = this.build(u.view);
    }
    build(view: EditorView): DecorationSet {
      const out: Range<Decoration>[] = [];
      const doc = view.state.doc;
      const active = new Set<number>();
      if (view.hasFocus) for (const r of view.state.selection.ranges) for (let l = doc.lineAt(r.from).number; l <= doc.lineAt(r.to).number; l++) active.add(l);
      const tree = syntaxTree(view.state);
      // Formulas first: Markdown inside them (a `*` in `$a*b$`) is not formatting.
      const formulas: { from: number; to: number }[] = [];
      for (const { from, to } of view.visibleRanges) {
        for (let n = doc.lineAt(from).number; n <= doc.lineAt(to).number; n++) {
          const line = doc.line(n);
          for (const f of formulasIn(line.text)) {
            const a = line.from + f.from;
            const b = line.from + f.to;
            const inside = tree.resolveInner(a, 1);
            let code = false;
            for (let c: typeof inside | null = inside; c; c = c.parent) if (CODE.has(c.name)) code = true;
            if (code) continue;
            formulas.push({ from: a, to: b });
            const d = active.has(n) ? undefined : drawingOf(view, f.latex, f.display);
            out.push(d ? Decoration.replace({ widget: new MathWidget(f.latex, d, f.display) }).range(a, b) : Decoration.mark({ class: "cm-math" }).range(a, b));
          }
        }
      }
      const inMath = (pos: number): boolean => formulas.some((f) => pos >= f.from && pos < f.to);
      for (const { from, to } of view.visibleRanges) {
        tree.iterate({
          from,
          to,
          enter: (node) => {
            const line = doc.lineAt(node.from);
            if (node.name === "Blockquote") {
              for (let l = line.number; l <= doc.lineAt(node.to).number; l++) out.push(Decoration.line({ class: "cm-quote-line" }).range(doc.line(l).from));
            }
            if (active.has(line.number) || inMath(node.from)) return;
            if (node.name === "Link") {
              // `[words](address)` shows its words; location chips have their own button.
              const marks = node.node.getChildren("LinkMark");
              const url = node.node.getChild("URL");
              const open = marks[0];
              const close = marks[1];
              if (!open || !close || (url && doc.sliceString(url.from, url.to).startsWith("loc:"))) return false;
              out.push(Decoration.replace({}).range(open.from, open.to));
              out.push(Decoration.mark({ class: "cm-link-words" }).range(open.to, close.from));
              out.push(Decoration.replace({}).range(close.from, node.to));
              return false;
            }
            if (node.name === "ListMark" && /^[-*+]$/.test(doc.sliceString(node.from, node.to))) {
              out.push(Decoration.replace({ widget: new Bullet() }).range(node.from, node.to));
              return;
            }
            if (!MARKS.has(node.name)) return;
            // A heading or quote mark takes the space after it too.
            const end = (node.name === "HeaderMark" || node.name === "QuoteMark") && doc.sliceString(node.to, node.to + 1) === " " ? node.to + 1 : node.to;
            if (end > node.from) out.push(Decoration.replace({}).range(node.from, end));
          },
        });
      }
      return Decoration.set(out, true);
    }
  },
  { decorations: (v) => v.decorations },
);

/** Wrap the selection in a Markdown mark (Ctrl+B, Ctrl+I). */
function wrap(mark: string) {
  return (view: EditorView): boolean => {
    view.dispatch(
      view.state.changeByRange((r) => ({
        changes: [
          { from: r.from, insert: mark },
          { from: r.to, insert: mark },
        ],
        range: EditorSelection.range(r.from + mark.length, r.to + mark.length),
      })),
    );
    return true;
  };
}

/** The open editors, so the panel's Continue button reaches the one of its paper. */
const editors = new Map<string, { view: EditorView; file?: BlobRef }>();

/** Continue the notes of a paper at the cursor (the sparkles button). */
export function continueNotesOf(paper: string): void {
  const e = editors.get(paper);
  if (!e) return;
  e.view.focus();
  startContinue(e.view, e.file);
}

export function NotesEditor(props: { paper: string; file?: BlobRef }): JSX.Element {
  let host!: HTMLDivElement;
  let view: EditorView | undefined;

  onMount(() => {
    view = new EditorView({
      parent: host,
      state: EditorState.create({
        doc: notesOf(props.paper)?.text ?? "",
        extensions: [
          history(),
          keymap.of([{ key: "Mod-b", run: wrap("**") }, { key: "Mod-i", run: wrap("*") }, ...historyKeymap, ...defaultKeymap]),
          markdown(),
          syntaxHighlighting(style),
          livePreview,
          EditorView.lineWrapping,
          placeholder(t("notes.empty")),
          chips(props.paper),
          mathHints(props.file),
          continuing(() => props.file),
          EditorView.contentAttributes.of({ "aria-label": t("notes.editor"), spellcheck: "true" }),
          EditorView.updateListener.of((u) => {
            if (u.docChanged) edit(props.paper, u.state.doc.toString());
          }),
        ],
      }),
    });
    editors.set(props.paper, { view, file: props.file });
    onCleanup(() => {
      if (editors.get(props.paper)?.view === view) editors.delete(props.paper);
      void flush(props.paper);
      view?.destroy();
    });
  });

  // Text loaded or changed elsewhere (another window) while nothing is being typed here.
  createEffect(() => {
    const e = notesOf(props.paper);
    if (!view || !e || e.dirty) return;
    const doc = view.state.doc.toString();
    if (doc !== e.text) view.dispatch({ changes: { from: 0, to: doc.length, insert: e.text } });
  });

  // "Add to notes": insert at the cursor (or at the end), then show it.
  createEffect(
    on(incoming, (q) => {
      if (!q || q.paper !== props.paper || !view) return;
      const sel = view.state.selection.main;
      const at = view.hasFocus ? sel.head : view.state.doc.length;
      const before = at > 0 && view.state.doc.sliceString(at - 1, at) !== "\n" ? "\n\n" : "";
      const insert = before + q.text;
      view.dispatch({ changes: { from: at, insert }, selection: { anchor: at + insert.length }, scrollIntoView: true });
      view.focus();
    }),
  );

  return <div class="notes-editor" ref={host} />;
}
