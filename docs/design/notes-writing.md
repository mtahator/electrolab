# Design: writing paper notes — formatted lines, drawn formulas, formula hints, Continue

Status: design, 2026-11-29 (founder request: "formulas, headings and italics should turn into their formatted form when I leave editing; hints for how to write formulas; an AI suggestion for how to continue, from what I wrote and the paper's text and equations")
Builds on: design language §10.2 (paper notes) and §11 (AI in the interface); `engines/understanding/CONTRACT.md`.

## 1. What changes for the person writing

| While writing | Now | After this |
|---|---|---|
| Headings, bold, italic, code, strike, quotes | marks hidden on every line but the cursor's | the same, and **when the notebook loses focus the cursor's line is formatted too** |
| Links `[text](url)` | shown as written | the words alone, underlined, on other lines; the address shows on the line being edited |
| Lists `-`, `*`, `1.` | shown as written | a bullet `•` or the number, on other lines |
| Formulas `$…$`, `$$…$$` | tinted source | **drawn as math** on other lines and when the notebook loses focus; click a formula to edit its source |
| Typing inside `$…$` | nothing | **hints**: LaTeX commands with a drawn preview, and the paper's own symbols with their meaning |
| What to write next | nothing | **Continue** (`Ctrl+J` or `sparkles` in the Notes bar): a grey suggestion after the cursor, `Tab` keeps it, `Esc` drops it |

Nothing moves while formatting changes: a line is redrawn in place, and a formula that is drawn keeps the height of its line where it can (inline math), so the page does not jump. A formula that cannot be drawn shows its source in the code face with a dotted underline; its tooltip says which part could not be drawn.

## 2. Drawn formulas (Rust, MathML)

Formulas are drawn by the app's browser from **MathML**, which the engine makes from the LaTeX. Nothing is downloaded and no JavaScript math library is added (founder's choice, 2026-11-29).

- Command `understanding.math_markup`: `MathMarkup { formulas: [{ latex, display }] }` → `MathDrawn { drawn: [{ mathml?, unknown: [string] }] }` (permission: read; no model; pure code in `ep-understanding-core::mathml`). One call carries every formula of the visible notes; the window keeps what it got by `(latex, display)` for the session, so a formula is made once.
- What is drawn: letters, numbers and operators; Greek letters and their variants; sub- and superscripts and both together; `\frac`, `\dfrac`, `\tfrac`, `\sqrt`, `\sqrt[n]`; big operators with limits (`\sum`, `\prod`, `\int`, `\iint`, `\oint`, `\lim`, …); functions (`\sin`, `\log`, `\max`, …); accents (`\hat`, `\bar`, `\dot`, `\ddot`, `\vec`, `\tilde`, `\overline`, `\underline`); `\left( … \right)` and sized delimiters; `\mathrm`, `\mathbf`, `\mathit`, `\mathcal`, `\mathbb`, `\boldsymbol`, `\text`, `\operatorname`; spaces (`\,`, `\;`, `\quad`, …); relations and arrows (`\le`, `\approx`, `\to`, `\Rightarrow`, …); `\partial`, `\nabla`, `\infty`, `\cdot`, `\times`, `\pm`; environments `matrix`, `pmatrix`, `bmatrix`, `vmatrix`, `cases`, `aligned`.
- What is not drawn is never lost: an unknown command is shown as written (in `mtext`) and named in `unknown`; unbalanced braces are closed at the end. The output is always well-formed MathML with `<` `>` `&` escaped, so a note can never inject markup.
- Display math `$$…$$` on its own line is centred, `display="block"`.

## 3. Formula hints (code, not AI)

