// Pure helpers for writing notes (design `docs/design/notes-writing.md`): where formulas are in a
// line, whether the cursor is inside one, the hints that fit what is typed, and how much of a
// suggestion the next word is. No editor and no DOM here, so they are tested alone.

/** A formula in a line: where it is (characters of the line) and its LaTeX. */
export interface Formula {
  from: number;
  to: number;
  latex: string;
  display: boolean;
}

/** `$$…$$` or `$…$` on one line. A single dollar opens only before a non-space and closes only
 *  after one, and not before a digit, so "$5 and $6" is no formula; `\$` is a dollar sign. */
const FORMULA = /(?<!\\)\$\$(?!\s)([^$\n]+?)(?<!\s)\$\$|(?<![\\$])\$(?![\s$])([^$\n]+?)(?<![\s\\])\$(?![\d$])/g;

export function formulasIn(line: string): Formula[] {
  const out: Formula[] = [];
  for (const m of line.matchAll(FORMULA)) {
    const display = m[1] !== undefined;
    out.push({ from: m.index, to: m.index + m[0].length, latex: (m[1] ?? m[2] ?? "").trim(), display });
  }
  return out;
}

/** Whether the cursor stands inside a formula, given the line's text before it. */
export function insideMath(before: string): boolean {
  let open: "" | "$" | "$$" = "";
  for (let i = 0; i < before.length; i++) {
    const c = before[i];
    if (c === "\\") {
      i++;
      continue;
    }
    if (c !== "$") continue;
    const double = before[i + 1] === "$";
    if (open === "") open = double ? "$$" : "$";
    else if (open === "$$" && double) open = "";
    else if (open === "$") open = "";
    if (double) i++;
  }
  return open !== "";
}

/** A hint's insert as a snippet template: every `#` a field; braces that LaTeX escapes stay. */
export function snippetOf(insert: string): string {
  return insert.replace(/\\([{}])/g, "\\\\$1").replace(/#/g, "${}");
}

export interface Hint {
  latex: string;
  about: string;
  /** From the paper, with its page. */
  page?: number;
  insert: string;
  preview: string;
}

/** The hints for what is typed (`\fr`, `\dens`, or nothing): the paper's symbols first, then
 *  commands that begin with it, then those whose meaning has a word that begins with it. */
export function hintsFor(typed: string, commands: Hint[], paper: Hint[], most = 40): Hint[] {
  const word = typed.replace(/^\\/, "").toLowerCase();
  const starts = (h: Hint): boolean => h.latex.replace(/^\\/, "").toLowerCase().startsWith(word);
  const means = (h: Hint): boolean =>
    word.length >= 2 &&
    h.about
      .toLowerCase()
      .split(/[^a-z0-9]+/)
      .some((w) => w.startsWith(word));
  const rank = (h: Hint): number => (starts(h) ? 0 : 1);
  const fits = (h: Hint): boolean => word === "" || starts(h) || means(h);
  const mine = paper.filter(fits).sort((a, b) => rank(a) - rank(b));
  const exact = commands.filter((h) => fits(h) && starts(h)).sort((a, b) => a.latex.length - b.latex.length);
  const meant = commands.filter((h) => fits(h) && !starts(h));
  const seen = new Set<string>();
  const out: Hint[] = [];
  for (const h of [...mine, ...exact, ...meant]) {
    const key = `${h.latex}|${h.page ?? ""}`;
    if (seen.has(key) || out.length >= most) continue;
    seen.add(key);
    out.push(h);
  }
  return out;
}

/** How much of a suggestion the next word is: its leading spaces, the word, and the punctuation
 *  right after it; a formula counts as one word. */
export function nextWord(text: string): number {
  let i = 0;
  while (i < text.length && /\s/.test(text[i] ?? "")) i++;
  if (text[i] === "$") {
    const close = text.indexOf("$", i + 1);
    return close < 0 ? text.length : close + 1;
  }
  while (i < text.length && !/\s/.test(text[i] ?? "")) i++;
  return i;
}

/** A suggestion as it streams in: joined to the notes with one space when one is needed. */
export function joined(before: string, text: string): string {
  const t = text.replace(/^\s+/, "");
  if (!t || !before || /\s$/.test(before) || /^[,.;:!?)]/.test(t)) return t;
  return ` ${t}`;
}
