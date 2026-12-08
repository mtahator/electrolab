// Chatting with papers (P1.M6.UI.1–3, design §17.14): the chat in view, its answer while it is
// made, and Stop. State lives outside the view so closing the panel does not lose an answer.

import type { BusError, Chat, ChatInfo, ChatTurn, PaperScope } from "@electropaper/bindings";
import { createSignal } from "solid-js";

import { bus, cancelCall, onBusEvent } from "../host";

/** Where an answer is (event `knowledge.chatting`). */
export type ChatStep = "searching" | "finding" | "web" | "answering" | "checking" | "done";

/** The answer being made. */
export interface Asking {
  id: string;
  question: string;
  step: ChatStep;
  text: string;
  /** The chat it goes into (from the first event, for a new chat). */
  chat?: string;
}

const [chat, setChat] = createSignal<Chat | null>(null);
const [scope, setScope] = createSignal<PaperScope | null>(null);
const [asking, setAsking] = createSignal<Asking | null>(null);
const [failure, setFailure] = createSignal<string | null>(null);
const [chats, setChats] = createSignal<ChatInfo[]>([]);

/** Web beside the papers (design §17.18): remembered in this window until turned off. */
function readWeb(): boolean {
  try {
    return globalThis.sessionStorage?.getItem("ep.chat-web") === "1";
  } catch {
    return false;
  }
}
const [web, setWebSignal] = createSignal(readWeb());

export { asking, chat, chats, failure, scope, web };

export function setWeb(on: boolean): void {
  setWebSignal(on);
  try {
    globalThis.sessionStorage?.setItem("ep.chat-web", on ? "1" : "0");
  } catch {
    // A convenience.
  }
}

let listening = false;

function listen(): void {
  if (listening) return;
  listening = true;
  void onBusEvent("knowledge.chatting", (e) => {
    const d = e.data as { id: string; chat: string; step: ChatStep; text?: string | null };
    setAsking((a) => (a && a.id === d.id ? { ...a, chat: d.chat, step: d.step, text: d.text ?? a.text } : a));
  });
}

/** The papers a new chat is about; a chat in view keeps its own. */
export function chooseScope(s: PaperScope | null): void {
  setScope(s);
  if (chat() && JSON.stringify(chat()?.scope) !== JSON.stringify(s)) setChat(null);
}

/** Start again with no chat in view. */
export function newChat(): void {
  stopAnswer();
  setChat(null);
  setFailure(null);
}

/** The chats about a paper. */
export async function loadChats(paper: string): Promise<void> {
  setChats(await bus("knowledge.chats", { scope: { papers: [paper] } }).catch(() => []));
}

/** Show a kept chat. */
export async function openChat(id: string): Promise<void> {
  stopAnswer();
  const c = await bus("knowledge.chat", { id }).catch(() => null);
  setChat(c);
  if (c) setScope(c.scope);
  setFailure(null);
}

/** Ask a question in the chat in view (a new chat when none); `outside`: the papers could not answer
 * it and the person asks outside sources (P1.M6.KNO.6). The web is asked too while Web is on. */
export async function ask(question: string, outside = false): Promise<ChatTurn | null> {
  const q = question.trim();
  if (!q || asking()) return null;
  listen();
  setFailure(null);
  const id = crypto.randomUUID();
  setAsking({ id, question: q, step: "searching", text: "" });
  const c = chat();
  try {
    const turn = await bus(
      "knowledge.paper_chat",
      { chat: c?.id ?? null, scope: c ? null : scope(), question: q, outside, web: web(), stream: { id } },
      { id },
    );
    // The turn is kept by the engine; read the chat back (a new one is named by the events).
    const kept = c?.id ?? asking()?.chat;
    if (kept) setChat(await bus("knowledge.chat", { id: kept }).catch(() => c));
    return turn;
  } catch (e) {
    const err = e as BusError;
    if (err.error?.code !== "cancelled") setFailure(err.message ?? String(e));
    const cur = chat();
    if (cur) setChat(await bus("knowledge.chat", { id: cur.id }).catch(() => cur));
    return null;
  } finally {
    setAsking((a) => (a?.id === id ? null : a));
  }
}

/** Stop the answer being made; what is there is kept as stopped. */
export function stopAnswer(): void {
  const a = asking();
  if (a) void cancelCall(a.id);
}

/** Rename a chat. */
export async function renameChat(id: string, title: string): Promise<void> {
  await bus("knowledge.rename_chat", { id, title });
  if (chat()?.id === id) setChat((c) => (c ? { ...c, title } : c));
  setChats((l) => l.map((x) => (x.id === id ? { ...x, title } : x)));
}

/** Remove a chat. */
export async function removeChat(id: string): Promise<void> {
  await bus("knowledge.remove_chat", { id });
  if (chat()?.id === id) setChat(null);
  setChats((l) => l.filter((x) => x.id !== id));
}
