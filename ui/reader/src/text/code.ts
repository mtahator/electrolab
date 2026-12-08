// Code coloured by its language like VS Code (design-language §17.18): the grammar of the fence's
// language (or the guessed one) is loaded the first time a block uses it, from
// `@codemirror/language-data`; tokens get `tok-*` classes that the `--code-*` colours style.

import { LanguageDescription } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { classHighlighter, highlightTree } from "@lezer/highlight";

import { guessLanguage } from "./guess";

/** A run of code and its token classes (empty: plain). */
export interface Run {
  text: string;
  cls: string;
}

const ALIASES: Record<string, string> = { py: "python", js: "javascript", ts: "typescript", sh: "shell", bash: "shell", zsh: "shell", cpp: "c++", rs: "rust", tex: "latex", yml: "yaml" };

/** The language a block is coloured as: its fence's, else the guessed one. */
export function languageOf(fence: string, code: string): LanguageDescription | null {
  const name = (fence.trim().toLowerCase() || guessLanguage(code)).replace(/^\{?\.?/, "").replace(/\}$/, "");
  if (!name) return null;
  return LanguageDescription.matchLanguageName(languages, ALIASES[name] ?? name, true);
}

/** The code in runs with their classes; `null` when the language is not known. */
export async function highlight(code: string, lang: LanguageDescription): Promise<Run[]> {
  const support = lang.support ?? (await lang.load());
  const tree = support.language.parser.parse(code);
  const out: Run[] = [];
  let pos = 0;
  highlightTree(tree, classHighlighter, (from, to, cls) => {
    if (from > pos) out.push({ text: code.slice(pos, from), cls: "" });
    out.push({ text: code.slice(from, to), cls });
    pos = to;
  });
  if (pos < code.length) out.push({ text: code.slice(pos), cls: "" });
  return out;
}
