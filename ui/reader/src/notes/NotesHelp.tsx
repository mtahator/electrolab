// Help on what can be written in the notebook (notes-writing §8): every command with one sentence,
// what to type (with Copy) and how it looks, drawn by the shared text engine. A search filters.

import { Button, Dialog, IconButton, showToast, t } from "@electropaper/kit";
import { For, type JSX, Show, createMemo, createSignal } from "solid-js";

import { RichText, copyText } from "../text/RichText";
import { HELP_GROUPS, type HelpRow, findHelp } from "./help";

function Keys(props: { keys: string }): JSX.Element {
  return (
    <span class="nh-keys">
      <For each={props.keys.split("+")}>{(k) => <kbd class="nh-kbd">{k}</kbd>}</For>
    </span>
  );
}

function Row(props: { row: HelpRow }): JSX.Element {
  const r = props.row;
  return (
    <li class="nh-row">
      <div class="nh-what">
        <span class="nh-name">{r.name}</span>
        <span class="nh-about">{r.about}</span>
      </div>
      <Show
        when={r.kind !== "keys"}
        fallback={
          <div class="nh-type nh-type-keys">
            <Keys keys={r.type} />
          </div>
        }
      >
        <div class="nh-type">
          <span class="nh-label">{t("notes.help_type")}</span>
          <div class="nh-code">
            <pre>{r.type}</pre>
            <Show when={r.kind === "md"}>
              <IconButton
                icon="copy"
                size="sm"
                label={t("notes.help_copy")}
                onClick={() => {
                  copyText(r.type);
                  showToast(t("text.copied"));
                }}
              />
            </Show>
          </div>
        </div>
        <Show when={r.kind === "md"}>
          <div class="nh-looks">
            <span class="nh-label">{t("notes.help_looks")}</span>
            <div class="nh-drawn">
              <RichText text={r.type} still />
            </div>
          </div>
        </Show>
      </Show>
    </li>
  );
}

export function NotesHelp(props: { onClose: () => void }): JSX.Element {
  const [query, setQuery] = createSignal("");
  const found = createMemo(() => findHelp(query()));
  return (
    <Dialog
      title={t("notes.help")}
      size="lg"
      onCancel={props.onClose}
      actions={
        <Button variant="primary" onClick={props.onClose}>
          {t("common.close")}
        </Button>
      }
    >
      <div class="nh">
        <input
          class="ep-input nh-find"
          type="search"
          data-autofocus
          placeholder={t("notes.help_find")}
          aria-label={t("notes.help_find")}
          value={query()}
          onInput={(e) => setQuery(e.currentTarget.value)}
        />
        <div class="nh-list">
          <Show when={found().length > 0} fallback={<p class="muted nh-none">{t("notes.help_none")}</p>}>
            <For each={HELP_GROUPS.filter((g) => found().some((r) => r.group === g))}>
              {(g) => (
                <section class="nh-group" aria-label={t(`notes.help_group.${g}`)}>
                  <h3 class="nh-group-name">{t(`notes.help_group.${g}`)}</h3>
                  <ul>
                    <For each={found().filter((r) => r.group === g)}>{(r) => <Row row={r} />}</For>
                  </ul>
                </section>
              )}
            </For>
          </Show>
        </div>
      </div>
    </Dialog>
  );
}
