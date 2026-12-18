// End-to-end check of the library and printing (design language §17.9, §17.10).
//
//   node e2e/library.mjs <reader.exe> <scratch-dir> <out-dir>
//
// Library: list and cover views, rename in place, remove with Undo. Printing: Ctrl+P hands the
// paper to the system print (dry run here: no real print job) and never prints the window.
// Zotero (plan C2): a collection of a sample Zotero data folder is imported through the sheet.

import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";

import { launch as launchApp, sleep } from "./lib.mjs";

const [exe, scratch, out] = process.argv.slice(2);
const root = resolve(import.meta.dirname, "..");
const papers = [join(root, ".fixtures/papers/arxiv-2111.12066v2.pdf"), join(root, "fixtures/documents/product-manual.pdf")];
const report = {};
const failures = [];
const check = (name, ok, detail) => {
  report[name] = { ok, ...detail };
  if (!ok) failures.push(name);
};
mkdirSync(out, { recursive: true });
const data = join(scratch, "library");
const webview = join(scratch, "library-webview");
rmSync(data, { recursive: true, force: true });
rmSync(webview, { recursive: true, force: true });

// A Zotero data folder from the sample (fixtures/zotero), found as the usual one; nothing answers
// on the local API's port, so the sheet reads a copy of the folder.
const zotero = join(scratch, "library-zotero");
rmSync(zotero, { recursive: true, force: true });
mkdirSync(zotero, { recursive: true });
for (const [file, sql] of [["zotero.sqlite", "sample.sql"], ["better-bibtex.sqlite", "better-bibtex.sql"]]) {
  const db = new DatabaseSync(join(zotero, file));
  db.exec(readFileSync(join(root, "fixtures/zotero", sql), "utf8"));
  db.close();
}
for (const [key, file] of [["ATT1", "lovelace.pdf"], ["ATT2", "turing.pdf"]]) {
  mkdirSync(join(zotero, "storage", key), { recursive: true });
  // Not a paper already in the library: the import must add it.
  writeFileSync(join(zotero, "storage", key, file), `%PDF-1.4\n% ${file}\n`);
}
const zoteroBefore = readFileSync(join(zotero, "zotero.sqlite"));
const closedPort = await new Promise((done) => {
  const srv = createServer().listen(0, "127.0.0.1", () => {
    const p = srv.address().port;
    srv.close(() => done(p));
  });
});
process.env.EP_ZOTERO_DIR = zotero;
process.env.EP_ZOTERO_PORT = String(closedPort);
// Servers' keys stay in memory, never in the person's Credential Manager.
process.env.EP_KEYSTORE = "memory";
// Opened with three files, the middle one not a PDF: the other two are still added and opened, and
// one message names the bad one, without its folder.
const notPdf = join(scratch, "library-notes-renamed.pdf");
writeFileSync(notPdf, "Just text, named .pdf\n");
const s = await launchApp({ exe, args: [papers[0], notPdf, papers[1]], data, webview, port: 9340, out, consoleLog: [] });
const key = (k, code, vk, modifiers = 0) =>
  s.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: k, code, windowsVirtualKeyCode: vk, modifiers }).then(() => s.send("Input.dispatchKeyEvent", { type: "keyUp", key: k, code, windowsVirtualKeyCode: vk, modifiers }));

