// End-to-end check of writing notes (docs/design/notes-writing.md) on the real, built app.
//
//   node e2e/notes.mjs <reader.exe> <scratch-dir> <out-dir>
//
// Typed with real key events: a heading, bold words, a link, a list and formulas are formatted
// once the cursor leaves their line (formulas drawn as MathML); a formula hint shows after a
// backslash inside `$…$` and fills in its places. Numbered items show badges, tasks show boxes a
// click ticks, inline code is a pill and a fenced block is coloured under a header with Copy
// (§6). F1 opens the writing help, which finds and draws commands (§8). Earlier versions are listed by day, opened formatted and restored (§7). Continue (Ctrl+J): without a model it says what
// is missing and writes nothing; with a model (EP_LLM_DIR) the suggestion streams in grey, Esc
// drops it, Tab keeps it with a chip to the paper.

import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { launch as launchApp, sleep } from "./lib.mjs";

const [exe, scratch, out] = process.argv.slice(2);
const root = resolve(import.meta.dirname, "..");
const paper = join(root, ".fixtures/papers/arxiv-2111.12066v2.pdf");
const llm = process.env.EP_LLM_DIR;
const report = {};
const failures = [];
const check = (name, ok, detail) => {
  report[name] = { ok, ...detail };
  if (!ok) failures.push(name);
};
mkdirSync(out, { recursive: true });

async function open(name, port) {
  const data = join(scratch, name);
  const webview = join(scratch, `${name}-webview`);
  rmSync(data, { recursive: true, force: true });
  rmSync(webview, { recursive: true, force: true });
  const s = await launchApp({ exe, args: [paper], data, webview, port, out, consoleLog: [] });
  await s.until(`document.querySelectorAll(".pane.focused .text-layer span[data-page]").length > 50 ? true : null`, 30000);
  await s.key("n", { ctrl: true, shift: true });
  await s.until(`document.querySelector(".side.right .notes-editor .cm-content")`, 10000);
  await s.js(`document.querySelector(".side.right .notes-editor .cm-content").focus()`);
  return s;
}

const KEYS = { Enter: 13, Tab: 9, Escape: 27, ArrowUp: 38, ArrowDown: 40, End: 35, Home: 36, j: 74 };
/** A real key press (ctrl: Ctrl held). */
async function press(s, key, ctrl = false) {
  const code = KEYS[key];
  const base = { key, code: key.length === 1 ? `Key${key.toUpperCase()}` : key, windowsVirtualKeyCode: code, modifiers: ctrl ? 2 : 0 };
  await s.send("Input.dispatchKeyEvent", { type: "rawKeyDown", ...base });
  await s.send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
}
const type = (s, text) => s.send("Input.insertText", { text });
const editor = `document.querySelector(".side.right .notes-editor")`;
const doc = (s) => s.js(`(async () => { const call = (command, input) => window.__TAURI_INTERNALS__.invoke("bus_call", { command, input, deadlineMs: null, approved: [] }); const p = (await call("workspace.list_papers", {}))[0]; return (await call("workspace.get_notes", { paper: p.id })).text; })()`);

