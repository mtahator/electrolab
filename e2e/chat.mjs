// End-to-end check of chatting with a paper (P1.M6.UI.1–3, design language §17.14).
//
//   node e2e/chat.mjs <reader.exe> <scratch-dir> <out-dir>
//
// Without a model: a question in the Assistant tab ends in "not checked" with the passages found as
// page chips; a chip opens its page and marks the passage; the chat is kept, listed and renamed; a
// chat over all open papers keeps both.
// The composer (§17.18): Enter sends and Ctrl+Enter adds a line, swapped by Settings → Send with; it
// grows with its text; Web turns on (allowing the network) and off.
// With a model (EP_LLM_DIR names a folder with a known GGUF): the answer streams, cites page 2 with a
// chip, and Stop ends an answer that is kept as stopped; with Web on, the answer is formatted and
// cites the web in its own colour. Scholarly sources and Wikipedia are recorded replies throughout.

import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { launch as launchApp, sleep } from "./lib.mjs";

const [exe, scratch, out] = process.argv.slice(2);
const root = resolve(import.meta.dirname, "..");
const paper = join(root, ".fixtures/papers/arxiv-2111.12066v2.pdf");
const other = join(root, ".fixtures/papers/arxiv-2311.07440v2.pdf");
const llm = process.env.EP_LLM_DIR;
const QUESTION = "How much cost saving can MPC-based control give compared to rule-based control?";
// Answered right by Qwen3-4B in the golden chat set (page 2).
const ANSWERED = "Which architecture do the authors start from to learn control-oriented models of real systems?";
const report = {};
const failures = [];
const check = (name, ok, detail) => {
  report[name] = { ok, ...detail };
  if (!ok) failures.push(name);
};
mkdirSync(out, { recursive: true });