try {
  await s.until(`document.querySelectorAll(".tab").length === 2 ? true : null`, 20000);
  const banner = await s.until(`document.querySelector(".ep-banner")?.textContent || null`, 10000);
  check("each_file_of_a_batch_is_added_on_its_own", !!banner && banner.includes("library-notes-renamed.pdf (not a PDF)") && !banner.includes(scratch), { banner });
  await s.js(`document.querySelector(".ep-banner button")?.click()`);
  await s.until(`document.querySelector(".pane.focused img.page-canvas")`, 20000);

  // Printing (design language §17.9): Ctrl+P opens the print sheet; pages 2-4 are drawn and the
  // print layer holds exactly them. What would be printed is checked by printing to PDF through
  // the same path (the system dialog itself is not opened in a test).
  await s.js(`window.__printed = 0; window.print = () => { window.__printed += 1; }`);
  await s.js(`document.querySelector(".pane.focused .scroller").focus()`);
  await key("p", "KeyP", 80, 2);
  const sheet = await s.until(`document.querySelector('.ep-dialog[aria-label="Print"]') ? true : null`, 5000).catch(() => null);
  await s.js(`(() => { const i = document.querySelector(".print-range .ep-input"); i.focus(); i.value = "2-4"; i.dispatchEvent(new InputEvent("input", { bubbles: true })); })()`);
  await s.js(`[...document.querySelectorAll(".ep-dialog button")].find((b) => b.textContent.trim() === "Print").click()`);
  const asked = await s.until(`window.__printed > 0 ? true : null`, 30000).catch(() => null);
  const layer = await s.js(`document.querySelectorAll(".print-root img.print-page").length`);
  const pdf = await s.send("Page.printToPDF", { preferCSSPageSize: true, printBackground: true });
  const bytes = Buffer.from(pdf.result?.data ?? "", "base64").toString("latin1");
  writeFileSync(join(out, "printed.pdf"), Buffer.from(pdf.result?.data ?? "", "base64"));
  const pages = (bytes.match(/\/Type\s*\/Page[^s]/g) ?? []).length;
  check("print_prints_the_chosen_pages", !!sheet && !!asked && layer === 3 && pages === 3, { sheet: !!sheet, print_dialog_asked: !!asked, layer_pages: layer, printed_pdf_pages: pages });
  await s.js(`window.dispatchEvent(new Event("afterprint"))`);
  await s.until(`document.querySelector(".print-root") ? null : true`, 3000).catch(() => null);

  // Library: covers view with first pages.
  await s.js(`document.querySelector('.topbar [aria-label="Library"]').click()`);
  await s.until(`document.querySelector(".library-view")`);
  await s.js(`document.querySelector('.library-tools [aria-label="Covers"]').click()`);
  const covers = await s.until(`(() => { const i = [...document.querySelectorAll(".paper-cover .cover-page img")]; return i.length >= 2 && i.every((x) => x.complete && x.naturalWidth > 50) ? i.length : null; })()`, 15000).catch(() => null);
  await s.shot("library-covers.png");
  check("covers_view", covers >= 2, { covers });

  // Rename from the paper's menu.
  await s.js(`[...document.querySelectorAll(".paper-cover")].find((c) => c.textContent.includes("Brewline")).querySelector('[aria-label="More for this paper"]').click()`);
  await s.js(`[...document.querySelectorAll(".ep-menu-item")].find((b) => b.textContent.includes("Rename")).click()`);
  await s.until(`document.querySelector(".rename-field")`);
  await s.js(`(() => { const i = document.querySelector(".rename-field"); i.value = "Grinder manual"; i.dispatchEvent(new InputEvent("input", { bubbles: true })); })()`);
  await key("Enter", "Enter", 13);
  const renamed = await s.until(`[...document.querySelectorAll(".cover-title")].some((x) => x.textContent === "Grinder manual") ? true : null`, 5000).catch(() => null);
  check("rename", !!renamed, {});

  // Remove with the Delete key, then Undo from the toast.
  await s.js(`[...document.querySelectorAll(".paper-cover")].find((c) => c.textContent.includes("Grinder manual")).focus()`);
  await key("Delete", "Delete", 46);
  const gone = await s.until(`document.querySelectorAll(".paper-cover").length === 1 ? true : null`, 5000).catch(() => null);
  const tabsAfter = await s.js(`window.__TAURI_INTERNALS__.invoke("bus_call", { command: "workspace.list_papers", input: {}, deadlineMs: null, approved: [] }).then((p) => p.length)`);
  await s.js(`[...document.querySelectorAll(".ep-toast button, [role=status] button")].find((b) => b.textContent.includes("Undo"))?.click()`);
  const back = await s.until(`document.querySelectorAll(".paper-cover").length === 2 ? true : null`, 5000).catch(() => null);
  check("remove_and_undo", !!gone && !!back && tabsAfter === 1, { removed: !!gone, papers_listed_after_remove: tabsAfter, restored: !!back });

  // The Undo stays 10 s, not 5 (design language §17.10), and Ctrl+Z on the Library does the same.
  await s.js(`[...document.querySelectorAll(".paper-cover")].find((c) => c.textContent.includes("Grinder manual")).focus()`);
  await key("Delete", "Delete", 46);
  const goneAgain = await s.until(`document.querySelectorAll(".paper-cover").length === 1 ? true : null`, 5000).catch(() => null);
  await sleep(6500);
  const stays = await s.js(`[...document.querySelectorAll(".ep-toast button")].some((b) => b.textContent.includes("Undo"))`);
  await s.js(`document.activeElement?.blur()`);
  await key("z", "KeyZ", 90, 2);
  const backByKey = await s.until(`document.querySelectorAll(".paper-cover").length === 2 ? true : null`, 5000).catch(() => null);
  const toastGone = await s.js(`!document.querySelector(".ep-toast")`);
  check("undo_stays_10_s_and_ctrl_z_undoes_a_removal", !!goneAgain && stays === true && !!backByKey && toastGone === true, { removed: !!goneAgain, stays, restored: !!backByKey, toastGone });

  // The list view is remembered across the switch.
  await s.js(`document.querySelector('.library-tools [aria-label="List"]').click()`);
  const list = await s.until(`document.querySelectorAll(".paper-list .paper-item").length || null`, 3000).catch(() => null);
  check("list_view", list === 2, { items: list });

  // Import the "Computing" collection from Zotero: its book has a PDF, its other item none.
  await s.js(`document.querySelector('.library-tools [aria-label="Import from Zotero…"]').click()`);
  const listed = await s.until(`document.querySelectorAll(".zotero-collections li").length >= 3 ? document.querySelectorAll(".zotero-collections li").length : null`, 15000).catch(() => null);
  await s.js(`[...document.querySelectorAll(".zotero-collections label")].find((l) => l.textContent.startsWith("Computing")).querySelector("input").click()`);
  await s.js(`[...document.querySelectorAll(".ep-dialog button")].find((b) => b.textContent.trim() === "Import").click()`);
  const done = await s.until(`document.querySelector(".zotero-done")?.textContent ?? null`, 15000).catch(() => null);
  await key("Escape", "Escape", 27);
  const call = (command, input) => s.js(`window.__TAURI_INTERNALS__.invoke("bus_call", { command: ${JSON.stringify(command)}, input: ${JSON.stringify(input)}, deadlineMs: null, approved: [] })`);
  const all = await call("workspace.list_papers", {});
  const turing = all.find((p) => p.title === "On Computable Numbers");
  const folders = await call("workspace.list_collections", null);
  check("zotero_import", listed >= 3 && !!done && done.startsWith("Added 1;") && !!turing && turing.external?.[0]?.key === "ITEM2" && folders.some((f) => f.name === "Computing") && readFileSync(join(zotero, "zotero.sqlite")).equals(zoteroBefore), {
    listed,
    done,
    title: turing?.title,
    folders: folders.map((f) => f.name),
  });

  // Where models run (plan C3): Settings → Language model. A server is added (its key kept out of
  // every answer), Hybrid is chosen and kept by the engine, then back to Local only; a paper is
  // kept offline from its menu and the status line says so when it is read.
  await key(",", "Comma", 188, 2);
  await s.until(`document.querySelector(".ep-dialog .settings")`, 5000);
  await s.js(`document.querySelector('.settings-tab[data-page="llm"]').click()`);
  await s.until(`document.querySelector(".settings-page:not([hidden]) .runs-card")`, 10000);
  await s.js(`document.querySelector(".server-add summary").click()`);
  const typeInto = (label, text) =>
    s.js(`(() => { const r = [...document.querySelectorAll(".server-add label")].find((l) => l.textContent.startsWith(${JSON.stringify(label)})); const i = r.querySelector("input"); i.value = ${JSON.stringify(text)}; i.dispatchEvent(new InputEvent("input", { bubbles: true })); })()`);
  await typeInto("Name", "University");
  await typeInto("Address", "https://gpu.example.org");
  await typeInto("Key", "e2e-secret-key");
  // The models to use, each with its work: one reads and chats, the other explains.
  const model = (i, text) =>
    s.js(`(() => { const e = document.querySelectorAll('.server-model-row input[aria-label="Model name"]')[${i}]; e.value = ${JSON.stringify(text)}; e.dispatchEvent(new InputEvent("input", { bubbles: true })); })()`);
  const work = (i, kind) => s.js(`[...document.querySelectorAll(".server-model-row")][${i}].querySelectorAll(".server-model-kinds label").forEach((l) => l.textContent.startsWith(${JSON.stringify(kind)}) && l.querySelector("input").click())`);
  await model(0, "moonshotai/kimi-k2");
  await work(0, "Reading");
  await work(0, "Chat answers");
  await s.js(`[...document.querySelectorAll(".server-model-rows button")].find((b) => b.textContent.includes("Another model")).click()`);
  await s.until(`document.querySelectorAll(".server-model-row").length === 2 ? true : null`, 3000);
  await model(1, "anthropic/claude-opus-5.5");
  await work(1, "Explanations");
  await s.js(`[...document.querySelectorAll(".server-add button")].find((b) => b.textContent.includes("Add a server")).click()`);
  const added = await s.until(`document.querySelector(".server-row")?.textContent ?? null`, 5000).catch(() => null);
  const routed = await s.until(`document.querySelector(".runs-routes") ? true : null`, 5000).catch(() => null);
  const first = await call("inference.models", null);
  const sid = first.servers?.[0]?.id;
  check("server_models_and_their_work", !!routed && first.runs === "hybrid" && JSON.stringify(first.servers?.[0]?.models) === JSON.stringify(["moonshotai/kimi-k2", "anthropic/claude-opus-5.5"]) && first.routes?.reading === `${sid}/moonshotai/kimi-k2` && first.routes?.chat === `${sid}/moonshotai/kimi-k2` && first.routes?.explain === `${sid}/anthropic/claude-opus-5.5` && !first.routes?.notes, {
    runs: first.runs,
    models: first.servers?.[0]?.models,
    routes: first.routes,
  });
  await s.js(`document.querySelector('.runs-option input[value="hybrid"]').click()`);
  const hybrid = await s.until(`document.querySelector('.runs-option.chosen input[value="hybrid"]') ? true : null`, 5000).catch(() => null);
  const models = await call("inference.models", null);
  await s.js(`document.querySelector('.runs-option input[value="local"]').click()`);
  const local = await s.until(`document.querySelector('.runs-option.chosen input[value="local"]') ? true : null`, 5000).catch(() => null);
  const after = await call("inference.models", null);
  await key("Escape", "Escape", 27);
  check("where_models_run", !!added && added.includes("key kept") && !!hybrid && models.runs === "hybrid" && models.servers?.[0]?.name === "University" && !JSON.stringify(models).includes("e2e-secret-key") && !!local && after.runs === "local", {
    added,
    runs: [models.runs, after.runs],
  });

  await s.js(`[...document.querySelectorAll(".paper-item")].find((c) => c.textContent.includes("Grinder manual")).querySelector('[aria-label="More for this paper"]').click()`);
  await s.js(`[...document.querySelectorAll(".ep-menu-item")].find((b) => b.textContent.includes("Keep offline")).click()`);
  const marked = await s.until(`[...document.querySelectorAll(".paper-item")].find((c) => c.textContent.includes("Grinder manual"))?.querySelector(".offline-mark") ? true : null`, 5000).catch(() => null);
  const grinder = (await call("workspace.list_papers", {})).find((p) => p.title === "Grinder manual");
  const gap = await call("workspace.air_gap", { papers: [grinder?.id] });
  const sensitivity = await call("knowledge.sensitivity", { papers: [grinder?.id], files: [] });
  check("keep_offline", !!marked && grinder?.air_gapped === true && gap.air_gapped === true && sensitivity.local_only === true, { marked: !!marked, gap, sensitivity });

  // Supplementary files (plan C7): a sheet attached to a paper is listed under it and opens beside
  // the paper in a grid that searches and sorts. (Picking files is the system dialog, so the step
  // attaches through the bus, as the dialog's choice does.)
  const sheetFile = join(scratch, "Supplementary Data 1.csv");
  writeFileSync(sheetFile, ["gene,tissue,score", ...Array.from({ length: 5000 }, (_, i) => `g${i},${i % 2 ? "lung" : "liver"},${(i * 37) % 1000}`)].join("\r\n"));
  const attached = await call("workspace.attach", { paper: grinder?.id, path: sheetFile });
  const listedFile = await s.until(`[...document.querySelectorAll(".paper-item")].find((c) => c.textContent.includes("Grinder manual"))?.querySelector(".paper-file")?.textContent ?? null`, 8000).catch(() => null);
  await s.js(`[...document.querySelectorAll(".paper-item")].find((c) => c.textContent.includes("Grinder manual")).querySelector(".paper-file").click()`);
  const counted = await s.until(`document.querySelector(".sheet-view .muted")?.textContent?.includes("5000 of 5000") ? document.querySelectorAll(".sheet-view .sheet-cell").length : null`, 10000).catch(() => null);
  await s.js(`(() => { const i = document.querySelector('.sheet-view [aria-label="Search the sheet"]'); i.value = "lung"; i.dispatchEvent(new InputEvent("input", { bubbles: true })); })()`);
  const lung = await s.until(`document.querySelector(".sheet-view .muted")?.textContent?.includes("2500 of 5000") ? true : null`, 5000).catch(() => null);
  await s.js(`document.querySelector('.sheet-view [aria-label="Sort by score"]').click()`);
  const firstScore = await s.until(`document.querySelectorAll(".sheet-view .sheet-body .sheet-cell")[2]?.textContent ?? null`, 5000).catch(() => null);
  await s.js(`document.querySelector('.sheet-view [aria-label="Close"]').click()`);
  check("supplementary_sheet", attached?.kind === "csv" && listedFile?.includes("Supplementary Data 1.csv") && counted > 0 && counted < 5000 * 3 && !!lung && firstScore === "1", { listedFile, drawn: counted, lung: !!lung, firstScore });

  // All highlights in one place (P1.M7.UI.4): a comment on a paper is listed, found by its words,
  // and opens the paper.
  await call("document.annotations_apply", { paper: grinder?.id, ops: [{ op: "add", annotation: { id: "e2e-mark", page: 1, kind: "highlight", rect: { page: 1, x0: 72, y0: 100, x1: 200, y1: 112 }, quads: [{ page: 1, p: [{ x: 72, y: 100 }, { x: 200, y: 100 }, { x: 200, y: 112 }, { x: 72, y: 112 }] }], color: "#5fb236", opacity: 1, width: 1, body: "burrs need cleaning", text: "grinder", created_ms: 0, modified_ms: 0 } }] });
  await s.js(`document.querySelector(".library-nav .nav-highlights").click()`);
  const markListed = await s.until(`[...document.querySelectorAll(".highlights-view .highlight-row")].some((r) => r.textContent.includes("burrs need cleaning")) ? true : null`, 15000).catch(() => null);
  await s.js(`(() => { const i = document.querySelector('.highlights-view [type=search]'); i.value = "burrs cleaning"; i.dispatchEvent(new InputEvent("input", { bubbles: true })); })()`);
  const found = await s.until(`document.querySelectorAll(".highlights-view .highlight-row").length === 1 ? true : null`, 3000).catch(() => null);
  await s.js(`document.querySelector(".highlights-view .highlight-row").click()`);
  const opened = await s.until(`document.querySelector(".viewer-host, .pane .page") ? true : null`, 10000).catch(() => null);
  check("all_highlights_in_one_place", !!markListed && !!found && !!opened, { listed: !!markListed, found: !!found, opened: !!opened });
  await s.js(`document.querySelector('[aria-label="Library"], .tab-library')?.click()`);

  // The library as files (plan C10): a folder that works without the app. (The folder dialog is
  // the system's, so the step asks through the bus, as the dialog's choice does.)
  const filesDir = join(scratch, "library-files");
  rmSync(filesDir, { recursive: true, force: true });
  const written = await call("publishing.export_library", { folder: filesDir });
  const bib = readFileSync(join(filesDir, "library.bib"), "utf8");
  const pdfs = written.files.filter((f) => f.startsWith("papers/"));
  const pdfHeads = pdfs.map((f) => readFileSync(join(filesDir, f)).subarray(0, 5).toString());
  check("library_as_files", written.papers > 0 && pdfs.length === written.papers && pdfHeads.every((h) => h === "%PDF-") && pdfs.every((f) => bib.includes(`file = {${f}}`)) && written.files.includes("README.md"), { written: written.files.slice(0, 12), papers: written.papers });
} catch (e) {
  report.error = String(e?.stack ?? e);
  failures.push("exception");
} finally {
  s.ws.close();
  s.app.kill();
}
report.failures = failures;
console.log(JSON.stringify(report, null, 2));
process.exit(failures.length === 0 ? 0 : 1);