// ---- formatting, formulas, hints (no model) ------------------------------------------------------
delete process.env.EP_LLM_DIR;
{
  const s = await open("notes-none", 9360);
  try {
    for (const line of ["# Reading notes", "The **reward** is $r_t = \\frac{1}{2} \\alpha^2$ here.", "$$\\sum_{i=1}^{n} x_i \\foo$$", "- see [the code](https://example.org)"]) {
      await type(s, line);
      await press(s, "Enter");
    }
    // An empty list item ends the list.
    await press(s, "Enter");
    await type(s, "Last line");
    const drawn = await s.until(`${editor}.querySelectorAll(".cm-math-drawn math").length === 2 ? true : null`, 8000);
    const shown = await s.js(`(() => {
      const e = ${editor};
      const lines = [...e.querySelectorAll(".cm-line")].map((l) => l.textContent);
      return {
        lines,
        frac: !!e.querySelector(".cm-math-drawn mfrac"),
        display: !!e.querySelector(".cm-math-display math[display=block]"),
        unknown: e.querySelector(".cm-math-unknown")?.dataset.tip ?? null,
        bullet: !!e.querySelector(".cm-bullet"),
        link: e.querySelector(".cm-link-words")?.textContent ?? null,
      };
    })()`);
    const l = shown.lines ?? [];
    check("formatted_when_the_line_is_left", !!drawn && l[0] === "Reading notes" && l[1]?.startsWith("The reward is") && !l[1].includes("$") && shown.frac && shown.display && shown.bullet && shown.link === "the code" && l[3] === "• see the code" && /Not drawn: \\foo/.test(shown.unknown ?? ""),
      shown,
    );
    // Back on the formula's line: it is shown as typed.
    await press(s, "Home", true);
    await press(s, "ArrowDown");
    const typed = await s.until(`[...${editor}.querySelectorAll(".cm-line")][1].textContent.includes("\\\\frac") ? true : null`, 3000);
    check("the_line_being_edited_shows_what_was_typed", !!typed);
    await s.shot("notes-formatted.png");

    // A hint after a backslash inside a formula; Enter fills it in, its places come after.
    await press(s, "End", true);
    await press(s, "Enter");
    await type(s, "Then $\\fr");
    const hint = await s.until(`(() => { const h = [...document.querySelectorAll(".cm-tooltip-autocomplete li .cm-completionLabel")].map((x) => x.textContent); return h.length ? h.slice(0, 8) : null; })()`, 8000);
    const preview = await s.js(`!!document.querySelector(".cm-tooltip-autocomplete .cm-hint-preview math")`);
    await s.shot("notes-hint.png");
    await press(s, "Enter");
    await type(s, "a");
    await press(s, "Tab");
    await type(s, "b");
    await sleep(1200);
    const text = await doc(s);
    check("formula_hint_fills_its_places", (hint ?? [])[0] === "\\frac" && preview && /Then \$\\frac\{a\}\{b\}/.test(text ?? ""), { hint: hint?.slice(0, 5), preview, text: text?.slice(-40) });

    // Continue without a model: says so, writes nothing.
    const before = await doc(s);
    await press(s, "j", true);
    const says = await s.until(`document.querySelector(".ep-toast span")?.textContent ?? null`, 8000);
    await sleep(500);
    check("continue_without_a_model_says_so", /No language model/.test(says ?? "") && !(await s.js(`!!${editor}.querySelector(".cm-ghost")`)) && (await doc(s)) === before, { says });

    // Lists, tasks and code (notes-writing §6): numbers in badges, tasks as boxes a click ticks,
    // inline code as a pill, a fenced block coloured by its language under a header with Copy.
    await press(s, "End", true);
    await press(s, "Enter");
    await press(s, "Enter");
    for (const step of ["1. First", "Enter", "Second", "Enter", "Enter", "- [ ] Read the paper", "Enter", "Write notes", "Enter", "Enter", "Use `pip install` now.", "Enter", "```python", "Enter", "total = 1 + 2  # sum", "Enter", "```", "Enter", "After code"]) {
      if (step === "Enter") await press(s, "Enter");
      else await type(s, step);
    }
    await sleep(800);
    const lists = await s.js(`(() => {
      const e = ${editor};
      const head = e.querySelector(".cm-code-head");
      return {
        badges: [...e.querySelectorAll(".cm-badge")].map((b) => b.textContent),
        tasks: e.querySelectorAll(".cm-task").length,
        pill: e.querySelector(".cm-inline-code")?.textContent ?? null,
        head: head?.textContent ?? null,
        coloured: [...e.querySelectorAll(".cm-code-line [class*=tok-]")].map((x) => x.className),
        codeLines: e.querySelectorAll(".cm-code-line").length,
      };
    })()`);
    await s.shot("notes-lists-code.png");
    await s.js(`${editor}.querySelector(".cm-task")?.dispatchEvent(new MouseEvent("click", { bubbles: true }))`);
    await sleep(1200);
    const ticked = await doc(s);
    check("lists_tasks_and_code_formatted_and_a_task_ticks", lists.badges.join() === "1,2" && lists.tasks === 2 && lists.pill === "pip install" && /python/.test(lists.head ?? "") && /Copy/.test(lists.head ?? "") && lists.coloured.some((c) => /tok-number|tok-comment/.test(c)) && lists.codeLines === 3 && /- \[x\] Read the paper/.test(ticked ?? ""), { lists, ticked: ticked?.slice(-140) });

    // Writing help (§8): F1 in the notes opens it; a search finds the table, drawn as a table.
    await press(s, "F1");
    const helpOpen = await s.until(`document.querySelectorAll(".nh-row").length > 15 ? document.querySelectorAll(".nh-row").length : null`, 5000);
    await s.shot("notes-help.png");
    await type(s, "table");
    const helped = await s.until(`(() => { const r = [...document.querySelectorAll(".nh-row")]; return r.length && r.length < 5 ? { rows: r.map((x) => x.querySelector(".nh-name").textContent), drawn: !!document.querySelector(".nh-drawn .rt-table"), focused: document.activeElement?.classList.contains("nh-find") } : null; })()`, 5000);
    await press(s, "Escape");
    const helpClosed = await s.until(`document.querySelector(".nh") ? null : true`, 3000);
    check("writing_help_opens_with_f1_finds_and_draws_examples", helpOpen > 15 && helped?.rows.includes("Table") && helped.drawn && helped.focused && helpClosed === true, { helpOpen, helped });

    // Earlier versions (§7): a minute later more words make a second version; the view lists
    // both under Today as plain words, opens one formatted, and Restore brings it back.
    await sleep(61000);
    await press(s, "End", true);
    await type(s, " and more");
    await sleep(1500);
    await s.js(`document.querySelector(".side.right .notes-actions button[aria-label='Earlier versions']").click()`);
    const rows = await s.until(`(() => { const r = [...document.querySelectorAll(".side.right .nv-row")]; return r.length >= 2 ? { day: document.querySelector(".nv-day-name")?.textContent, count: document.querySelector(".nv-count")?.textContent, rows: r.map((x) => ({ time: x.querySelector(".nv-time")?.textContent, text: x.querySelector(".nv-text")?.textContent, meta: x.querySelector(".nv-meta")?.textContent, current: !!x.querySelector(".nv-current"), height: Math.round(x.getBoundingClientRect().height) })) } : null; })()`, 8000);
    await s.shot("notes-versions.png");
    await s.js(`document.querySelectorAll(".side.right .nv-row")[1].click()`);
    const opened = await s.until(`(() => { const o = document.querySelector(".nv-item.open .nv-preview .rich-text"); return o ? { heading: o.querySelector("[role=heading]")?.textContent ?? null, restore: [...document.querySelectorAll(".nv-item.open .nv-actions button")].map((b) => b.textContent) } : null; })()`, 8000);
    await s.shot("notes-version-open.png");
    const older = await doc(s);
    await s.js(`[...document.querySelectorAll(".nv-item.open .nv-actions button")].find((b) => /Restore/.test(b.textContent)).click()`);
    const back = await s.until(`document.querySelector(".side.right .nv") ? null : document.querySelector(".side.right .notes-editor .cm-content") ? true : null`, 8000);
    await sleep(1200);
    const restored = await doc(s);
    const r0 = rows?.rows ?? [];
    check("earlier_versions_listed_by_day_opened_and_restored",
      rows?.day === "Today" && /^\d+ versions$/.test(rows?.count ?? "") && r0[0]?.current && !r0[1]?.current && /^\d\d:\d\d$/.test(r0[0]?.time ?? "") && r0[0]?.text === "After code and more" && r0.at(-1)?.text === "Reading notes" && /characters/.test(r0[0]?.meta ?? "") && /\+\d/.test(r0[0]?.meta ?? "") && r0.every((x) => x.height < 70) &&
        opened?.heading === "Reading notes" && opened.restore.some((b) => /Restore this version/.test(b)) && back === true && older.endsWith(" and more") && !restored.endsWith(" and more"),
      { rows, opened, restored: restored?.slice(-60) },
    );
  } finally {
    s.app.kill();
  }
}

