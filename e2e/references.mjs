// End-to-end check of references (P1.M6.UI.4–7, design language §17.15), with recorded scholarly
// sources (`EP_SCHOLAR_REPLAY`): nothing reaches the network.
//
//   node e2e/references.mjs <reader.exe> <scratch-dir> <out-dir>
//
// The references panel lists the paper's references from the paper alone and asks nothing online;
// after the person allows it, an entry is looked up (abstract, DOI), papers citing it are listed, a
// citation marker shows the card, and Settings lists every request.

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

process.env.EP_SCHOLAR_REPLAY = join(root, "fixtures/replay/scholar");
delete process.env.EP_LLM_DIR;
const data = join(scratch, "references");
const webview = join(scratch, "references-webview");
rmSync(data, { recursive: true, force: true });
rmSync(webview, { recursive: true, force: true });
const s = await launchApp({ exe, args: [paper], data, webview, port: 9370, out, consoleLog: [] });
const click = (sel, text) =>
  s.js(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(sel)})].find((x) => ${text ? `x.textContent.includes(${JSON.stringify(text)})` : "true"}); e?.click(); return !!e; })()`);
const log = () => s.call("knowledge.network_log", { limit: 100 });

try {
  await s.until(`document.querySelector(".pane.focused img.page-canvas")`, 20000);
  // The references panel, from the paper alone.
  await s.js(`(() => { if (!document.querySelector(".side.left")) document.querySelector('.topbar [aria-label^="Side panel"]').click(); })()`);
  await s.until(`document.querySelector('.side.left [role="tab"][aria-label^="References"]') ? true : null`, 4000);
  await click('.side.left [role="tab"][aria-label^="References"]');
  const rows = await s.until(`document.querySelectorAll(".refs-list > li").length > 10 ? document.querySelectorAll(".refs-list > li").length : null`, 20000);
  const asked = await log();
  await s.shot("references-panel.png");
  check("references_listed_offline_and_nothing_asked", !!rows && asked?.length === 0, { rows, asked: asked?.length });

  // One entry: shown as printed, with an offer to look it up.
  await click(".refs-list .work-row", "Raissi");
  const offer = await s.until(`(() => { const w = document.querySelector(".refs-list li.open .work"); return w && /Look up online/.test(w.textContent) ? w.textContent : null; })()`, 5000);
  check("entry_offers_a_look_up", !!offer, { offer: offer?.slice(0, 120) });

  // Allowed: looked up from the recorded sources.
  await click(".refs-list li.open .work .link-button", "Look up online");
  const found = await s.until(`document.querySelector(".refs-list li.open .work-abstract")?.textContent ?? null`, 10000);
  const setting = await s.call("knowledge.network_setting", null);
  const doi = await s.js(`[...document.querySelectorAll(".refs-list li.open .work-links button")].some((b) => b.textContent.trim() === "DOI")`);
  await s.shot("references-looked-up.png");
  check("allowed_then_looked_up", setting?.allowed === true && /physics-informed/i.test(found ?? "") && doi, { found: found?.slice(0, 80), setting });

  // Papers citing it.
  await click('.refs-list li.open .work-actions [aria-label^="Papers citing it"]');
  const citing = await s.until(`document.querySelector(".refs-list li.open .work-list .work-row-title")?.textContent ?? null`, 10000);
  check("papers_citing_it", /Thermal Modeling of Buildings/i.test(citing ?? ""), { citing });

  // A citation marker shows the card with what is known of the work.
  await click(".side.left .ep-panel [aria-label^='Close'], .side.left [aria-label^='Close']");
  await sleep(300);
  const markers = await s.until(`document.querySelectorAll(".pane.focused .mention.citation").length || null`, 20000);
  await s.js(`[...document.querySelectorAll(".pane.focused .mention.citation")][0]?.click()`);
  const card = await s.until(`document.querySelector(".peek .work .work-title, .peek .ref-choices .work-row-title")?.textContent ?? null`, 10000);
  await s.shot("references-card.png");
  check("citation_marker_shows_the_card", !!markers && !!card, { markers, card });
  await s.key("Escape");

  // Where a term is used (KNO.9): a selected abbreviation, its written-out form, pages, definitions first.
  const selected = await s.js(`(() => { const w = [...document.querySelectorAll(".pane.focused .text-layer span[data-page]")].find((e) => /\\bMPCs?\\b/.test(e.textContent) && e.getBoundingClientRect().top > 80);
    if (!w) return false; w.scrollIntoView({ block: "center" }); const n = w.firstChild; const i = n.textContent.search(/\\bMPC/);
    const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + 3); const g = getSelection(); g.removeAllRanges(); g.addRange(r);
    document.querySelector(".pane.focused .scroller").dispatchEvent(new MouseEvent("mouseup", { bubbles: true })); return true; })()`);
  await s.until(`document.querySelector(".selection-bar") ? true : null`, 4000);
  await click('.selection-bar [aria-label^="Where is it used"]');
  const usage = await s.until(`(() => { const u = document.querySelector(".peek .term-usage"); return u ? { pages: u.querySelectorAll(".term-pages .loc-chip").length, uses: u.querySelectorAll(".term-list li").length, forms: u.querySelector("p.muted")?.textContent ?? "" } : null; })()`, 15000);
  await s.shot("references-term-usage.png");
  check("term_usage_lists_every_place", selected && usage?.pages > 1 && usage?.uses > 2 && /predictive/i.test(usage?.forms ?? ""), { usage });
  await s.key("Escape");
  await s.js("getSelection().removeAllRanges()");

  // Every request is listed in Settings.
  const requests = (await log())?.length ?? 0;
  await s.key(",", { ctrl: true });
  const shown = await s.until(`document.querySelectorAll(".ep-dialog .net-log tbody tr").length || null`, 5000);
  const crossref = await s.js(`[...document.querySelectorAll(".ep-dialog .net-log tbody tr")].some((r) => r.textContent.includes("Crossref") && r.textContent.includes("10.1016/j.jcp.2018.10.045"))`);
  await s.shot("references-settings-log.png");
  check("settings_lists_every_request", requests > 0 && shown === Math.min(requests, 200) && crossref, { requests, shown });
} finally {
  s.app.kill();
}

writeFileSync(join(out, "references.json"), JSON.stringify(report, null, 2));
console.log(JSON.stringify(report, null, 2));
console.log(failures.length === 0 ? "PASS" : `FAIL: ${failures.join(", ")}`);
process.exit(failures.length === 0 ? 0 : 1);
