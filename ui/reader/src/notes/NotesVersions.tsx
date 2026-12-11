// Earlier versions of a paper's notes (notes-writing §7): a view of the Notes tab built like the
// History panel. Versions grouped by day, one line each (time, plain words, length and change);
// a click opens one, formatted and read-only, with Restore. Nothing changes until Restore.

import type { NotesVersion } from "@electropaper/bindings";
import { Button, Icon, IconButton, Skeleton, showToast, t } from "@electropaper/kit";
import { For, type JSX, Show, createResource, createSignal, onCleanup, onMount } from "solid-js";

import { bus } from "../host";
import { RichText } from "../text/RichText";
import { type Block, type Inline, plainText, toBlocks } from "../text/blocks";
import { flush, loadNotes, notesOf } from "./state";

/** The words of a Markdown text, without its marks (`#`, `>`, `- [ ]`, `**`…). */
function words(md: string): string {
  const inl = (xs: Inline[]): string => plainText(xs);
  const of = (b: Block): string => {
    switch (b.t) {
      case "p":
      case "h":
        return inl(b.children);
      case "list":
        return b.items.map((i) => i.blocks.map(of).join(" ")).join(" · ");
      case "quote":
        return b.blocks.map(of).join(" ");
      case "code":
        return b.text;
      case "math":
        return b.latex;
      case "table":
        return [...b.head, ...b.rows.flat()].map(inl).join(" ");
      default:
        return "";
    }
  };
  return toBlocks(md).map(of).join(" ").replace(/\s+/g, " ").trim();
}

const DAY = 86_400_000;
const startOfDay = (ms: number): number => new Date(ms).setHours(0, 0, 0, 0);
const dayName = (ms: number): string => {
  const d = startOfDay(ms);
  const today = startOfDay(Date.now());
  if (d === today) return t("notes.today");
  if (d === today - DAY) return t("notes.yesterday");
  return new Date(ms).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: new Date(ms).getFullYear() === new Date().getFullYear() ? undefined : "numeric" });
};
const time = (ms: number): string => new Date(ms).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
const count = (n: number): string => n.toLocaleString("en-GB");

interface Row {
  v: NotesVersion;
  /** Change in characters from the version before (none for the oldest). */
  change: number | null;
}