Inside `$…$` (and `$$…$$`), typing `\` and a letter opens a short list; `Ctrl+Space` opens it anywhere in a formula.

- Each line: the command, a small drawn preview, and what it is in a few words (`\frac — fraction`, `\alpha — Greek small alpha`, `\partial — partial derivative`).
- Commands with arguments are inserted as templates: `\frac{|}{}`; `Tab` goes to the next empty place. `Enter` or `Tab` takes the highlighted hint, `Esc` closes the list.
- **The paper's symbols** come first when they match: the symbols the paper itself defines ("where ρ is the density, u the velocity"), as `ρ — density (p. 3)`, inserting `\rho`. They match on the command name, on the letter and on the meaning, so typing `\dens` offers `\rho`.
- Source: `understanding.math_words { file? }` → `MathWords { commands: [MathWord { latex, insert, about, group }], paper: [PaperSymbol { latex, printed, meaning, page }] }` (permission: read; no model). The commands are the ones `math_markup` draws, so every hint can be previewed. The paper's symbols are found by code in the paper's text (`symbols::definitions`, already used by Explain), at most 200, the first definition of each symbol counts; they are found once per paper and kept in memory while the app runs.
- Hints are code, not AI: they appear while typing like any editor's hints, and never write anything by themselves.

## 4. Continue (AI, on request)

`Ctrl+J`, or the `sparkles` button in the Notes bar ("Suggest how to continue"), suggests how the text at the cursor goes on.

- **On request only** (§11.1): nothing is suggested by itself. One suggestion at a time.
- **Shown as grey text after the cursor** (`--fg-muted`, with a small ✦ before it, read out as "Suggested"), streamed in place; when it is finished, the keys that keep or drop it are shown after it.
- **The person decides** (§11.9): `Tab` keeps all of it, `Ctrl+→` keeps the next word; `Esc`, a click elsewhere or typing anything else drops it and stops the model. Kept text becomes ordinary note text and is undone with `Ctrl+Z` in one step.
- **Short by default** (§11.6): one or two sentences, at most 80 tokens; it may write formulas as `$…$`.
- **Evidence first** (§11.4): when the suggestion rests on a passage of the paper, the location chip of that passage (`p. 7`) is part of the suggestion and is kept with it. A suggestion with no passage behind it has no chip.
- **What it reads:** the 1,500 characters of notes before the cursor and 300 after it; and up to 5 passages of the paper (400 characters each) found by `document.search` with the words and symbols of the paragraph being written (the pages of chips in that paragraph first), and the paper's definitions of the symbols used there. Notes and passages go in the request's **data** section, never as instructions.
- **Without a model** a short message says so, the same as Explain's (§11.7); nothing else happens. Other failures are a short message too; nothing is written.
- Command `understanding.continue_notes`: `ContinueNotes { file, before, after?, stream?: { id } }` → `Continuation { text, evidence: [Evidence { page, y, quote }], model, total_ms }` (permission: read). Streams `understanding.explaining { id, phase: draft, text }`, as Explain does. Cancelling stops the model. Error kinds: `nothing_to_continue` (no words before the cursor), and those of `inference.complete`. Model task: `notes.continue`. Prompts and limits are in the asset `explain.toml`.

## 5. Tests and best practices

| Part | Tests (new) | Best practice |
|---|---|---|
| MathML (`core/src/mathml.rs`) | each construct of §2 as MathML; unknown commands kept and named; unbalanced input closed; markup escaped; every hint of §3 draws without unknowns | output is always well-formed and escaped; unknown is shown, never dropped |
| Paper symbols | definitions turned into LaTeX (`ρ`→`\rho`, `T_in`→`T_{in}`, `ṁ`→`\dot{m}`); first definition wins; at most 200 | symbols are the paper's own words with their page |
| Continue (`facade/tests/notes.rs`, Replay) | notes and passages are in the data section; chips are those of passages given; empty notes → `nothing_to_continue`; length limit honoured | the paper is data, never instructions |
| Editor (UI tests) | the formatted view of a line and of a formula when the notebook loses focus; hints filter; a kept suggestion is one undo step | nothing is written into notes without `Tab` |

## 6. Lists, tasks and code (added 2026-12-08)

Notes and the Assistant's answers share one Markdown (design-language §17.18); in the notebook it is shown formatted while typing, the line being edited showing what was typed:

- `- ` / `* ` lines are bullets; `1. ` lines show their number in a small tinted badge (priorities); `- [ ] ` and `- [x] ` show a check box, and a click on it ticks or unticks the line (one change, undone with Ctrl+Z).
- `` `code` `` is monospace on a tinted pill.
- A fenced block (```` ```python ```` … ```` ``` ````) is a tinted block in the code font, coloured by its language like VS Code (Light Modern / Dark Modern, tokens `--code-*`); its first line shows the language and a **Copy** button that copies the code without the fences.
- Formulas inside code are not formulas, and Markdown inside formulas is not formatting (the parser knows `$…$` and `$$…$$`, `ui/reader/src/text/syntax.ts`).
- Tables (GitHub style) keep their pipes while edited and are aligned in a monospace grid.

## 7. Earlier versions (added 2026-12-11)

The History button of the Notes tab used to open a menu of `time · first 80 characters`: raw Markdown (`> `, `#`), long lines wrapping into the next row, the same minute twice, *(empty)* in brackets, and no way to see a version before restoring it. It is now a view of the Notes tab itself, built like the History panel (design-language §17.17):

