// End-to-end check of a paper's history (P1.M6.PRV.1–2, design language §17.17), without a model.
//
//   node e2e/history.mjs <reader.exe> <scratch-dir> <out-dir>
//
// A question asked of the paper and a highlight the person makes are kept; the History panel lists
// them newest first with their places; a correction is kept beside the original; an entry is
// deleted after the person confirms.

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
  // A highlight made the way a person makes it.
  await s.js(`(() => { const w = [...document.querySelectorAll(".pane.focused .page[data-page='1'] .text-layer span[data-page]")].filter((e) => e.textContent.trim().length > 3).slice(20, 24);
    const r = document.createRange(); r.setStartBefore(w[0]); r.setEndAfter(w.at(-1)); const g = getSelection(); g.removeAllRanges(); g.addRange(r);
    document.querySelector(".pane.focused .scroller").dispatchEvent(new MouseEvent("mouseup", { bubbles: true })); })()`);
  await s.until(`document.querySelector(".selection-bar") ? true : null`, 4000);
  await s.js(`document.querySelectorAll(".selection-bar .ep-swatch")[0].click()`);
  await s.until(`document.querySelectorAll(".pane.focused .annot-layer polygon.hl").length || null`, 5000);
  await s.js("getSelection().removeAllRanges()");

  // The History panel lists both, newest first.
  await s.js(`(() => { if (!document.querySelector(".side.left")) document.querySelector('.topbar [aria-label^="Side panel"]').click(); })()`);
  await s.until(`document.querySelector('.side.left [role="tab"][aria-label^="History"]') ? true : null`, 4000);
  await click('.side.left [role="tab"][aria-label^="History"]');
  const listed = await s.until(
    `(() => { const r = [...document.querySelectorAll(".history-entry")]; return r.length >= 2 ? r.map((e) => ({ kind: e.dataset.kind, text: e.querySelector(".history-text")?.textContent ?? "" })) : null; })()`,
    15000,
  );
  await s.shot("history-panel.png");
  const newestFirst = listed?.[0]?.kind === "annotation" && /added highlight on p\. 1/.test(listed[0].text) && listed.some((e) => e.kind === "question" && /architecture/.test(e.text));
  check("question_and_highlight_listed_newest_first", newestFirst, { listed });

  // Corrected: kept beside the original.
  await s.js(`[...document.querySelectorAll(".history-entry")].find((e) => e.dataset.kind === "question").querySelector('[aria-label="Correct"]').click()`);
  await s.until(`document.querySelector(".history-edit") ? true : null`, 3000);
  await s.js(`(() => { const t = document.querySelector(".history-edit"); t.value = "Which network do they begin with?"; t.dispatchEvent(new InputEvent("input", { bubbles: true })); })()`);
  await click(".history-entry button", "Save");
  const corrected = await s.until(`document.querySelector(".history-edited")?.parentElement.textContent ?? null`, 5000);
  const original = await s.js(`document.querySelector(".history-original")?.textContent ?? ""`);
  check("correction_kept_beside_the_original", /begin with/.test(corrected ?? "") && /architecture/.test(original), { corrected, original });

  // Deleted after the person confirms.
  const before = await s.js(`document.querySelectorAll(".history-entry").length`);
  await s.js(`document.querySelector(".history-entry .history-actions [aria-label='Delete']").click()`);
  const asked = await s.until(`document.querySelector(".ep-dialog")?.textContent ?? null`, 5000);
  await click(".ep-dialog button", "Delete");
  const gone = await s.until(`document.querySelectorAll(".history-entry").length === ${before - 1} ? true : null`, 5000);
  const after = gone ? before - 1 : null;
  await sleep(200);
  const kept = await s.call("knowledge.history", { paper: p.id });
  await s.shot("history-deleted.png");
  check("entry_deleted_after_confirming", /Delete this entry/.test(asked ?? "") && after === before - 1 && kept.length === before - 1, { asked, before, after, kept: kept.length });
} finally {
  s.app.kill();
}

writeFileSync(join(out, "history.json"), JSON.stringify(report, null, 2));
console.log(JSON.stringify(report, null, 2));
console.log(failures.length === 0 ? "PASS" : `FAIL: ${failures.join(", ")}`);
process.exit(failures.length === 0 ? 0 : 1);
