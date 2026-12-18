// End-to-end check of connections (Stage E, design connections-2026-12-16 §16.9): two papers that
// share an equation (Laplace's, and steady heat conduction), no language model and no network.
//
//   node e2e/connections.mjs <reader.exe> <scratch-dir> <out-dir>
//
// Find connections reads the library on this computer; the Connected panel then lists the other
// paper with its kind and the quotes on both sides; a quote of this paper goes to its page; the
// library map draws the folder and the selection; Discover opens without asking the network; the paper's methods are listed; Settings has the Knowledge packs page.
// Shots in Light and Dark.

import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { launch as launchApp, sleep } from "./lib.mjs";

const [exe, scratch, out] = process.argv.slice(2);
const root = resolve(import.meta.dirname, "..");
const bem = join(root, ".fixtures/papers/arxiv-2401.11616v1.pdf");
const heat = join(root, ".fixtures/papers/arxiv-2609.35538v1.pdf");
const report = {};
const failures = [];
const check = (name, ok, detail) => {
  report[name] = { ok, ...detail };
  if (!ok) failures.push(name);
};
mkdirSync(out, { recursive: true });

delete process.env.EP_LLM_DIR;
const data = join(scratch, "connections");
const webview = join(scratch, "connections-webview");
rmSync(data, { recursive: true, force: true });
rmSync(webview, { recursive: true, force: true });
const s = await launchApp({ exe, args: [bem, heat], data, webview, port: 9399, out, consoleLog: [] });
const click = (sel, text) =>
  s.js(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(sel)})].find((x) => ${text ? `x.textContent.includes(${JSON.stringify(text)})` : "true"}); e?.click(); return !!e; })()`);
const theme = async (label) => {
  await click('.topbar [aria-label^="Theme"]');
  await sleep(200);
  await click(".ep-menu [role='menuitemradio'], .ep-menu button", label);
  await sleep(300);
};

try {
  await s.until(`document.querySelector(".pane.focused img.page-canvas")`, 30000);
  await s.js(`(() => { if (!document.querySelector(".side.left")) document.querySelector('.topbar [aria-label^="Side panel"]').click(); })()`);
  await s.until(`document.querySelector('.side.left [role="tab"][aria-label^="Connected"]') ? true : null`, 4000);
  await click('.side.left [role="tab"][aria-label^="Connected"]');
  const empty = await s.until(`document.querySelector(".connected") ? document.querySelector(".connected").textContent : null`, 10000);
  check("panel_opens_before_anything_is_read", /Find connections|Nothing in the library/.test(empty ?? ""), { empty: empty?.slice(0, 120) });

  // Find connections: both papers profiled on this computer, then the edge appears.
  await click(".connected-actions button", "Find connections");
  const row = await s.until(`document.querySelector(".connected-list .connected-kind")?.textContent ?? null`, 180000);
  await s.shot("connections-panel.png");
  check("the_other_paper_is_listed_with_its_kind", /Same equation|Method applied/.test(row ?? ""), { row });

  await click(".connected-list .connected-row");
  const quotes = await s.until(`(() => { const q = document.querySelectorAll(".connected-quotes blockquote"); return q.length >= 2 ? [...q].map((x) => x.textContent.slice(0, 80)) : null; })()`, 5000);
  check("quotes_on_both_sides", (quotes?.length ?? 0) >= 2 && quotes.some((q) => /Laplace|heat/i.test(q)), { quotes });
  const before = await s.js(`document.querySelector(".pane.focused .scroller")?.scrollTop ?? 0`);
  await click(".connected-quotes .connected-quote");
  await sleep(600);
  const after = await s.js(`document.querySelector(".pane.focused .scroller")?.scrollTop ?? 0`);
  check("a_quote_goes_to_its_page", after !== before, { before, after });

  const methods = await s.js(`document.querySelectorAll(".connected-list")[1]?.querySelectorAll(".connected-item").length ?? 0`);
  check("methods_in_this_paper", methods > 0, { methods });

  // Discover opens on the paper, empty: nothing is asked of the network by itself.
  await click(".connected-actions button", "Discover");
  const intro = await s.until(`document.querySelector(".discover-dialog .map-empty")?.textContent ?? null`, 10000);
  await s.shot("connections-discover-light.png");
  check("discover_opens_and_asks_nothing", /cites|citing/i.test(intro ?? ""), { intro: intro?.slice(0, 80) });
  await click(".discover-dialog button", "Discover");
  const off = await s.until(`document.querySelector(".discover-dialog p.error")?.textContent ?? null`, 10000);
  check("discover_says_when_sources_are_off", /Sources/.test(off ?? ""), { off });
  await s.key("Escape");

  // The library map: the folder shown, then the papers selected.
  await s.js(`document.querySelector('.topbar [aria-label^="Library"]').click()`);
  await s.until(`document.querySelector(".library-nav .nav-map") ? true : null`, 10000);
  await click(".library-nav .nav-map");
  const count = await s.until(`(() => { const t = document.querySelector(".map-view .map-title .small")?.textContent ?? ""; return /2 papers · 1 connection/.test(t) ? t : null; })()`, 15000);
  await sleep(600);
  await s.shot("connections-library-map-light.png");
  check("library_map_places_both_papers_and_their_connection", !!count, { count });
  const legend = await s.js(`[...document.querySelectorAll(".map-view .map-legend-item")].map((x) => x.textContent)`);
  check("connections_are_coloured_by_kind_in_a_legend", legend.some((x) => /Same equation|Method applied|Same method/.test(x)), { legend });
  // Choose the paper: the pane beside the map lists its connections; choose one and the pane
  // asks the model why.
  const listed = await s.js(`document.querySelector(".map-view ul.sr-only")?.textContent ?? ""`);
  check("map_has_a_list_for_screen_readers", /Same equation|Method applied|Same method/.test(listed), { listed: listed.slice(0, 120) });
  await s.js(`(() => { const c = document.querySelector(".map-view .map-canvas"); c.focus(); c.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); })()`);
  const box = await s.until(`document.querySelector(".map-view .map-pane .map-back") ? document.querySelector(".map-view .map-pane").textContent : null`, 5000);
  await s.shot("connections-library-map-box.png");
  check("a_paper_box_lists_its_connections", /Same equation|Method applied|Same method/.test(box ?? ""), { box: box?.slice(0, 120) });
  await s.js(`document.querySelector(".map-view .map-pane .map-edge-row .map-box-link")?.click()`);
  const why = await s.until(`(() => { const t = document.querySelector(".map-view .map-why")?.textContent ?? ""; return t && !/Explaining/.test(t) ? t : null; })()`, 20000);
  check("a_connection_box_explains_or_says_why_it_cannot", (why ?? "").length > 10, { why: why?.slice(0, 120) });
  // Back to the overview: the pane names the papers' topics, or says they form none.
  await s.js(`document.querySelector(".map-view .map-back")?.click()`);
  const overview = await s.until(`document.querySelector(".map-view .map-pane .map-hint") ? document.querySelector(".map-view .map-pane").textContent : null`, 5000);
  check("the_pane_gives_the_topics_when_nothing_is_chosen", /Topics/i.test(overview ?? ""), { overview: overview?.slice(0, 120) });

  await theme("Dark");
  await sleep(400);
  await s.shot("connections-library-map-dark.png");
  await theme("Light");

  // The papers selected: only they are drawn.
  await click(".library-nav .nav-item", "All papers");
  await s.until(`document.querySelectorAll(".paper-item .paper-check").length >= 2 || null`, 10000);
  await s.js(`document.querySelector(".paper-item .paper-check").click()`);
  await click(".library-selection button", "Map");
  const one = await s.until(`(() => { const t = document.querySelector(".map-view .map-title .small")?.textContent ?? ""; return /1 selected/i.test(t) && /1 papers? · 0 connections/.test(t) ? t : null; })()`, 15000);
  check("the_map_of_a_selection_has_only_those_papers", !!one, { one });
  // The map stays: after a restart of the window it is open again on the same papers.
  await s.js(`location.reload()`);
  await sleep(1500);
  await s.until(`document.querySelector(".library-view, .pane") ? true : null`, 30000);
  if (!(await s.js(`!!document.querySelector(".library-view")`))) await s.js(`document.querySelector('.topbar [aria-label^="Library"]').click()`);
  const again = await s.until(`(() => { const t = document.querySelector(".map-view .map-title .small")?.textContent ?? ""; return /1 selected/i.test(t) ? t : null; })()`, 15000);
  check("the_map_stays_after_a_restart", !!again, { again });
  await click(".library-nav .nav-item", "All papers");

  await s.key(",", { ctrl: true });
  await s.until(`document.querySelector(".ep-dialog .settings") ? true : null`, 5000);
  await click('.settings-tab[data-page="packs"]');
  const packs = await s.until(`document.querySelector(".settings-page:not([hidden])")?.textContent ?? null`, 5000);
  await s.shot("connections-settings-packs.png");
  check("settings_has_knowledge_packs", /Knowledge packs/.test(packs ?? "") && /Add pack from folder/.test(packs ?? ""), {});
  await s.key("Escape");
} finally {
  s.app.kill();
}

writeFileSync(join(out, "connections.json"), JSON.stringify(report, null, 2));
console.log(JSON.stringify(report, null, 2));
console.log(failures.length === 0 ? "PASS" : `FAIL: ${failures.join(", ")}`);
process.exit(failures.length === 0 ? 0 : 1);
