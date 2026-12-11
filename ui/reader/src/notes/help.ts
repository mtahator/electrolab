// What can be written in the notebook (notes-writing §8): one list, read by the Help dialog and
// its tests. Adding a command to the editor adds a row here.

export type HelpGroup = "text" | "lists" | "code" | "formulas" | "tables" | "places" | "keys";

export const HELP_GROUPS: HelpGroup[] = ["text", "lists", "code", "formulas", "tables", "places", "keys"];

export interface HelpRow {
  group: HelpGroup;
  name: string;
  about: string;
  /** What to type: Markdown for `md`, words for `how`, key names (`+` between) for `keys`. */
  type: string;
  kind: "md" | "how" | "keys";
  /** For `md`: the block the text engine reads it into (checked by the tests). */
  block?: "h" | "p" | "list" | "quote" | "code" | "math" | "table" | "hr";
}

export const HELP: HelpRow[] = [
  // Text
  { group: "text", name: "Heading", about: "A title for a part of your notes. More # make a smaller heading (up to ######).", type: "## Method", kind: "md", block: "h" },
  { group: "text", name: "Bold", about: "Words that stand out.", type: "The **loss** is small.", kind: "md", block: "p" },
  { group: "text", name: "Italic", about: "A softer emphasis, or a name.", type: "As *Raissi et al.* show.", kind: "md", block: "p" },
  { group: "text", name: "Strike-through", about: "Words you crossed out but keep.", type: "The ~~first~~ second try.", kind: "md", block: "p" },
  { group: "text", name: "Link", about: "Words that open a web page.", type: "See [the code](https://github.com).", kind: "md", block: "p" },
  { group: "text", name: "Quote", about: "Words from somewhere else, set apart.", type: "> Physics is in the loss.", kind: "md", block: "quote" },
  { group: "text", name: "Line", about: "A line across, between parts.", type: "---", kind: "md", block: "hr" },
  // Lists
  { group: "lists", name: "Bullets", about: "Points in no order. Enter starts the next one; Enter on an empty point ends the list.", type: "- Data\n- Model\n- Loss", kind: "md", block: "list" },
  { group: "lists", name: "Numbered (priorities)", about: "Points in order; each number shows in a small badge.", type: "1. Read the method\n2. Check the results", kind: "md", block: "list" },
  { group: "lists", name: "Tasks", about: "A box to tick. Click the box in the notebook to tick or untick it.", type: "- [ ] Rerun the model\n- [x] Read section 3", kind: "md", block: "list" },
  // Code
  { group: "code", name: "Inline code", about: "A name, command or value in code type; click it in an answer to copy it.", type: "Run `pip install torch` first.", kind: "md", block: "p" },
  { group: "code", name: "Code block", about: "Several lines of code, coloured by their language (python, js, rust, sql, latex…), with Copy.", type: "```python\nloss = data + 0.1 * physics\n```", kind: "md", block: "code" },
  // Formulas
  { group: "formulas", name: "Formula in a line", about: "LaTeX between single dollars, drawn once you leave the line.", type: "The reward is $r_t = \\frac{1}{2} \\alpha^2$.", kind: "md", block: "p" },
  { group: "formulas", name: "Formula on its own line", about: "LaTeX between double dollars, drawn large and centred.", type: "$$\\sum_{i=1}^{n} x_i^2$$", kind: "md", block: "math" },
  { group: "formulas", name: "Formula hints", about: "Inside a formula, type \\ and a few letters: a list of commands shows, drawn. Enter fills one in; Tab moves to its next place.", type: "$\\fr  →  \\frac{a}{b}", kind: "how" },
  { group: "formulas", name: "The paper's symbols", about: "In the hints, the symbols this paper defines come first, with their meaning and page.", type: "$\\rho  →  ρ (density, p. 3)", kind: "how" },
  // Tables
  { group: "tables", name: "Table", about: "Columns between |; the second line sets them apart (: on a side aligns the column).", type: "| Model | Error |\n|---|---:|\n| PINN | 0.12 |\n| LSTM | 0.30 |", kind: "md", block: "table" },
  // Places in the paper
  { group: "places", name: "Add to notes", about: "Select text in the paper and choose Add to notes: the quote comes in with a chip that goes back to its place.", type: "Select text  →  Add to notes", kind: "how" },
  { group: "places", name: "Go to a place", about: "Click a page chip (p. 3) in your notes to go to that place in the paper.", type: "Click  p. 3", kind: "how" },
  // Keys
  { group: "keys", name: "Continue writing", about: "The AI suggests how to go on, in grey, from your notes and the paper.", type: "Ctrl+J", kind: "keys" },
  { group: "keys", name: "Keep the suggestion", about: "Writes the grey suggestion into your notes, with a chip to the paper.", type: "Tab", kind: "keys" },
  { group: "keys", name: "Drop the suggestion", about: "Takes the grey suggestion away; nothing is written.", type: "Esc", kind: "keys" },
  { group: "keys", name: "Undo, redo", about: "Takes back the last change, or brings it again.", type: "Ctrl+Z", kind: "keys" },
  { group: "keys", name: "Notes in the margin", about: "Shows sticky notes beside the page.", type: "Ctrl+Shift+M", kind: "keys" },
  { group: "keys", name: "Open or close notes", about: "Shows this Notes tab.", type: "Ctrl+Shift+N", kind: "keys" },
  { group: "keys", name: "This help", about: "Opens this list while you write.", type: "F1", kind: "keys" },
];

/** Rows whose name, explanation or typed text hold every word of `query` (any case). */
export function findHelp(query: string, rows: HelpRow[] = HELP): HelpRow[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return rows;
  return rows.filter((r) => {
    const hay = `${r.name} ${r.about} ${r.type}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}
