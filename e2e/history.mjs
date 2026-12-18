// End-to-end check of a paper's history (P1.M6.PRV.1–2, design language §17.17), without a model.
//
//   node e2e/history.mjs <reader.exe> <scratch-dir> <out-dir>
//
// Design history-2026-12-14. Highlights the person makes are steps, oldest first, the state marked;
// a click on a step shows its highlight; *Back to here* and a new highlight make a branch, and the
// other branch is still there to go back to; a step is marked. What AI said is listed apart: a
// question opens its chat, a correction is kept beside the original, and nothing is deleted.

import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { launch as launchApp, sleep } from "./lib.mjs";

const [exe, scratch, out] = process.argv.slice(2);
const root = resolve(import.meta.dirname, "..");
const paper = join(root, ".fixtures/papers/arxiv-2111.12066v2.pdf");
const report = {};
const failures = [];
const check = (name, ok, detail) => {
  report[name] = { ok, ...detail };
  if (!ok) failures.push(name);
};
mkdirSync(out, { recursive: true });

delete process.env.EP_LLM_DIR;
const data = join(scratch, "history");
const webview = join(scratch, "history-webview");
rmSync(data, { recursive: true, force: true });
rmSync(webview, { recursive: true, force: true });
const s = await launchApp({ exe, args: [paper], data, webview, port: 9372, out, consoleLog: [] });
const click = (sel, text) =>
  s.js(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(sel)})].find((x) => ${text ? `x.textContent.includes(${JSON.stringify(text)})` : "true"}); e?.click(); return !!e; })()`);

try {
  await s.until(`document.querySelectorAll(".pane.focused .page[data-page='1'] .text-layer span").length > 50`, 30000);
  const [p] = await s.call("workspace.list_papers", {});
  // A question (without a model the turn keeps the question and the passages found).
  await s.until(`(async () => { const l = await window.__TAURI_INTERNALS__.invoke("bus_call", { command: "knowledge.index_status", input: { scope: null }, deadlineMs: null, approved: [] }); return l?.[0]?.passages > 5 ? true : null; })()`, 90000);
  await s.call("knowledge.paper_chat", { scope: { papers: [p.id] }, question: "Which architecture do the authors start from?", outside: false });
  // Highlights made the way a person makes them.
  const highlight = async (from) => {
    await s.js(`(() => { const w = [...document.querySelectorAll(".pane.focused .page[data-page='1'] .text-layer span[data-page]")].filter((e) => e.textContent.trim().length > 3).slice(${from}, ${from + 4});
      const r = document.createRange(); r.setStartBefore(w[0]); r.setEndAfter(w.at(-1)); const g = getSelection(); g.removeAllRanges(); g.addRange(r);
      document.querySelector(".pane.focused .scroller").dispatchEvent(new MouseEvent("mouseup", { bubbles: true })); })()`);
    await s.until(`document.querySelector(".selection-bar") ? true : null`, 4000);
    const before = await s.js(`document.querySelectorAll(".pane.focused .annot-layer g[data-kind='highlight']").length`);
    await s.js(`document.querySelectorAll(".selection-bar .ep-swatch")[0].click()`);
    await s.until(`document.querySelectorAll(".pane.focused .annot-layer g[data-kind='highlight']").length > ${before} || null`, 5000);
    await s.js("getSelection().removeAllRanges()");
  };
  const marks = () => s.js(`document.querySelectorAll(".pane.focused .annot-layer g[data-kind='highlight']").length`);
  await highlight(20);
  await highlight(40);

  // The History panel: Edits, oldest first, the last step the state.
  await s.js(`(() => { if (!document.querySelector(".side.left")) document.querySelector('.topbar [aria-label^="Side panel"]').click(); })()`);
  await s.until(`document.querySelector('.side.left [role="tab"][aria-label^="History"]') ? true : null`, 4000);
  await click('.side.left [role="tab"][aria-label^="History"]');
  const rows = `[...document.querySelectorAll(".history-step")].map((e) => ({ state: e.dataset.state, title: e.querySelector(".history-step-title")?.textContent ?? "", meta: e.querySelector(".history-step-text > .muted:last-child")?.textContent ?? "" }))`;
  const listed = await s.until(`(() => { const r = ${rows}; return r.length >= 3 ? r : null; })()`, 15000);
  await s.shot("history-steps.png");
  check("edits_are_steps_oldest_first", listed?.length === 3 && /Opened/.test(listed[0].title) && listed[1].title === "Highlight added" && /p\. 1 ·/.test(listed[1].meta) && listed[2].state === "current" && listed[1].state === "done", { listed });

  // A click on a step shows its highlight.
  const firstId = (await s.call("document.annotations_history", { paper: p.id })).steps[0].id;
  await s.js(`document.querySelectorAll(".history-step .history-step-main")[1].click()`);
  const shown = await s.until(`document.querySelector(".pane.focused .annot-layer g.picked")?.dataset.annotation ?? null`, 5000).catch(() => null);
  check("a_step_shows_its_annotation", shown === firstId, { shown, firstId });
  await s.key("Escape");

  // Back to the first step, then a new highlight: a branch; the second highlight is not lost.
  await s.js(`document.querySelectorAll(".history-step")[1].querySelector('[aria-label^="Back to here"]').click()`);
  const back = await s.until(`(() => { const r = ${rows}; return r[1]?.state === "current" && r[2]?.state === "after" ? r : null; })()`, 5000).catch(() => null);
  const afterBack = await marks();
  await highlight(60);
  const tree = await s.call("document.annotations_history", { paper: p.id });
  const chip = await s.until(`document.querySelector(".history-branch-chip")?.textContent ?? null`, 5000).catch(() => null);
  await s.shot("history-branch.png");
  await click(".history-branch-chip");
  await s.until(`document.querySelector(".history-branch") ? true : null`, 3000);
  await click(".history-branch");
  const other = await s.until(`(() => { const r = ${rows}; return r.length === 3 && r[2].state === "current" ? r : null; })()`, 5000).catch(() => null);
  const onOther = await marks();
  const parents = tree.steps.map((x) => [x.step, x.parent]);
  check("back_then_on_makes_a_branch_and_nothing_is_lost", !!back && afterBack === 1 && JSON.stringify(parents) === "[[1,0],[2,1],[3,1]]" && /1 other branch/.test(chip ?? "") && !!other && onOther === 2 && (await s.call("document.annotations_history", { paper: p.id })).head === 2, { back, afterBack, parents, chip, other, onOther });

  // A mark on the step it is at.
  await s.js(`document.querySelector('.history-step[data-state="current"] [aria-label="Mark this step"]').click()`);
  await s.until(`document.querySelector(".history-name input") ? true : null`, 3000);
  await s.js(`(() => { const i = document.querySelector(".history-name input"); i.value = "Two highlights"; i.dispatchEvent(new InputEvent("input", { bubbles: true })); })()`);
  await click(".history-name button", "Save");
  const marked = await s.until(`document.querySelector(".history-mark")?.textContent ?? null`, 5000).catch(() => null);
  check("a_step_is_marked", /Two highlights/.test(marked ?? ""), { marked });

  // AI: the question, with no Delete; a correction is kept beside the original; a click opens the chat.
  await click(".history-parts [role=radio]", "AI");
  const entries = await s.until(`(() => { const r = [...document.querySelectorAll(".history-entry")]; return r.length ? r.map((e) => ({ kind: e.dataset.kind, text: e.querySelector(".history-text")?.textContent ?? "" })) : null; })()`, 10000).catch(() => null);
  const noDelete = await s.js(`!document.querySelector('.history-panel [aria-label="Delete"], .history-panel [aria-label^="Delete"]')`);
  await s.shot("history-ai.png");
  await s.js(`[...document.querySelectorAll(".history-entry")].find((e) => e.dataset.kind === "question").querySelector('[aria-label="Correct"]').click()`);
  await s.until(`document.querySelector(".history-edit") ? true : null`, 3000);
  await s.js(`(() => { const t = document.querySelector(".history-edit"); t.value = "Which network do they begin with?"; t.dispatchEvent(new InputEvent("input", { bubbles: true })); })()`);
  await click(".history-entry button", "Save");
  const corrected = await s.until(`document.querySelector(".history-edited")?.parentElement.textContent ?? null`, 5000);
  const original = await s.js(`document.querySelector(".history-original")?.textContent ?? ""`);
  check("ai_entries_apart_corrected_never_deleted", entries?.some((e) => e.kind === "question" && /architecture/.test(e.text)) && !entries.some((e) => e.kind === "annotation") && noDelete && /begin with/.test(corrected ?? "") && /architecture/.test(original), { entries, noDelete, corrected, original });
  await s.js(`[...document.querySelectorAll(".history-entry")].find((e) => e.dataset.kind === "question").querySelector(".history-open").click()`);
  const opened = await s.until(`(() => { const t = [...document.querySelectorAll(".side.right .chat-turn")].map((e) => e.textContent).join(" "); return /architecture/.test(t) ? true : null; })()`, 8000).catch(() => null);
  await s.shot("history-opens-chat.png");
  check("a_question_opens_its_chat", !!opened, { opened });
} finally {
  s.app.kill();
}

writeFileSync(join(out, "history.json"), JSON.stringify(report, null, 2));
console.log(JSON.stringify(report, null, 2));
console.log(failures.length === 0 ? "PASS" : `FAIL: ${failures.join(", ")}`);
process.exit(failures.length === 0 ? 0 : 1);