// ---- Continue with a model ------------------------------------------------------------------------
if (llm) {
  process.env.EP_LLM_DIR = llm;
  const s = await open("notes-model", 9361);
  try {
    await type(s, "This paper plans with a Markov Decision Process, and the agent");
    await sleep(1500);
    const t0 = Date.now();
    await press(s, "j", true);
    const waiting = await s.until(`${editor}.querySelector(".cm-ghost") ? true : null`, 2000);
    const first = await s.until(`(${editor}.querySelector(".cm-ghost")?.textContent ?? "").replace(/^✦/, "").replace("Thinking…", "").trim().length > 3 ? true : null`, 120000);
    const firstMs = Date.now() - t0;
    await press(s, "Escape");
    const dropped = (await s.until(`${editor}.querySelector(".cm-ghost") ? null : true`, 2000)) === true;
    const kept0 = await doc(s);
    await press(s, "j", true);
    const done = await s.until(`${editor}.querySelector(".cm-ghost-keys") ? true : null`, 120000);
    const suggested = await s.js(`${editor}.querySelector(".cm-ghost").textContent`);
    await s.shot("notes-continue.png");
    await press(s, "Tab");
    await sleep(1200);
    const kept = await doc(s);
    check("continue_suggests_then_keeps_on_tab", !!waiting && !!first && dropped && !!done && kept0.endsWith("the agent") && kept.length > kept0.length + 10 && /\(loc:\d+\/\d+\)$/.test(kept.trim()), { firstMs, suggested, kept: kept.slice(kept0.length) });
  } finally {
    s.app.kill();
  }
}

writeFileSync(join(out, "notes.json"), JSON.stringify(report, null, 2));
console.log(JSON.stringify(report, null, 2));
console.log(failures.length === 0 ? "PASS" : `FAIL: ${failures.join(", ")}`);
process.exit(failures.length === 0 ? 0 : 1);