export function NotesVersions(props: { paper: string; onClose: () => void }): JSX.Element {
  const [versions] = createResource(
    () => props.paper,
    async (paper) => {
      await flush(paper);
      return bus("workspace.notes_history", { paper }).catch((): NotesVersion[] => []);
    },
  );
  const [open, setOpen] = createSignal<number | null>(null);
  const [text] = createResource(
    () => (open() === null ? null : ([props.paper, open()!] as const)),
    ([paper, version]) => bus("workspace.notes_version", { paper, version }).then((n) => n.text).catch((): null => null),
  );
  const current = (): number | undefined => notesOf(props.paper)?.version;

  const days = (): { day: string; rows: Row[] }[] => {
    const all = versions() ?? [];
    const out: { day: string; rows: Row[] }[] = [];
    all.forEach((v, i) => {
      const older = all[i + 1];
      const row = { v, change: older ? Number(v.chars) - Number(older.chars) : null };
      const day = dayName(v.saved_ms);
      if (out.at(-1)?.day === day) out.at(-1)!.rows.push(row);
      else out.push({ day, rows: [row] });
    });
    return out;
  };

  const restore = async (version: number): Promise<void> => {
    await bus("workspace.restore_notes", { paper: props.paper, version });
    await loadNotes(props.paper);
    showToast(t("notes.restored"));
    props.onClose();
  };

  const onKey = (e: KeyboardEvent): void => {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    if (open() !== null) setOpen(null);
    else props.onClose();
  };
  let root!: HTMLDivElement;
  // Focus goes to the list (not Back, whose tip would cover the title).
  onMount(() => queueMicrotask(() => (root.querySelector<HTMLElement>(".nv-row") ?? root).focus()));
  onCleanup(() => setOpen(null));

  return (
    <div class="nv" ref={root} tabindex="-1" onKeyDown={onKey}>
      <div class="nv-head">
        <IconButton class="nv-back" icon="arrow-left" size="sm" label={t("notes.back")} onClick={props.onClose} />
        <h3 class="nv-title">{t("notes.history")}</h3>
        <span class="muted small nv-count">
          {(versions()?.length ?? 0) === 1 ? t("notes.versions_one") : t("notes.versions", { n: versions()?.length ?? 0 })}
        </span>
      </div>
      <Show when={!versions.loading} fallback={<Skeleton lines={5} />}>
        <Show
          when={(versions()?.length ?? 0) > 0}
          fallback={
            <div class="nv-none">
              <p>{t("notes.no_history")}</p>
              <p class="muted small">{t("notes.no_history_detail")}</p>
            </div>
          }
        >
          <div class="nv-list">
            <For each={days()}>
              {(d) => (
                <section class="nv-day" aria-label={d.day}>
                  <h4 class="nv-day-name">{d.day}</h4>
                  <ul>
                    <For each={d.rows}>
                      {(r) => {
                        const n = (): number => Number(r.v.version);
                        const isOpen = (): boolean => open() === n();
                        // What was written then; when text was only taken out, say so; the oldest
                        // shows how the notes began.
                        const said = words(r.v.changed ?? "");
                        const plain = said || (r.change !== null && r.change < 0 ? "" : words(r.v.preview));
                        const removed = !said && r.change !== null && r.change < 0;
                        return (
                          <li class="nv-item" classList={{ open: isOpen() }}>
                            <button type="button" class="nv-row" aria-expanded={isOpen()} onClick={() => setOpen(isOpen() ? null : n())}>
                              <span class="nv-time">{time(r.v.saved_ms)}</span>
                              <span class="nv-main">
                                <span class="nv-text" classList={{ "nv-empty": !plain }} title={plain || undefined}>
                                  {plain || (removed ? t("notes.only_removed") : t("notes.empty_notes"))}
                                </span>
                                <span class="nv-meta">
                                  {t("notes.chars", { n: count(Number(r.v.chars)) })}
                                  <Show when={r.change !== null && r.change !== 0}>
                                    <span class="nv-change" data-sign={r.change! > 0 ? "plus" : "minus"}>
                                      {r.change! > 0 ? `+${count(r.change!)}` : `−${count(-r.change!)}`}
                                    </span>
                                  </Show>
                                </span>
                              </span>
                              <Show when={n() === current()}>
                                <span class="nv-current">{t("notes.current")}</span>
                              </Show>
                              <Icon name={isOpen() ? "chevron-up" : "chevron-down"} size={14} />
                            </button>
                            <Show when={isOpen()}>
                              <div class="nv-open">
                                <Show when={!text.loading} fallback={<Skeleton lines={3} />}>
                                  <div class="nv-preview" tabindex="0">
                                    <Show when={(text() ?? "").trim()} fallback={<p class="muted nv-empty">{text() === null ? t("notes.version_unreadable") : t("notes.empty_notes")}</p>}>
                                      <RichText text={text() ?? ""} />
                                    </Show>
                                  </div>
                                </Show>
                                <div class="nv-actions">
                                  <Show when={n() !== current()} fallback={<span class="muted small">{t("notes.is_current")}</span>}>
                                    <Button variant="primary" icon="history" onClick={() => void restore(n())}>
                                      {t("notes.restore_version")}
                                    </Button>
                                  </Show>
                                  <Button variant="quiet" onClick={() => setOpen(null)}>
                                    {t("common.close")}
                                  </Button>
                                </div>
                              </div>
                            </Show>
                          </li>
                        );
                      }}
                    </For>
                  </ul>
                </section>
              )}
            </For>
          </div>
        </Show>
      </Show>
    </div>
  );
}
