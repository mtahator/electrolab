// Supplementary files of papers (plan 2026-12-12 C7): kept here for the library and the viewer,
// refreshed when the Workspace engine says they changed.

import type { Attachment, BlobRef } from "@electropaper/bindings";
import { open } from "@tauri-apps/plugin-dialog";
import { t } from "@electropaper/kit";
import { createSignal } from "solid-js";

import { bus, onBusEvent } from "../host";
import { whyNot } from "../library";
import { type Failed, eachFile, listFailed } from "../shell/batch";

const [all, setAll] = createSignal<Attachment[]>([]);

/** Every attached file of the library. */
export const attachments = all;

export async function refreshAttachments(): Promise<void> {
  setAll(await bus("workspace.attachments", {}).catch(() => []));
}

void onBusEvent("workspace.attachments_changed", () => void refreshAttachments()).catch(() => {});
void onBusEvent("workspace.opened", () => void refreshAttachments()).catch(() => {});

/** The files attached to a paper. */
export function attachmentsOf(paper: string): Attachment[] {
  return all().filter((a) => a.paper === paper);
}

/** Papers of the library that are another paper's SI PDF (listed under that paper). */
export function supplementPapers(): Set<string> {
  return new Set(all().flatMap((a) => (a.as_paper ? [a.as_paper] : [])));
}

/** Ask for files and attach them to a paper, each on its own: what was attached, and the files
 *  that were not (by name) with why. */
export async function attachFiles(paper: string, title: string): Promise<{ attached: number; failed: Failed[] }> {
  const picked = await open({ title, multiple: true, directory: false, filters: [{ name: "PDF, CSV, TSV", extensions: ["pdf", "csv", "tsv", "tab", "txt"] }] });
  const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
  const { done, failed } = await eachFile(paths, (path) => bus("workspace.attach", { paper, path }), whyNot(t("supplement.unsupported")));
  await refreshAttachments();
  return { attached: done.length, failed };
}

/** One message for the files that were not attached. */
export function notAttached(failed: readonly Failed[]): string {
  const [one] = failed;
  return failed.length === 1 && one ? t("supplement.not_attached_one", { name: one.name, why: one.why }) : t("supplement.not_attached", { n: failed.length, list: listFailed(failed) });
}

export async function detach(paper: string, file: BlobRef): Promise<void> {
  await bus("workspace.detach", { paper, file });
  await refreshAttachments();
}

/** The sheet open beside the paper. */
export const [sheetOpen, setSheetOpen] = createSignal<Attachment | null>(null);

/** Open an attached file: a sheet beside the paper; an SI PDF (at `label`) is opened by the app. */
export const supplements = {
  open: (a: Attachment, _label: string | null): void => {
    if (a.kind !== "pdf") setSheetOpen(a);
  },
};
