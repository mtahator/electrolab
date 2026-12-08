// References and scholarly sources (P1.M6.UI.4–7, design §17.15): a paper's reference list with
// what is known of each entry, the person's network choice, and the log of what was asked.

import type { NetworkEntry, NetworkSetting, ReferenceEntry, ScholarName, Work as WorkData, WorkIds, WorkLinks } from "@electropaper/bindings";
import { createSignal } from "solid-js";

import { bus, onBusEvent } from "../host";

/** A work with every list and group present (the engine leaves empty ones out). */
export type Work = WorkData & { ids: WorkIds; links: WorkLinks; authors: string[]; sources: ScholarName[]; open_access: boolean };
/** A reference entry with its work made whole. */
export type Entry = Omit<ReferenceEntry, "work"> & { work: Work | null; resolved: boolean };

/** Fill in what the engine left out. */
export function whole(w: WorkData): Work {
  return { ...w, ids: w.ids ?? {}, links: w.links ?? {}, authors: w.authors ?? [], sources: w.sources ?? [], open_access: w.open_access ?? false };
}
const entry = (r: ReferenceEntry): Entry => ({ ...r, work: r.work ? whole(r.work) : null, resolved: r.resolved ?? false });

const [network, setNetworkSignal] = createSignal<{ allowed: boolean }>({ allowed: false });
const setting = (s: NetworkSetting): { allowed: boolean } => ({ allowed: s.allowed ?? false });
const [netLog, setNetLog] = createSignal<NetworkEntry[]>([]);
/** A request was made in the last few seconds (status line). */
const [netBusy, setNetBusy] = createSignal(false);

export { netBusy, netLog, network };

let started = false;
let quiet: ReturnType<typeof setTimeout> | undefined;

/** Read the network choice and follow requests as they are made. */
export function startNetwork(): void {
  if (started) return;
  started = true;
  void bus("knowledge.network_setting", null)
    .then((s) => setNetworkSignal(setting(s)))
    .catch(() => undefined);
  void onBusEvent("knowledge.network", (e) => {
    const entry = e.data as NetworkEntry;
    setNetLog((l) => [entry, ...l].slice(0, 500));
    if (!entry.cached) {
      setNetBusy(true);
      clearTimeout(quiet);
      quiet = setTimeout(() => setNetBusy(false), 2500);
    }
  });
}

/** The log as the engine keeps it. */
export async function loadNetLog(): Promise<void> {
  setNetLog(await bus("knowledge.network_log", { limit: 500 }).catch(() => []));
}

/** Allow or stop asking scholarly sources. */
export async function setNetwork(s: NetworkSetting): Promise<void> {
  setNetworkSignal(setting(await bus("knowledge.set_network", s)));
  refs.clear();
}

const refs = new Map<string, Promise<Entry[]>>();

/** A paper's reference list (kept until something is looked up). */
export function referencesOf(paper: string): Promise<Entry[]> {
  let p = refs.get(paper);
  if (!p) {
    p = bus("knowledge.references", { paper })
      .then((l) => l.map(entry))
      .catch(() => []);
    refs.set(paper, p);
  }
  return p;
}

/** One entry as a work: looked up when the network is allowed, else from the entry. */
export async function resolve(paper: string, index: number): Promise<Work> {
  const w = await bus("knowledge.resolve_reference", { paper, index, network: network().allowed });
  if (network().allowed) refs.delete(paper);
  return whole(w);
}

/** Papers citing a work, or related to it. */
export async function citing(work: Work): Promise<Work[]> {
  return (await bus("knowledge.citing", { work, limit: 10 })).map(whole);
}
export async function related(work: Work): Promise<Work[]> {
  return (await bus("knowledge.related", { work, limit: 10 })).map(whole);
}
/** Works matching words. */
export async function search(query: string, limit = 5): Promise<Work[]> {
  return (await bus("knowledge.scholar_search", { query, limit })).map(whole);
}

/** Add a work's open-access copy to the library; the new paper's id. */
export async function fetchCopy(work: Work): Promise<string> {
  const r = await bus("knowledge.fetch_fulltext", { work });
  return r.paper;
}

let opener: (id: string) => void = () => undefined;
/** How a paper of the library is opened in a tab (set by the app). */
export function useOpener(f: (id: string) => void): void {
  opener = f;
}
/** Open a paper of the library in a tab. */
export function openPaper(id: string): void {
  opener(id);
}

/** "Raissi, Perdikaris, Karniadakis · J. Comput. Phys. · 2019". */
export function byline(w: Work): string {
  const a = w.authors.length > 3 ? `${w.authors.slice(0, 3).join(", ")} et al.` : w.authors.join(", ");
  return [a, w.venue, w.year].filter((x) => x !== undefined && x !== null && x !== "").join(" · ");
}

/** A citation to paste: authors (year). Title. Venue. DOI. */
export function citation(w: Work): string {
  const a = w.authors.length > 3 ? `${w.authors.slice(0, 3).join(", ")}, et al.` : w.authors.join(", ");
  const parts = [`${a}${w.year ? ` (${w.year})` : ""}.`, `${w.title}.`];
  if (w.venue) parts.push(`${w.venue}.`);
  if (w.ids.doi) parts.push(`https://doi.org/${w.ids.doi}`);
  else if (w.ids.arxiv) parts.push(`arXiv:${w.ids.arxiv}`);
  return parts.join(" ");
}