async function open(name, port, files = [paper]) {
  const data = join(scratch, name);
  const webview = join(scratch, `${name}-webview`);
  rmSync(data, { recursive: true, force: true });
  rmSync(webview, { recursive: true, force: true });
  const s = await launchApp({ exe, args: files, data, webview, port, out, consoleLog: [] });
  await s.until(`document.querySelector(".pane.focused img.page-canvas")`, 20000);
  return s;
}
const click = (s, sel, text) =>
  s.js(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(sel)})].find((x) => ${text ? `x.textContent.trim().startsWith(${JSON.stringify(text)})` : "true"}); e?.click(); return !!e; })()`);
/** Open the Assistant tab and wait until the paper is indexed. */
async function assistant(s, n = 1) {
  await s.key("a", { ctrl: true, shift: true });
  const shown = await s.until(`document.querySelector(".chat-panel .chat-ask textarea") ? true : null`, 4000);
  const papers = await s.until(`(async () => { const l = await window.__TAURI_INTERNALS__.invoke("bus_call", { command: "knowledge.index_status", input: { scope: null }, deadlineMs: null, approved: [] }); return l?.length >= ${n} && l.every((x) => x.passages > 5) ? l.map((x) => x.paper) : null; })()`, 90000);
  return { shown, papers };
}
async function ask(s, q) {
  // A question is taken only once the last one is done (Send, not Stop, in the composer).
  await s.until(`document.querySelector(".chat-ask .chat-send.stop") ? null : true`, 30000);
  await s.js(`document.querySelector(".chat-ask textarea").focus()`);
  await s.send("Input.insertText", { text: q });
  for (const type of ["rawKeyDown", "keyUp"]) await s.send("Input.dispatchKeyEvent", { type, key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
}
/** The answer of the last turn once it is done: status, words and chips. */
const lastTurn = (s, ms) =>
  s.until(
    `(() => { if (document.querySelector(".chat-panel .spinner")) return null; const a = [...document.querySelectorAll(".chat-turn .chat-answer")].at(-1); return a ? { status: a.dataset.status, text: a.textContent, chips: [...a.querySelectorAll(".explain-evidence .loc-chip, p .loc-chip")].map((c) => c.textContent) } : null; })()`,
    ms,
  );

/** A key with modifiers (2: Ctrl); `text` types it as well (a new line in a text box). */
async function press(s, key, modifiers = 0, text) {
  const code = key === "Enter" ? { code: "Enter", windowsVirtualKeyCode: 13 } : { code: key, windowsVirtualKeyCode: key.toUpperCase().charCodeAt(0) };
  await s.send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", key, modifiers, ...code, ...(text ? { text } : {}) });
  await s.send("Input.dispatchKeyEvent", { type: "keyUp", key, modifiers, ...code });
}
/** Settings → Assistant → Send with. */
async function sendWith(s, value) {
  await s.key(",", { ctrl: true });
  await s.until(`document.querySelector(".ep-dialog .settings") ? true : null`, 5000);
  const set = await s.js(`(() => { const row = [...document.querySelectorAll(".ep-dialog .settings-row")].find((r) => r.textContent.startsWith("Send with")); const sel = row?.querySelector("select"); if (!sel) return false; sel.value = ${JSON.stringify(value)}; sel.dispatchEvent(new Event("change", { bubbles: true })); return true; })()`);
  await click(s, ".ep-dialog button", "Close");
  const closed = await s.until(`document.querySelector(".ep-dialog") ? null : true`, 3000);
  return set && closed === true;
}
const turns = (s) => s.js(`document.querySelectorAll(".chat-turns .chat-turn").length`);
const box = (s) => s.js(`(() => { const t = document.querySelector(".chat-ask textarea"); return { value: t.value, height: t.getBoundingClientRect().height }; })()`);

// Every scholarly source and Wikipedia answer from recorded replies: nothing reaches the network.
process.env.EP_SCHOLAR_REPLAY = join(root, "fixtures/replay/scholar");

// ---- no model ---------------------------------------------------------------------------------
delete process.env.EP_LLM_DIR;
{
  const s = await open("chat-none", 9360, [other, paper]);
  try {
    const { shown, papers } = await assistant(s, 2);
    check("assistant_tab_opens_and_papers_are_indexed", shown === true && papers?.length === 2, { papers });
    const t0 = Date.now();
    await ask(s, QUESTION);
    const turn = await lastTurn(s, 15000);
    await s.shot("chat-no-model.png");
    check("no_model_shows_the_passages_found", turn?.status === "unsupported" && turn.chips.length > 0 && /settings/i.test(turn.text), { turn, ms: Date.now() - t0 });
    // A chip opens its page and marks the passage.
    await click(s, ".chat-answer .explain-evidence .loc-chip");
    const marked = await s.until(`document.querySelectorAll(".pane.focused .hit").length > 0 ? document.querySelectorAll(".pane.focused .hit").length : null`, 5000);
    await s.shot("chat-cite-opened.png");
    check("a_chip_marks_its_passage", !!marked, { marked });
    // The chat is kept, listed and renamed.
    await click(s, '.chat-head [aria-label^="Chats"]');
    const listed = await s.until(`document.querySelectorAll(".chat-list .chat-row").length || null`, 3000);
    const kept = await s.call("knowledge.chats", { scope: null });
    check("chat_is_kept_and_listed", listed === 1 && kept?.length === 1 && kept[0].turns === 1 && kept[0].scope?.papers?.length === 1, { listed, kept });
    if (kept?.[0]) await s.call("knowledge.rename_chat", { id: kept[0].id, title: "Savings" });
    const renamed = await s.call("knowledge.chat", { id: kept?.[0]?.id });
    check("chat_is_renamed", renamed?.title === "Savings", { title: renamed?.title });
    // Several papers: a new chat over all open papers.
    await click(s, '.chat-head [aria-label^="Chats"]');
    await click(s, '.chat-ask .chat-tool[aria-label="What to ask about"]');
    await click(s, '.chat-ask .chat-menu [role="menuitem"]', "All open papers");
    await ask(s, "Which methods are compared in these papers?");
    const several = await lastTurn(s, 15000);
    const all = await s.call("knowledge.chats", { scope: null });
    const wide = all?.find((c) => c.id !== kept?.[0]?.id);
    await s.shot("chat-several-papers.png");
    check("chat_over_several_papers", wide?.scope?.papers?.length === 2 && several?.chips.length > 0, { several, scope: wide?.scope });

    // The composer: Ctrl+Enter is a new line and the box grows; Enter sends.
    const n0 = await turns(s);
    await s.js(`document.querySelector(".chat-ask textarea").focus()`);
    const one = await box(s);
    await s.send("Input.insertText", { text: "first line" });
    await press(s, "Enter", 2);
    await s.send("Input.insertText", { text: "second line" });
    await sleep(100);
    const two = await box(s);
    const n1 = await turns(s);
    const look = await s.js(`(() => { const a = document.querySelector(".chat-ask"); const send = a.querySelector(".chat-send"); const r = a.getBoundingClientRect(); return { radius: getComputedStyle(a).borderRadius, send: send?.getAttribute("aria-label"), round: send ? getComputedStyle(send).borderRadius : "", tools: [...a.querySelectorAll(".chat-tools > button, .chat-tools .chat-toggle")].map((b) => b.getAttribute("aria-label") || b.textContent.trim()), inside: [...a.querySelectorAll(".chat-tools *")].every((e) => { const b = e.getBoundingClientRect(); return b.width === 0 || (b.left >= r.left - 0.5 && b.right <= r.right + 0.5); }) }; })()`);
    await s.shot("chat-composer.png");
    await press(s, "Enter");
    const n2 = await s.until(`document.querySelectorAll(".chat-turns .chat-turn").length > ${n1} ? document.querySelectorAll(".chat-turns .chat-turn").length : null`, 5000);
    await lastTurn(s, 15000);
    check("composer_ctrl_enter_new_line_enter_sends", two.value === "first line\nsecond line" && two.height > one.height && n1 === n0 && n2 === n0 + 1 && look.inside && look.send === "Send" && look.tools.includes("What to ask about") && look.tools.includes("Web"),
      { one, two, n0, n1, n2, look },
    );

    // Settings → Send with Ctrl+Enter: Enter adds a line, Ctrl+Enter sends.
    const set = await sendWith(s, "ctrl-enter");
    const hint = await s.js(`document.querySelector(".chat-hint")?.textContent`);
    await s.js(`document.querySelector(".chat-ask textarea").focus()`);
    await s.send("Input.insertText", { text: "one" });
    await press(s, "Enter", 0, "\r");
    await s.send("Input.insertText", { text: "two" });
    await sleep(100);
    const swapped = await box(s);
    const m1 = await turns(s);
    await press(s, "Enter", 2);
    const m2 = await s.until(`document.querySelectorAll(".chat-turns .chat-turn").length > ${m1} ? document.querySelectorAll(".chat-turns .chat-turn").length : null`, 5000);
    await lastTurn(s, 15000);
    const back = await sendWith(s, "enter");
    check("send_key_follows_the_setting", set && back && /^Ctrl\+Enter to send/.test(hint ?? "") && swapped.value === "one\ntwo" && m2 === m1 + 1, { set, hint, swapped, m1, m2 });

    // Web: on allows the network and is shown pressed; off again.
    const netBefore = (await s.call("knowledge.network_setting", null))?.allowed;
    await click(s, ".chat-ask .chat-toggle.web");
    const on = await s.until(`document.querySelector(".chat-toggle.web")?.getAttribute("aria-pressed") === "true" ? true : null`, 3000);
    const netAfter = (await s.call("knowledge.network_setting", null))?.allowed;
    await s.shot("chat-web-on.png");
    await click(s, ".chat-ask .chat-toggle.web");
    const off = await s.until(`document.querySelector(".chat-toggle.web")?.getAttribute("aria-pressed") === "false" ? true : null`, 3000);
    check("web_toggle_allows_the_network_and_turns_off", netBefore === false && on && netAfter === true && off, { netBefore, on, netAfter, off });
  } finally {
    s.app.kill();
  }
}

// ---- with a model -----------------------------------------------------------------------------
if (llm) {
  process.env.EP_LLM_DIR = llm;
  const s = await open("chat-model", 9361);
  try {
    const { papers } = await assistant(s);
    const t0 = Date.now();
    await ask(s, ANSWERED);
    const streamed = await s.until(`document.querySelector(".chat-panel .spinner") && /\\w{3}/.test([...document.querySelectorAll(".chat-turn .chat-answer")].at(-1)?.textContent ?? "") ? true : null`, 120000);
    const turn = await lastTurn(s, 120000);
    const ms = Date.now() - t0;
    await s.shot("chat-answer.png");
    check("answer_cites_page_2", ["supported", "partly"].includes(turn?.status) && /physics[- ]informed|PINN/i.test(turn.text) && turn.chips.some((c) => /\b2\b/.test(c)), { streamed, turn, ms });
    // Stop.
    await ask(s, "Explain in detail how the physics informed network is trained and what its inputs are.");
    await s.until(`document.querySelector(".chat-panel .spinner") ? true : null`, 10000);
    await sleep(1500);
    await click(s, ".chat-ask .chat-send.stop");
    const stopped = await lastTurn(s, 10000);
    check("stop_keeps_the_answer_as_stopped", stopped?.status === "stopped", { stopped });
    const kept = await s.call("knowledge.chats", { scope: { papers } });
    check("both_turns_are_kept", kept?.[0]?.turns === 2, { kept });
    // The paper cannot answer; asked of outside sources, the answer is labelled (KNO.6).
    await ask(s, "Which quantum computer was used to train the networks?");
    const notSaid = await lastTurn(s, 120000);
    const before = (await s.call("knowledge.network_log", { limit: 50 }))?.length ?? 0;
    await click(s, ".chat-turn .chat-answer .link-button", "Ask outside sources");
    const outside = await s.until(`(() => { if (document.querySelector(".chat-panel .spinner")) return null; const a = [...document.querySelectorAll(".chat-turn .chat-answer")].at(-1); return a && a.dataset.status !== "cannot_answer" ? { status: a.dataset.status, label: a.querySelector(".chat-outside-label")?.textContent ?? "", sources: [...a.querySelectorAll(".chat-outside-sources li")].map((l) => l.textContent), text: a.textContent } : null; })()`, 120000);
    const asked = await s.call("knowledge.network_log", { limit: 50 });
    await s.shot("chat-outside.png");
    check("cannot_answer_then_outside_sources_labelled", notSaid?.status === "cannot_answer" && before === 0 && outside?.status === "outside" && /Outside the paper/.test(outside.label) && outside.sources.some((x) => /Quantum annealing/.test(x)) && asked?.some((e) => e.url.includes("search=quantum")), { notSaid: notSaid?.status, outside, asked: asked?.length });
    // Web on: the answer is formatted Markdown and cites the web in its own colour (§17.18).
    await click(s, ".chat-ask .chat-toggle.web");
    await ask(s, "What is a physics-informed neural network? Answer as a short list.");
    const webbed = await s.until(`(() => { if (document.querySelector(".chat-panel .spinner")) return null; const a = [...document.querySelectorAll(".chat-turn .chat-answer")].at(-1); if (!a) return null; const chip = a.querySelector(".web-chip"); const paper = a.querySelector(".loc-chip"); return { status: a.dataset.status, web: [...a.querySelectorAll(".web-chip")].map((c) => c.textContent), paper: !!paper, colours: chip && paper ? [getComputedStyle(chip).color, getComputedStyle(paper).color] : null, raw: /\\*\\*|^\\s*[-*] /m.test(a.querySelector(".rich-text")?.textContent ?? ""), list: !!a.querySelector(".rich-text li") }; })()`, 180000);
    const wiki = (await s.call("knowledge.network_log", { limit: 50 }))?.some((e) => e.url.includes("wikipedia.org") && e.url.includes("physics"));
    await s.shot("chat-web-answer.png");
    check("web_answer_formatted_and_cites_the_web_apart", wiki && ["supported", "partly", "outside"].includes(webbed?.status) && webbed.web.some((w) => /Wikipedia/.test(w)) && !webbed.raw && (!webbed.colours || webbed.colours[0] !== webbed.colours[1]),
      { wiki, webbed },
    );
  } finally {
    s.app.kill();
  }
}

writeFileSync(join(out, "chat.json"), JSON.stringify(report, null, 2));
console.log(JSON.stringify(report, null, 2));
console.log(failures.length === 0 ? "PASS" : `FAIL: ${failures.join(", ")}`);
process.exit(failures.length === 0 ? 0 : 1);