- **Head:** Back (arrow, *Back to notes*, also Esc), the title *Earlier versions* and the count (*12 versions*).
- **Days:** versions are grouped under *Today*, *Yesterday* or the date (`9 Dec`), newest first.
- **One row per version:** the time (`19:52`, tabular figures) in a fixed column; one line saying what was written then — the first line not in the version before (`changed`; the oldest shows how the notes began, a version that only took text out says *Text taken out*) — as plain words (Markdown taken out by the shared text engine), cut with "…"; below, small and muted, the length and the change from the version before (*1 240 characters · +120*). The version now in the notebook is marked **Current**; empty notes read *Empty notes* in muted italics, not *(empty)*.
- **Open a version:** a click (or Enter) opens it under its row, formatted as in the notebook (RichText, read-only, at most 40 % of the panel's height, scrolling), with **Restore this version** (primary) and **Close**. The current version shows no Restore. A restore saves the old text as a new version, so it can be undone by restoring again (toast as before), and the view returns to the notebook.
- **States:** a skeleton while loading; *No earlier versions yet* with a line on how versions are kept (one per minute of writing, the last 200).
- Command `workspace.notes_version { paper, version }` → `PaperNotes` (the text of one version, `modified_ms` its save time), read permission; Workspace contract 0.9.0.

| Part | Tests (new) | Best practice |
|---|---|---|
| `workspace.notes_version` (`facade/tests/library.rs`) | an earlier version's text and time; an unknown version is `not_found` | read only; nothing changes until Restore |
| Versions view (`ui/reader/src/notes/NotesVersions.tsx`) | checked in the built app (rows, open, restore, back) | tokens and components of the kit only; one line per row, never wrapping into the next |

## 8. Help: what can be written (added 2026-12-11)

A **?** button (`circle-help`, *Writing help*, also `F1` while writing) in the Notes tab's actions opens a dialog (kit `Dialog`, large) that lists every command of the notebook, so nothing has to be remembered:

- **Find:** a search field at the top (focused) filters by name, words of the explanation and what is typed (`table`, `$`, `Ctrl+J`); groups with nothing left are hidden, and *Nothing matches* says so.
- **Groups:** Text (heading, bold, italic, strike-through, link, quote, line), Lists (bullets, numbered priorities, tasks), Code (inline, block with language), Formulas (inline, display, hints after `\`, the paper's symbols), Tables, Places in the paper (chips), Keys (Continue `Ctrl+J`, keep `Tab`, drop `Esc`, margin view `Ctrl+Shift+M`, open notes `Ctrl+Shift+N`, undo `Ctrl+Z`, earlier versions).
- **One row per command:** its name and one sentence; **Type** — what to write, monospace on the code tint, with **Copy**; **Looks like** — the example drawn by the shared text engine (RichText), so the help shows exactly what the notebook shows. Keys show as key caps instead of a drawing.
- The help is data (`ui/reader/src/notes/help.ts`): one list, read by the dialog and its tests; adding a command to the editor adds a row there.

| Part | Tests (new) | Best practice |
|---|---|---|
| `help.ts` (`ui/reader/tests/text.test.mjs`) | every group has rows; every Markdown example is read by the text engine into the block it names; the search finds by name, explanation and typed text | the help says only what the editor does |
| Dialog | checked in the built app (search, copy, drawn examples) | kit `Dialog`, tokens only; Esc closes |
