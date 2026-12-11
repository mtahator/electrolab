// The Notes tab of the right panel (guideline §10.2): the paper's notebook, its history, and the
// margin view switch for sticky notes.

import type { Paper } from "@electropaper/bindings";
import { IconButton, t } from "@electropaper/kit";
import { type JSX, Show, createEffect, createSignal, on } from "solid-js";

import { marginView, toggleMarginView } from "../shell/frame";
import { NotesEditor, continueNotesOf } from "./NotesEditor";
import { NotesVersions } from "./NotesVersions";
import { loadNotes, notesOf } from "./state";

export function NotesPanel(props: { paper: Paper }): JSX.Element {
  createEffect(on(() => props.paper.id, (id) => void loadNotes(id)));

  // Earlier versions take the place of the notebook until closed (notes-writing §7).
  const [versions, setVersions] = createSignal(false);
  createEffect(on(() => props.paper.id, () => setVersions(false), { defer: true }));

  return (
    <Show
      when={!versions()}
      fallback={<NotesVersions paper={props.paper.id} onClose={() => setVersions(false)} />}
    >
    <div class="notes-panel-body">
      <div class="notes-actions">
        <span class="muted small" aria-live="polite">
          {notesOf(props.paper.id)?.dirty ? t("notes.saving") : notesOf(props.paper.id)?.version ? t("notes.saved") : ""}
        </span>
        <span class="ep-spacer" />
        <IconButton icon="sparkles" size="sm" label={t("notes.continue")} shortcut="Ctrl+J" onClick={() => continueNotesOf(props.paper.id)} />
        <IconButton icon="messages-square" size="sm" label={t("notes.margin_view")} shortcut="Ctrl+Shift+M" pressed={marginView(props.paper.id)} onClick={() => toggleMarginView(props.paper.id)} />
        <IconButton icon="history" size="sm" label={t("notes.history")} pressed={versions()} onClick={() => setVersions(true)} />
      </div>
      {/* One editor per paper: switching papers starts a fresh editor (and its own undo). */}
      <Show when={notesOf(props.paper.id)?.loaded ? props.paper.id : null} keyed>
        {(id) => <NotesEditor paper={id} file={props.paper.file} />}
      </Show>
    </div>
    </Show>
  );
}
