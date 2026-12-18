// Connected side panel (Stage E, design connections-2026-12-16 §16.9): the papers of the library
// this one connects to, each with its kind, strength and the quotes it stands on, an explanation
// on request; the methods this paper names, with their other names, their cited sources and a
// method card; pages of the knowledge packs near the paper.

import { BusError } from "@electropaper/bindings";
import type { MessageKey } from "@electropaper/kit";
import { Button, Icon, showToast, t } from "@electropaper/kit";
import { For, type JSX, Show, createResource, createSignal, onCleanup, onMount } from "solid-js";

import { onBusEvent } from "../host";
import { network, openPaper } from "../references/state";
import { DiscoverView } from "./DiscoverView";
import { SharedList } from "./Shared";
import { nameSides, shortTitle } from "./view2d";
import { type Edge, type MethodCard, type MethodSource, type MethodUse, card, explain, kindLabel, method, methods, nearPages, other, profileLibrary, related, strength, titleOf, trace } from "./state";

export function ConnectedPanel(props: { paper: { id: string; title?: string | null; original_name?: string }; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  const [version, setVersion] = createSignal(0);
  const [edges] = createResource(() => [props.paper.id, version()] as const, ([id]) => related(id).catch(() => [] as Edge[]));
  const [uses] = createResource(() => [props.paper.id, version()] as const, ([id]) => methods(id).catch(() => [] as MethodUse[]));
  const [near] = createResource(() => [props.paper.id, version()] as const, ([id]) => nearPages(id).catch(() => []));
  const [busy, setBusy] = createSignal(false);
  const [map, setMap] = createSignal(false);

  onMount(async () => {
    const off = await onBusEvent("connections.changed", () => setVersion((v) => v + 1));
    onCleanup(off);
  });

  const find = async (): Promise<void> => {
    setBusy(true);
    try {
      await profileLibrary();
      setVersion((v) => v + 1);
    } catch (e) {
      showToast(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div class="connected">
      <div class="connected-actions">
        <Button icon="network" disabled={busy()} onClick={() => void find()}>
          {busy() ? t("connections.finding") : edges()?.length ? t("connections.refresh") : t("connections.find")}
        </Button>
        <Button icon="globe" onClick={() => setMap(true)}>
          {t("discover.action")}
        </Button>
      </div>
      <Show when={edges() !== undefined} fallback={<p class="muted">{t("viewer.loading")}</p>}>
        <Show when={edges()?.length} fallback={<p class="muted small">{t("connections.none_here")}</p>}>
          <ul class="connected-list">
            <For each={edges()}>{(e) => <EdgeRow edge={e} paper={props.paper.id} onGoTo={props.onGoTo} />}</For>
          </ul>
        </Show>
      </Show>
      <h4 class="connected-head">{t("connections.methods")}</h4>
      <Show when={uses()?.length} fallback={<p class="muted small">{t("connections.no_methods")}</p>}>
        <ul class="connected-list">
          <For each={uses()}>{(u) => <MethodRow use={u} paper={props.paper.id} onGoTo={props.onGoTo} />}</For>
        </ul>
        <MethodCardView paper={props.paper.id} />
      </Show>
      <Show when={near()?.length}>
        <h4 class="connected-head">{t("connections.near")}</h4>
        <ul class="connected-list">
          <For each={near()}>
            {(n) => (
              <li class="connected-item">
                <strong>{n.title}</strong>
                <span class="muted small">{n.paragraph.slice(0, 160)}</span>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Show when={map()}>
        <DiscoverView paper={props.paper} onClose={() => setMap(false)} />
      </Show>
    </div>
  );
}

function EdgeRow(props: { edge: Edge; paper: string; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  const [title] = createResource(() => other(props.edge, props.paper), titleOf);
  const [open, setOpen] = createSignal(false);
  const [sentence, setSentence] = createSignal(props.edge.explanation ?? null);
  const [explaining, setExplaining] = createSignal(false);
  const mine = (): "a" | "b" => (props.edge.a === props.paper ? "a" : "b");
  const ask = async (): Promise<void> => {
    setExplaining(true);
    try {
      const e = await explain(props.edge.id);
      setSentence(e.explanation ?? t("connections.no_explanation"));
    } catch (e) {
      const kind = e instanceof BusError ? (e.error.code === "failed" ? e.error.kind : e.error.code) : "";
      showToast(kind === "no_model" ? t("map.no_model") : t("map.model_failed"));
    } finally {
      setExplaining(false);
    }
  };
  return (
    <li class="connected-item">
      <button type="button" class="connected-row" aria-expanded={open()} onClick={() => setOpen(!open())}>
        <Icon name={open() ? "chevron-down" : "chevron-right"} size={14} />
        <span class="connected-title">{title() ?? "…"}</span>
      </button>
      <span class="connected-kind small">
        {kindLabel(props.edge.kind)} · {strength(props.edge.confidence)}
      </span>
      <SharedList shared={props.edge.shared} most={open() ? undefined : 3} />
      <Show when={sentence()}>
        {(text) => (
          <p class="connected-sentence">
            {/* The model writes "paper A" and "paper B": this paper and the other, by name. */}
            <For each={nameSides(text(), mine() === "a" ? t("map.this_paper") : shortTitle(title() ?? "", 40), mine() === "b" ? t("map.this_paper") : shortTitle(title() ?? "", 40))}>{(s) => (s.side ? <em>{s.text}</em> : s.text)}</For>
          </p>
        )}
      </Show>
      <Show when={open()}>
        <ul class="connected-quotes">
          <For each={props.edge.evidence ?? []}>
            {(q) => (
              <li>
                <span class="muted small">{q.side === mine() ? t("connections.quote_here") : q.source === "pack" ? t("connections.quote_pack") : q.source === "known" ? t("connections.quote_known") : t("connections.quote_there")}</span>
                <Show
                  when={q.side === mine() && q.page}
                  fallback={<blockquote>{q.quote}</blockquote>}
                >
                  <button type="button" class="connected-quote" onClick={() => props.onGoTo(q.page ?? 1, null)}>
                    <blockquote>{q.quote}</blockquote>
                  </button>
                </Show>
              </li>
            )}
          </For>
        </ul>
        <div class="connected-actions">
          <Show when={!sentence()}>
            <Button icon="sparkles" disabled={explaining()} onClick={() => void ask()}>
              {explaining() ? t("connections.explaining") : t("connections.explain")}
            </Button>
          </Show>
          <Button icon="book-open" onClick={() => openPaper(other(props.edge, props.paper))}>
            {t("connections.open")}
          </Button>
        </div>
      </Show>
    </li>
  );
}

function MethodRow(props: { use: MethodUse; paper: string; onGoTo: (page: number, y: number | null) => void }): JSX.Element {
  const [open, setOpen] = createSignal(false);
  const [node] = createResource(() => (open() ? props.use.node : null), (n) => method(n).catch(() => null));
  const [sources, setSources] = createSignal<MethodSource[] | null>(null);
  const [tracing, setTracing] = createSignal(false);
  const names = (): string[] =>
    (node()?.names ?? [])
      .map((n) => n.name)
      .filter((n) => n.toLowerCase() !== props.use.name_here.toLowerCase())
      .slice(0, 6);
  const others = (): number => (node()?.papers ?? []).filter((p) => p !== props.paper).length;
  const read = async (): Promise<void> => {
    setTracing(true);
    try {
      setSources(await trace(props.paper, props.use.name_here));
    } catch (e) {
      showToast(String(e));
    } finally {
      setTracing(false);
    }
  };
  return (
    <li class="connected-item">
      <button type="button" class="connected-row" aria-expanded={open()} onClick={() => setOpen(!open())}>
        <Icon name={open() ? "chevron-down" : "chevron-right"} size={14} />
        <span class="connected-title">{props.use.name_here}</span>
      </button>
      <Show when={open()}>
        <button type="button" class="connected-quote" onClick={() => props.onGoTo(props.use.page, null)}>
          <blockquote>{props.use.quote}</blockquote>
        </button>
        <Show when={names().length}>
          <p class="small">
            <span class="muted">{t("connections.also_called")}:</span> {names().join(" · ")}
          </p>
        </Show>
        <Show when={others()}>
          <p class="muted small">{t("connections.in_papers", { n: others() })}</p>
        </Show>
        <Show when={network().allowed} fallback={<p class="muted small">{t("connections.sources_off")}</p>}>
          <Button icon="link" disabled={tracing()} onClick={() => void read()}>
            {t("connections.sources")}
          </Button>
        </Show>
        <Show when={sources()}>
          <ul class="connected-quotes">
            <For each={sources() ?? []}>
              {(s) => (
                <li>
                  <strong>{s.title}</strong>
                  <span class="muted small">
                    {" "}
                    · {s.kept ? t("connections.source_kept") : t("connections.source_dropped")}
                  </span>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Show>
    </li>
  );
}

function MethodCardView(props: { paper: string }): JSX.Element {
  const [made, setMade] = createSignal<MethodCard | null>(null);
  const [making, setMaking] = createSignal(false);
  const make = async (): Promise<void> => {
    setMaking(true);
    try {
      setMade(await card(props.paper));
    } catch (e) {
      showToast(String(e));
    } finally {
      setMaking(false);
    }
  };
  return (
    <Show
      when={made()}
      fallback={
        <Button icon="file-text" disabled={making()} onClick={() => void make()}>
          {making() ? t("connections.card_making") : t("connections.card")}
        </Button>
      }
    >
      {(c) => (
        <div class="method-card">
          <h4 class="connected-head">{t("connections.card")}</h4>
          <dl>
            <For each={c().lines}>
              {(l) => (
                <>
                  <dt>{t(`card.${l.field}` as MessageKey)}</dt>
                  <dd title={l.quote}>{l.value}</dd>
                </>
              )}
            </For>
          </dl>
          <Show when={c().dropped}>
            <p class="muted small">{t("connections.card_dropped", { n: c().dropped })}</p>
          </Show>
        </div>
      )}
    </Show>
  );
}
