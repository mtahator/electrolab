// What a link stands on (design connections-2026-12-16 §19.1): the methods and the equation both
// papers use, each paper's own name where they differ, what both cite, the terms of both texts
// and their closest sections. One list for the map's hover card, the link pane and the side panel.

import type { ConnectionShared, Relation } from "@electropaper/bindings";
import { type MessageKey, t } from "@electropaper/kit";
import { For, type JSX, Show } from "solid-js";

/** One line of the list: what kind of thing is shared, the thing, and how the papers write it. */
export interface SharedRow {
  tag: "method" | "equation" | "sources" | "terms" | "sections" | "other";
  label: string;
  text: string;
  detail: string;
}

/** How one thing stands to another, between their two names. */
export const relationWords = (r: Relation): string => t(`connections.rel.${r}` as MessageKey);

const same = (x: string, y: string): boolean => x.trim().toLowerCase() === y.trim().toLowerCase();

function methodRow(s: ConnectionShared): SharedRow {
  const [a, b] = [s.a ?? "", s.b ?? ""];
  if (s.relation && a && b) return { tag: "method", label: t("connections.shared.methods_related"), text: `${a} ${relationWords(s.relation)} ${b}`, detail: "" };
  if (a && b && !same(a, b)) return { tag: "method", label: t("connections.shared.method_names"), text: `${a} = ${b}`, detail: same(a, s.name) || same(b, s.name) ? "" : s.name };
  return { tag: "method", label: t("connections.shared.method"), text: s.name, detail: "" };
}

function equationRow(s: ConnectionShared): SharedRow {
  const [a, b] = [s.a ?? s.name, s.b ?? s.name];
  const steps = s.steps ?? [];
  const parts: string[] = [];
  if (!same(a, b)) parts.push(s.relation && steps.length ? `${a} ${relationWords(s.relation)} ${b}` : `${a} ↔ ${b}`);
  if (steps.length) parts.push(t("connections.shared.meet", { steps: steps.join(", ") }));
  else if (s.relation === "same_family") parts.push(t("connections.shared.family"));
  return { tag: "equation", label: t("connections.shared.equation"), text: s.name, detail: parts.join(" · ") };
}

/** The rows of a link, the strongest first as the engine gave them; terms are told on one line. */
export function sharedRows(shared: ConnectionShared[] | undefined): SharedRow[] {
  const rows: SharedRow[] = [];
  const terms: string[] = [];
  for (const s of shared ?? []) {
    if (s.channel === "method") rows.push(methodRow(s));
    else if (s.channel === "equation") rows.push(equationRow(s));
    else if (s.channel === "sources") {
      const parts = [s.cites ? t("connections.shared.cites") : "", s.count ? (s.count === 1 ? t("connections.shared.refs_one") : t("connections.shared.refs", { n: s.count })) : ""].filter(Boolean);
      if (parts.length) rows.push({ tag: "sources", label: t("connections.shared.sources"), text: parts.join(" · "), detail: "" });
    } else if (s.channel === "words") terms.push(s.name);
    else if (s.channel === "meaning") {
      if (s.a && s.b) rows.push({ tag: "sections", label: t("connections.shared.sections"), text: `${s.a} ↔ ${s.b}`, detail: "" });
    } else if (s.name) rows.push({ tag: "other", label: t("connections.shared.other"), text: s.name, detail: "" });
  }
  if (terms.length) {
    // Before the closest sections, after what is named.
    const at = rows.findIndex((r) => r.tag === "sections");
    rows.splice(at < 0 ? rows.length : at, 0, { tag: "terms", label: t("connections.shared.terms"), text: terms.join(" · "), detail: "" });
  }
  return rows;
}

/** A link in a few words: the first things it stands on ("finite element method · Poisson's equation"). */
export function sharedBrief(shared: ConnectionShared[] | undefined, most = 2): string {
  return sharedRows(shared)
    .filter((r) => r.tag === "method" || r.tag === "equation")
    .slice(0, most)
    .map((r) => r.text)
    .join(" · ");
}

export function SharedList(props: { shared: ConnectionShared[] | undefined; most?: number }): JSX.Element {
  const rows = (): SharedRow[] => sharedRows(props.shared);
  const shown = (): SharedRow[] => (props.most ? rows().slice(0, props.most) : rows());
  return (
    <Show when={rows().length}>
      <ul class="shared-list">
        <For each={shown()}>
          {(r) => (
            <li class="shared-row">
              <span class="shared-tag" data-tag={r.tag}>
                {r.label}
              </span>
              <span class="shared-text">
                {r.text}
                <Show when={r.detail}>
                  <span class="muted small shared-detail">{r.detail}</span>
                </Show>
              </span>
            </li>
          )}
        </For>
        <Show when={rows().length > shown().length}>
          <li class="muted small">{t("connections.shared.more", { n: rows().length - shown().length })}</li>
        </Show>
      </ul>
    </Show>
  );
}
