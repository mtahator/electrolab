// End-to-end check of document intelligence (Milestone 4) on the real, built app.
//
//   EP_MODELS_DIR=<folder with egret-medium/model.onnx> node e2e/intel.mjs <reader.exe> <scratch-dir> <out-dir>
//   EP_SCANNED_PDF=<image-only PDF> adds the scanned-paper run. Make one with
//   EP_SCANNED_OUT=<path> cargo test -p ep-document --release --test intel ocr_makes
//
// With the layout model: background preparation finishes, the Contents panel lists figures,
// tables and equations, a figure mention opens its figure in place and "Go to" + Back work,
// a citation marker shows its reference, Ctrl+click picks a figure, a table opens as cells.
// Without the model (a second run with an empty models folder): the status line offers it.
// A scanned paper (models shipped with the app, no network): its page is recognised in the
// background, becomes searchable, and its text can be written into the PDF.

import { mkdirSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";

import { launch as launchApp, sleep } from "./lib.mjs";

const [exe, scratch, out] = process.argv.slice(2);
const root = resolve(import.meta.dirname, "..");
const paper = join(root, ".fixtures/papers/arxiv-2111.12066v2.pdf");
const models = process.env.EP_MODELS_DIR;
const report = {};
const consoleLog = [];
const failures = [];
const check = (name, ok, detail) => {
  report[name] = detail ?? ok;
  if (!ok) failures.push(name);
};
mkdirSync(out, { recursive: true });

async function run(tag, modelsDir, body, file = paper) {
  const data = join(scratch, `intel-${tag}`);
  const webview = join(scratch, `intel-${tag}-webview`);
  rmSync(data, { recursive: true, force: true });
  rmSync(webview, { recursive: true, force: true });
  const prev = process.env.EP_MODELS_DIR;
  process.env.EP_MODELS_DIR = modelsDir;
  const s = await launchApp({ exe, args: [file], data, webview, port: 9338, out, consoleLog });
  process.env.EP_MODELS_DIR = prev;
  try {
    await s.until(`document.querySelector(".pane.focused .page[data-page='1'] .text-layer")`, 30000);
    if (file === paper) await s.until(`document.querySelectorAll(".pane.focused .page[data-page='1'] .text-layer span").length > 100`, 30000);
    await body(s);
  } catch (e) {
    report[`${tag}_error`] = String(e?.stack ?? e);
    failures.push(`${tag}_exception`);
  } finally {
    s.ws.close();
    s.app.kill();
    await sleep(1000);
  }
}

const page = (s) => s.js(`document.querySelector(".page-box").value`);

if (models) {
  await run("model", models, async (s) => {
    // Preparation runs in the background and finishes.
    const t0 = Date.now();
    const done = await s.until(
      `window.__TAURI_INTERNALS__.invoke("bus_call", { command: "workspace.list_papers", input: {}, deadlineMs: null, approved: [] })
        .then((p) => window.__TAURI_INTERNALS__.invoke("bus_call", { command: "document.preparation", input: { file: (p.find((x) => x.original_name === "arxiv-2111.12066v2.pdf") ?? p[0]).file }, deadlineMs: null, approved: [] }))
        .then((r) => r.stages.find((x) => x.stage === "objects").status === "done" ? r.stages.find((x) => x.stage === "objects").total : null)`,
      90000,
    );
    check("preparation_done", !!done, { pages: done, seconds: Math.round((Date.now() - t0) / 1000) });

    // Contents: jump lists.
    await s.js(`(() => { if (!document.querySelector(".side.left")) document.querySelector('.topbar [aria-label="Side panel"]').click(); })()`);
    await s.js(`document.querySelector('.side.left .ep-panel-tabs [aria-label="Contents"]')?.click()`);
    const heads = await s.until(`(() => { const h = [...document.querySelectorAll(".jumps .jump-head")]; return h.length >= 2 ? h.map((x) => x.textContent) : null; })()`, 15000);
    await s.js(`[...document.querySelectorAll(".jumps .jump-head")][0].click()`);
    await s.until(`document.querySelectorAll(".jumps .jump-item").length`);
    await s.js(`[...document.querySelectorAll(".jumps .jump-item")].at(-1).click()`);
    const jumped = await s.until(`(() => { const v = document.querySelector(".page-box").value; return v !== "1" ? v : null; })()`);
    check("contents_jump_lists", !!heads && !!jumped, { heads, jumped });
    await s.shot("m4-contents.png");

    // A figure mention: popover with the figure; Go to; Back.
    await s.js(`(() => { const b = document.querySelector(".page-box"); b.value = "2"; b.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); })()`);
    const mention = await s.until(`(() => { const m = [...document.querySelectorAll(".pane.focused .mention:not(.citation)")]; return m.length || null; })()`, 20000);
    await s.js(`[...document.querySelectorAll(".pane.focused .mention:not(.citation)")][0].click()`);
    const img = await s.until(`(() => { const i = document.querySelector(".peek .peek-image"); return i && i.complete && i.naturalWidth > 50 ? i.naturalWidth : null; })()`, 15000);
    const title = await s.js(`document.querySelector(".peek .ep-card-head strong")?.textContent`);
    await s.shot("m4-mention-peek.png");
    const before = await page(s);
    await s.js(`[...document.querySelectorAll(".peek button")].find((b) => b.textContent.trim() === "Go to")?.click()`);
    const moved = await s.until(`(() => { const v = document.querySelector(".page-box").value; return v !== ${JSON.stringify(before)} ? v : null; })()`, 5000);
    await s.scrollerKey("ArrowLeft", { alt: true });
    const backTo = await s.until(`document.querySelector(".page-box").value === ${JSON.stringify(before)} ? true : null`, 5000);
    check("mention_popover_go_back", !!mention && !!img && /^(Figure|Table|Equation|Section) /.test(title ?? "") && !!backTo, { mention, img, title, before, moved, backTo });

    // Pin (plan C4): the figure's card is pinned from the mention; ten pages later it is still at
    // the side of the page, drawn; zooming the pane draws it again, wider.
    await s.js(`[...document.querySelectorAll(".pane.focused .mention:not(.citation)")][0].click()`);
    await s.until(`document.querySelector(".peek .peek-image")`, 15000);
    await s.js(`document.querySelector('.peek [aria-label="Pin"]').click()`);
    const pinned = await s.until(`(() => { const i = document.querySelector(".pin-pane .pin-card img"); return i && i.complete && i.naturalWidth > 50 ? i.naturalWidth : null; })()`, 15000).catch(() => null);
    const from = Number(await page(s));
    // Ten pages on (or to the end of a shorter paper).
    const pages = Number((await s.js(`document.querySelector(".page-field .muted")?.textContent ?? ""`)).replace(/\D/g, "")) || from;
    const to = Math.min(pages, from + 10);
    await s.js(`(() => { const b = document.querySelector(".page-box"); b.value = "${to}"; b.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); })()`);
    const away = await s.until(`Number(document.querySelector(".page-box").value) > ${from} ? document.querySelector(".page-box").value : null`, 5000).catch(() => null);
    const stays = await s.js(`document.querySelectorAll(".pin-pane .pin-card").length`);
    await s.js(`document.querySelector('.pin-pane [aria-label="Zoom in"]').click()`);
    const sharper = await s.until(`(() => { const i = document.querySelector(".pin-pane .pin-card img"); return i && i.complete && i.naturalWidth > ${pinned ?? 0} ? i.naturalWidth : null; })()`, 15000).catch(() => null);
    await s.shot("c4-pin-pane.png");
    check("pin_stays_while_scrolling", !!pinned && !!away && stays === 1 && !!sharper, { pinned, away, stays, sharper });

    // The pin window (changed 2026-12-14): clear of the scroll bars, moved by its head, resized
    // from its left edge; it folds into its top bar button and unfolds from it.
    const winBox = `(() => { const p = document.querySelector(".pane.focused .pin-pane").getBoundingClientRect(); return { x: Math.round(p.left), y: Math.round(p.top), w: Math.round(p.width), h: Math.round(p.height) }; })()`;
    const winClear = await s.js(`(() => { const p = document.querySelector(".pane.focused .pin-pane").getBoundingClientRect(); const sc = document.querySelector(".pane.focused .scroller"); const r = sc.getBoundingClientRect();
      return p.right <= r.left + sc.clientWidth && p.bottom <= r.top + sc.clientHeight && sc.offsetWidth > sc.clientWidth; })()`);
    const winDrag = (sel, dx, dy) => s.js(`(() => { const el = document.querySelector(".pane.focused .pin-pane ${sel}"); const r = el.getBoundingClientRect(); const x = r.left + Math.min(40, r.width / 2), y = r.top + r.height / 2;
      const ev = (type, cx, cy) => el.dispatchEvent(new PointerEvent(type, { bubbles: true, button: 0, pointerId: 1, clientX: cx, clientY: cy }));
      ev("pointerdown", x, y); ev("pointermove", x + ${dx}, y + ${dy}); ev("pointerup", x + ${dx}, y + ${dy}); })()`);
    const winFirst = await s.js(winBox);
    // Shorter from the top edge, wider from the left edge, then moved by the head.
    await winDrag(".pin-grip[data-edge=n]", 0, 200);
    const winShorter = await s.js(winBox);
    await winDrag(".pin-grip[data-edge=w]", -80, 0);
    const winWider = await s.js(winBox);
    await winDrag(".pin-head", -150, -60);
    const winMoved = await s.js(winBox);
    const winGlass = await s.js(`(() => { const t = getComputedStyle(document.querySelector(".pin-pane")); return (t.backdropFilter || t.webkitBackdropFilter || "").includes("blur"); })()`);
    await s.shot("pin-window-moved.png");
    check("pin_window_moves_resizes_and_clears_scroll_bars", winClear && winShorter.y === winFirst.y + 200 && winShorter.h === winFirst.h - 200 && winWider.w === winFirst.w + 80 && winWider.x === winFirst.x - 80 && winMoved.x === winWider.x - 150 && winMoved.y === winShorter.y - 60 && winMoved.w === winWider.w && winGlass, { winClear, winFirst, winShorter, winWider, winMoved, winGlass });
    await s.js(`document.querySelector('.pin-pane [aria-label^="Minimize"]').click()`);
    const winFolded = await s.until(`!document.querySelector(".pin-pane") && document.querySelector("[data-pins-button]")?.getAttribute("aria-pressed") === "false" && document.querySelector(".pins-count")?.textContent === "1" ? true : null`, 3000).catch(() => null);
    await s.js(`document.querySelector("[data-pins-button]").click()`);
    // Unfolded from the button, it comes back where it was put.
    const winBack = await s.until(`(() => { const b = document.querySelector(".pin-pane .pin-card") && ${winBox}; return b && b.w === ${winMoved.w} ? b : null; })()`, 3000).catch(() => null);
    check("pins_fold_into_the_top_bar_button", !!winFolded && winBack?.x === winMoved.x && winBack?.y === winMoved.y, { winFolded, winBack, winMoved });
    // Docked again for the steps below (a double click on the head).
    await s.js(`document.querySelector(".pane.focused .pin-pane .pin-head").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);

    // The pin is seen in another paper, says where it is from, and a click goes back to its place.
    const pinPage = await s.js(`(() => { const l = document.querySelector('.pin-pane [aria-label^="Go to page"]').getAttribute("aria-label"); return Number(l.replace(/\\D/g, "")); })()`);
    const other = await s.js(`(async () => {
      const call = (command, input) => window.__TAURI_INTERNALS__.invoke("bus_call", { command, input, deadlineMs: null, approved: [] });
      const added = await call("workspace.add_file", { path: ${JSON.stringify(join(root, ".fixtures/papers/arxiv-2311.07440v2.pdf"))} });
      return { id: added.paper.id, name: added.paper.title ?? added.paper.original_name };
    })()`).then((x) => x.name);
    await s.js(`document.querySelector('.topbar [aria-label^="Library"]').click()`);
    await s.until(`document.querySelector(".library-view .paper-open") ? true : null`, 8000);
    await s.js(`[...document.querySelectorAll(".library-view .paper-open")].find((b) => b.querySelector(".paper-title")?.textContent === ${JSON.stringify(other)})?.click()`);
    const there = await s.until(`(() => { const c = document.querySelector(".pane.focused .pin-pane .pin-card.elsewhere .pin-from"); return document.querySelector(".tab.active")?.textContent.includes(${JSON.stringify(other.slice(0, 12))}) && c ? c.textContent : null; })()`, 20000).catch(() => null);
    await s.shot("pin-in-another-paper.png");
    check("pin_seen_in_another_paper", !!there && /^From /.test(there), { other, there });
    await s.js(`document.querySelector(".pin-pane .pin-go").click()`);
    const returned = await s.until(`(() => { const c = document.querySelector(".pane.focused .pin-pane .pin-card"); return c && !c.classList.contains("elsewhere") && Number(document.querySelector(".page-box").value) === ${pinPage} ? true : null; })()`, 15000).catch(() => null);
    check("pin_click_goes_to_its_place", !!returned, { pinPage, page: await page(s) });
    // The second paper's tab is closed; the steps below read the fixture paper by its name.
    await s.js(`[...document.querySelectorAll(".tab")].find((t) => t.querySelector(".tab-title")?.textContent === ${JSON.stringify(other)})?.querySelector(".tab-close").click()`);
    await s.js(`document.querySelector('.pin-pane [aria-label="Unpin"]').click()`);
    const unpinned = await s.until(`document.querySelector(".pin-pane") ? null : true`, 3000).catch(() => null);
    check("unpin", !!unpinned, {});

    // Split (plan C4, changed 2026-12-14): with two papers open, the one being read is in both
    // panes, each with its own scroll; a highlight made in one view is in the other.
    await s.js(`document.querySelector('.topbar [aria-label="Split view"]')?.click()`);
    const active = `[...document.querySelectorAll(".pane")].map((p) => p.querySelector(".tab.active .tab-title")?.textContent)`;
    const both = await s.until(`(() => { const a = ${active}; return document.querySelectorAll(".pane").length === 2 && a[0] && a[0] === a[1] && document.querySelectorAll(".pane img.page-canvas").length > 1 ? a : null; })()`, 15000).catch(() => null);
    await s.shot("c4-split-one-paper.png");
    await s.js(`(() => { const b = document.querySelector(".page-box"); b.value = "1"; b.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); })()`);
    await s.until(`document.querySelectorAll(".pane.focused .page[data-page='1'] .text-layer span[data-page]").length > 50 ? true : null`, 15000).catch(() => null);
    const highlights = `document.querySelectorAll(".pane.focused .annot-layer g[data-kind='highlight']").length`;
    await s.js(`(() => { const w = [...document.querySelectorAll(".pane.focused .page[data-page='1'] .text-layer span[data-page]")].filter((e) => e.textContent.trim().length > 3).slice(10, 14);
      const r = document.createRange(); r.setStartBefore(w[0]); r.setEndAfter(w.at(-1)); const g = getSelection(); g.removeAllRanges(); g.addRange(r);
      document.querySelector(".pane.focused .scroller").dispatchEvent(new MouseEvent("mouseup", { bubbles: true })); })()`);
    await s.until(`document.querySelector(".selection-bar") ? true : null`, 4000).catch(() => null);
    await s.js(`document.querySelectorAll(".selection-bar .ep-swatch")[0]?.click()`);
    const made = await s.until(`${highlights} > 0 ? ${highlights} : null`, 5000).catch(() => null);
    await s.js("getSelection().removeAllRanges()");
    // The other view of the same paper: focused, at page 1, the highlight is there.
    await s.js(`(() => { const p = [...document.querySelectorAll(".pane")].find((x) => !x.classList.contains("focused")); p.querySelector(".pane-body").dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })); })()`);
    await s.js(`(() => { const b = document.querySelector(".page-box"); b.value = "1"; b.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); })()`);
    const seen = await s.until(`${highlights} >= ${made ?? 1} ? ${highlights} : null`, 8000).catch(() => null);
    await s.shot("c4-split-works-in-both.png");
    check("split_one_paper", !!both, { both });
    check("split_one_paper_works_in_both", !!made && !!seen, { made, seen });
    // Joined again, the paper open in both is one tab.
    const tabsBefore = await s.js(`new Set([...document.querySelectorAll(".tab .tab-title")].map((x) => x.textContent)).size`);
    await s.js(`document.querySelector('.topbar [aria-label="Single view"]')?.click()`);
    const joined = await s.until(`document.querySelectorAll(".pane").length === 1 && document.querySelectorAll(".tab").length === ${tabsBefore} ? true : null`, 5000).catch(() => null);
    check("split_joined_one_tab_each", !!joined, { tabsBefore });

    // A symbol the paper defines opens its card on hover (plan C5).
    const symbols = await s.js(`window.__TAURI_INTERNALS__.invoke("bus_call", { command: "workspace.list_papers", input: {}, deadlineMs: null, approved: [] })
      .then((p) => window.__TAURI_INTERNALS__.invoke("bus_call", { command: "understanding.math_words", input: { file: (p.find((x) => x.original_name === "arxiv-2111.12066v2.pdf") ?? p[0]).file }, deadlineMs: null, approved: [] }))
      .then((r) => r.paper.map((x) => ({ printed: x.printed.trim(), page: x.page })))`);
    const hoverable = (symbols ?? []).filter((x) => x.printed.length > 1 || !/^[aAIO]$/.test(x.printed));
    if (hoverable.length === 0) {
      report.symbol_note = "the fixture paper defines no symbols the hover can show";
    } else {
      let shown = null;
      for (const sym of hoverable.slice(0, 5)) {
        await s.js(`(() => { const b = document.querySelector(".page-box"); b.value = "${sym.page}"; b.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); })()`);
        const found = await s.until(`(() => { const w = [...document.querySelectorAll(".pane.focused .page[data-page='${sym.page}'] .text-layer span")].find((x) => x.textContent.trim().replace(/[.,;:)]+$/, "") === ${JSON.stringify(sym.printed)}); if (!w) return null; w.dispatchEvent(new MouseEvent("mouseover", { bubbles: true })); return true; })()`, 8000).catch(() => null);
        if (!found) continue;
        shown = await s.until(`document.querySelector(".peek .symbol-peek") ? document.querySelector(".peek .ep-card-title, .peek header")?.textContent ?? "shown" : null`, 5000).catch(() => null);
        if (shown) break;
      }
      await s.js(`document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))`);
      check("symbol_hover_card", !!shown, { shown, tried: hoverable.slice(0, 5) });
    }

    // The methods card (plan C8) on the golden paper: every line's quote stands in its text.
    const methods = await s.js(`(async () => {
      const bus = (command, input) => window.__TAURI_INTERNALS__.invoke("bus_call", { command, input, deadlineMs: null, approved: [] });
      const paper = ((p) => (p.find((x) => x.original_name === "arxiv-2111.12066v2.pdf") ?? p[0]))(await bus("workspace.list_papers", {}));
      const card = await bus("understanding.methods", { file: paper.file, ask_model: false });
      const info = await bus("document.info", { file: paper.file });
      let all = "";
      for (let p = 1; p <= Math.min(info.pages, 60); p += 1) all += (await bus("document.text", { file: paper.file, page: p })).text + "\\n";
      const squash = (x) => x.split(/\\s+/).filter(Boolean).join(" ");
      const text = squash(all);
      return { lines: card.lines.length, missing: card.lines.filter((l) => !text.includes(squash(l.quote)) || !l.quote.includes(l.value)).map((l) => l.value), fields: [...new Set(card.lines.map((l) => l.field))] };
    })()`);
    check("methods_quotes_stand", methods && methods.missing.length === 0, methods);
    // The glossary (P1.M7.UND.2): each abbreviation's words stand in the paper right before or after it.
    const gloss = await s.js(`(async () => {
      const bus = (command, input) => window.__TAURI_INTERNALS__.invoke("bus_call", { command, input, deadlineMs: null, approved: [] });
      const paper = ((p) => (p.find((x) => x.original_name === "arxiv-2111.12066v2.pdf") ?? p[0]))(await bus("workspace.list_papers", {}));
      const g = await bus("understanding.glossary", { file: paper.file });
      const squash = (x) => x.split(/\s+/).filter(Boolean).join(" ");
      const bad = [];
      for (const e of g.entries.filter((e) => e.kind === "abbreviation")) {
        const text = squash((await bus("document.text", { file: paper.file, page: e.page })).text);
        if (!text.includes(squash(e.meaning)) || !text.includes(e.term)) bad.push(e.term);
      }
      return { entries: g.entries.length, kinds: [...new Set(g.entries.map((e) => e.kind))], bad };
    })()`);
    check("glossary_is_the_paper_s_words", gloss && gloss.entries > 0 && gloss.bad.length === 0, gloss);

    // The AI outline and Quick Read (P1.M7.UND.4–5): every bullet and point quotes the paper.
    const reading = await s.js(`(async () => {
      const bus = (command, input) => window.__TAURI_INTERNALS__.invoke("bus_call", { command, input, deadlineMs: null, approved: [] });
      const paper = ((p) => (p.find((x) => x.original_name === "arxiv-2111.12066v2.pdf") ?? p[0]))(await bus("workspace.list_papers", {}));
      const info = await bus("document.info", { file: paper.file });
      let all = "";
      for (let p = 1; p <= Math.min(info.pages, 60); p += 1) all += (await bus("document.text", { file: paper.file, page: p })).text + "\\n";
      const squash = (x) => x.split(/\\s+/).filter(Boolean).join(" ").replace(/\u00ad/g, "");
      const text = squash(all);
      const outline = await bus("knowledge.outline", { paper: paper.id, fresh: true });
      const bullets = outline.sections.flatMap((x) => x.bullets);
      const quick = await bus("knowledge.quick_read", { paper: paper.id, question: "What method does the paper use?" });
      const points = [...(quick.answers ?? []), ...(quick.approach ?? []), ...(quick.considerations ?? [])];
      return { sections: outline.sections.length, bullets: bullets.length, addressed: quick.addressed, points: points.length,
        missing: [...bullets, ...points].filter((b) => !text.includes(squash(b.quote))).map((b) => b.quote.slice(0, 60)) };
    })()`);
    check("outline_and_quick_read_quote_the_paper", reading && reading.bullets > 0 && reading.missing.length === 0, reading);
    await s.js(`document.querySelector('.side.left .ep-panel-tabs [aria-label="Contents"]')?.click()`);
    await s.js(`[...document.querySelectorAll(".outline-switch [role=radio]")].find((b) => b.textContent.includes("AI outline"))?.click()`);
    await s.js(`[...document.querySelectorAll(".ai-outline button")].find((b) => b.textContent.includes("Make AI outline"))?.click()`);
    const shown = await s.until(`document.querySelectorAll(".ai-outline .quoted-point q").length || null`, 20000).catch(() => null);
    check("ai_outline_panel", !!shown, { shown });
    await s.js(`[...document.querySelectorAll(".outline-switch [role=radio]")].find((b) => b.textContent.includes("Sections"))?.click()`);

    // Translate selection (P1.M7.UI.2): the model answers with English and names lost numbers.
    const tr = await s.js(`window.__TAURI_INTERNALS__.invoke("bus_call", { command: "understanding.translate", input: { text: "Le rendement atteint 3,5 % en 2019 pour 120 turbines." }, deadlineMs: null, approved: [] })`);
    check("translate_selection", tr && !tr.english && /yield|efficiency|output|return/i.test(tr.text) && /2019/.test(tr.text), tr);

    // A citation marker shows its reference.
    await s.js(`[...document.querySelectorAll(".pane.focused .mention.citation")][0]?.click()`);
    // The citation card (M6 UI.4): the work, a list of works, or the entry as printed.
    const ref = await s.until(`document.querySelector(".peek .work, .peek .ref-choices, .peek .peek-refs li p")?.textContent || null`, 10000);
    check("citation_popover", !!ref && ref.length > 20, ref?.slice(0, 80));
    await s.key("Escape");

    // Ctrl+click on a figure picks it; a table opens as cells.
    const figs = await s.js(`window.__TAURI_INTERNALS__.invoke("bus_call", { command: "workspace.list_papers", input: {}, deadlineMs: null, approved: [] })
      .then((p) => window.__TAURI_INTERNALS__.invoke("bus_call", { command: "document.contents", input: { file: (p.find((x) => x.original_name === "arxiv-2111.12066v2.pdf") ?? p[0]).file }, deadlineMs: null, approved: [] }))`);
    // Page width in points from the document info, to convert the object's centre to the screen.
    const info = await s.js(`window.__TAURI_INTERNALS__.invoke("bus_call", { command: "workspace.list_papers", input: {}, deadlineMs: null, approved: [] })
      .then((p) => window.__TAURI_INTERNALS__.invoke("bus_call", { command: "document.info", input: { file: (p.find((x) => x.original_name === "arxiv-2111.12066v2.pdf") ?? p[0]).file }, deadlineMs: null, approved: [] }))`);
    const ctrlClick = async (o) => {
      await s.js(`(() => { const b = document.querySelector(".page-box"); b.value = "${o.rect.page}"; b.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); })()`);
      await s.until(`document.querySelector(".pane.focused .page[data-page='${o.rect.page}'] .region-host")`);
      await sleep(500);
      const w = info.sizes[o.rect.page - 1].width;
      return s.js(`(() => {
        const page = document.querySelector(".pane.focused .page[data-page='${o.rect.page}']");
        const r = page.getBoundingClientRect();
        const k = r.width / ${w};
        const at = { clientX: r.left + ${(o.rect.x0 + o.rect.x1) / 2} * k, clientY: r.top + ${(o.rect.y0 + o.rect.y1) / 2} * k, bubbles: true, button: 0, ctrlKey: true, pointerId: 1 };
        page.dispatchEvent(new PointerEvent("pointerdown", at));
        window.dispatchEvent(new PointerEvent("pointerup", at));
        return true;
      })()`);
    };
    await ctrlClick(figs.figures[0]);
    const picked = await s.until(`(() => { const t = document.querySelector(".peek .ep-card-head strong")?.textContent; const i = document.querySelector(".peek .peek-image"); return t && i && i.naturalWidth > 50 ? t : null; })()`, 15000);
    check("region_pick_figure", picked === figs.figures[0].label, { picked, expected: figs.figures[0].label });
    await s.key("Escape");
    // Contents: figures, tables and equations are shown as pictures; no equation entry is text.
    await s.js(`(() => { if (!document.querySelector(".side.left")) document.querySelector('.topbar [aria-label="Side panel"]').click(); })()`);
    await s.js(`document.querySelector('.side.left .ep-panel-tabs [aria-label="Contents"]')?.click()`);
    await s.js(`[...document.querySelectorAll(".jumps .jump-head")].forEach((h) => h.getAttribute("aria-expanded") === "false" && h.click())`);
    // Pictures load as their entries scroll into view: bring each into view in turn.
    const entries = await s.js(`document.querySelectorAll(".jumps .jump-picture").length`);
    for (let k = 0; k < entries; k++) {
      await s.js(`document.querySelectorAll(".jumps .jump-picture")[${k}]?.scrollIntoView({ block: "nearest" })`);
      await sleep(60);
    }
    const pictures = await s.until(`(() => { const imgs = [...document.querySelectorAll(".jumps .jump-picture img")]; return imgs.length === ${entries} && imgs.every((i) => i.complete && i.naturalWidth > 20) ? imgs.length : null; })()`, 60000);
    const eqText = await s.js(`[...document.querySelectorAll(".jumps .jump-item.equation .muted")].length`);
    // Figure 1 of this paper is taller than wide: its picture is the figure, not its caption.
    const fig1 = await s.js(`(() => { const i = document.querySelector(".jumps .jump-picture:not(.equation) img"); return i ? i.naturalHeight / i.naturalWidth : 0; })()`);
    check("contents_pictures", !!pictures && eqText === 0 && fig1 > 0.8, { pictures, equation_text_entries: eqText, figure1_height_per_width: Math.round(fig1 * 100) / 100 });
    await s.shot("m4-contents-pictures.png");
    // An equation's popover shows its LaTeX when the formula model is there.
    const eq = figs.equations[0];
    if (eq && process.env.EP_FORMULA === "1") {
      await ctrlClick(eq);
      const latex = await s.until(`document.querySelector(".peek pre.latex")?.textContent || null`, 60000);
      check("equation_latex", !!latex && latex.length > 3, latex?.slice(0, 80));
      await s.shot("m4-equation-latex.png");
      await s.key("Escape");
    }
    if (figs.tables[0]) {
      await ctrlClick(figs.tables[0]);
      await s.until(`document.querySelector('.peek [aria-label="Open as table"]')`, 15000);
      await s.js(`document.querySelector('.peek [aria-label="Open as table"]').click()`);
      const rows = await s.until(`document.querySelectorAll(".table-view tbody tr").length || null`, 10000);
      await s.shot("m4-table.png");
      check("table_view", rows >= 2, rows);
      // Exports (plan C6): CSV, TSV, Markdown, LaTeX and pandas, to copy or save.
      await s.js(`document.querySelector('.table-view [aria-label="Other formats"]').click()`);
      const formats = await s.until(`[...document.querySelectorAll(".ep-menu [role=menuitem]")].map((b) => b.textContent.trim()).join("|") || null`, 5000).catch(() => null);
      await s.key("Escape");
      check("table_exports", formats === "Copy as CSV|Copy as TSV|Copy as Markdown|Copy as LaTeX (booktabs)|Copy as pandas DataFrame", formats);
      await s.js(`document.querySelector('.table-view [aria-label="Close"]')?.click()`);
    }
  });
} else {
  report.note = "EP_MODELS_DIR not set: the layout-model part was skipped";
}

// Without the model: the status line offers it; the dialog explains it; nothing downloads.
const empty = join(scratch, "intel-no-models");
rmSync(empty, { recursive: true, force: true });
mkdirSync(empty, { recursive: true });
await run("nomodel", empty, async (s) => {
  const offer = await s.until(`[...document.querySelectorAll(".ep-status .ep-status-item")].find((b) => b.textContent.includes("Recognise figures"))?.textContent || null`, 15000);
  await s.js(`[...document.querySelectorAll(".ep-status .ep-status-item")].find((b) => b.textContent.includes("Recognise figures")).click()`);
  const dialog = await s.until(`document.querySelector('.ep-dialog[aria-label="Download the layout model?"]') ? true : null`);
  await s.shot("m4-model-dialog.png");
  await s.js(`[...document.querySelectorAll(".ep-dialog button")].find((b) => b.textContent.trim() === "Not now").click()`);
  // Text-based links still work without the model.
  await s.js(`(() => { const b = document.querySelector(".page-box"); b.value = "2"; b.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); })()`);
  const citations = await s.until(`document.querySelectorAll(".pane.focused .mention.citation").length || null`, 15000);
  check("no_model_offer_and_text_links", !!offer && !!dialog && citations > 0, { offer, dialog, citations });
});

const scanned = process.env.EP_SCANNED_PDF;
if (scanned) {
  await run(
    "scanned",
    empty,
    async (s) => {
      const call = (command, input) =>
        `window.__TAURI_INTERNALS__.invoke("bus_call", { command: "workspace.list_papers", input: {}, deadlineMs: null, approved: [] })
          .then((p) => window.__TAURI_INTERNALS__.invoke("bus_call", { command: "${command}", input: { file: (p.find((x) => x.original_name === "arxiv-2111.12066v2.pdf") ?? p[0]).file, ...${JSON.stringify(input)} }, deadlineMs: null, approved: [] }))`;
      const t0 = Date.now();
      const ocr = await s.until(`${call("document.preparation", {})}.then((r) => { const o = r.stages.find((x) => x.stage === "ocr"); return o.status === "done" ? r.image_only_pages : null; })`, 120000);
      const seconds = Math.round((Date.now() - t0) / 1000);
      const text = await s.js(`${call("document.text", { page: 1 })}.then((t) => t.text.length)`);
      check("scanned_page_recognised", Array.isArray(ocr) && ocr.length === 1 && text > 1000, { image_only: ocr, chars: text, seconds });
      const before = await s.js(`window.__TAURI_INTERNALS__.invoke("bus_call", { command: "workspace.list_papers", input: {}, deadlineMs: null, approved: [] }).then((p) => (p.find((x) => x.original_name === "arxiv-2111.12066v2.pdf") ?? p[0]).file.hash)`);
      await s.js(`document.querySelector('.topbar [aria-label="More"]').click()`);
      const item = await s.until(`[...document.querySelectorAll(".ep-menu [role=menuitem]")].find((b) => b.textContent.includes("Add recognised text"))?.textContent || null`, 5000);
      await s.shot("m4-scanned-menu.png");
      await s.js(`[...document.querySelectorAll(".ep-menu [role=menuitem]")].find((b) => b.textContent.includes("Add recognised text")).click()`);
      const note = await s.until(`[...document.querySelectorAll(".ep-status .ep-status-item")].find((b) => b.textContent.includes("Recognised text added"))?.textContent || null`, 60000);
      const after = await s.js(`window.__TAURI_INTERNALS__.invoke("bus_call", { command: "workspace.list_papers", input: {}, deadlineMs: null, approved: [] }).then((p) => (p.find((x) => x.original_name === "arxiv-2111.12066v2.pdf") ?? p[0]).file.hash)`);
      check("text_layer_added", !!item && !!note && after !== before, { item, note, changed: after !== before });
    },
    scanned,
  );
} else {
  report.scanned_note = "EP_SCANNED_PDF not set: the scanned-paper part was skipped";
}

report.console = consoleLog;
report.failures = failures;
console.log(JSON.stringify(report, null, 2));
process.exit(failures.length === 0 ? 0 : 1);
