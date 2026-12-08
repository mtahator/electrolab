// One Markdown for notes and the Assistant's answers (design-language §17.18, notes-writing §6):
// CommonMark with GitHub tables, task lists and strikethrough, and formulas — `$…$` inline and
// `$$…$$` on its own lines — read as formulas, so Markdown inside them is not formatting.

import { type BlockContext, GFM, type InlineContext, type Line, type MarkdownConfig, parser } from "@lezer/markdown";

const DOLLAR = 36;
const BACKSLASH = 92;
const SPACE = 32;

function isDigit(c: number): boolean {
  return c >= 48 && c <= 57;
}

/** `$…$` and `$$…$$` within a line; `$5 and $6` (prices) are not formulas. */
function inlineMath(cx: InlineContext, next: number, pos: number): number {
  if (next !== DOLLAR || cx.char(pos - 1) === BACKSLASH) return -1;
  const display = cx.char(pos + 1) === DOLLAR;
  const open = display ? 2 : 1;
  const first = cx.char(pos + open);
  if (first === -1 || first === SPACE || first === DOLLAR || (!display && isDigit(first))) return -1;
  for (let i = pos + open; i < cx.end; i++) {
    const c = cx.char(i);
    if (c === BACKSLASH) {
      i++;
      continue;
    }
    if (c !== DOLLAR) continue;
    if (display) {
      if (cx.char(i + 1) !== DOLLAR) continue;
      return cx.addElement(cx.elt("InlineMath", pos, i + 2, [cx.elt("MathMark", pos, pos + 2), cx.elt("MathMark", i, i + 2)]));
    }
    if (cx.char(i - 1) === SPACE) return -1;
    return cx.addElement(cx.elt("InlineMath", pos, i + 1, [cx.elt("MathMark", pos, pos + 1), cx.elt("MathMark", i, i + 1)]));
  }
  return -1;
}

/** `$$` opening a line, closed by a line holding `$$`: one formula over several lines. */
function displayMath(cx: BlockContext, line: Line): boolean {
  const text = line.text.slice(line.pos);
  if (!text.startsWith("$$") || text.slice(2).includes("$$")) return false;
  const from = cx.lineStart + line.pos;
  while (cx.nextLine()) {
    const at = line.text.indexOf("$$");
    if (at >= 0) {
      const to = cx.lineStart + at + 2;
      cx.nextLine();
      cx.addElement(cx.elt("DisplayMath", from, to));
      return true;
    }
  }
  cx.addElement(cx.elt("DisplayMath", from, cx.prevLineEnd()));
  return true;
}

/** The formula syntax, for any Markdown parser (also the notes editor's). */
export const MathSyntax: MarkdownConfig = {
  defineNodes: [{ name: "InlineMath" }, { name: "DisplayMath", block: true }, { name: "MathMark" }],
  parseInline: [{ name: "InlineMath", parse: inlineMath, before: "Emphasis" }],
  parseBlock: [{ name: "DisplayMath", parse: displayMath, before: "FencedCode" }],
};

/** The parser of answers and notes. */
export const markdownParser = parser.configure([GFM, MathSyntax]);
