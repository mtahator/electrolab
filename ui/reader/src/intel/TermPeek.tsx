// Where a term is used (P1.M6.KNO.9, Find parity "where else is this term used"; design §17.16):
// the places that define it first, how often it stands on each page, then every use in page order.
// A click goes to the place.

import type { TermUsage, Use } from "@electropaper/bindings";
import { Card, Skeleton, t } from "@electropaper/kit";
import { For, type JSX, Show, createResource } from "solid-js";

import { bus } from "../host";
import { setPeek } from "./state";

const MAX_SHOWN = 60;

export function TermPeek(props: { paper: string; term: string; goTo: (page: number, y: number) => void }): JSX.Element {
  const [usage] = createResource(
    async (): Promise<TermUsage | { error: string }> => {
      try {
        return await bus("knowledge.term_usage", { paper: props.paper, term: props.term });
      } catch (e) {
        return { error: (e as Error).message ?? String(e) };
      }
    },
  );
  const go = (u: Use): void => {
    setPeek(null);
    props.goTo(u.page, Math.max(0, (u.quads[0]?.p[0]?.y ?? 0) - 60));
  };
  const Row = (p: { u: Use }): JSX.Element => {
    const i = p.u.quote.indexOf(p.u.matched);
    return (
      <li>
        <button type="button" class="term-use" onClick={() => go(p.u)}>
          <span class="loc-chip">{t("terms.page", { page: p.u.page })}</span>
          <span class="term-quote">
            <Show when={i >= 0} fallback={p.u.quote}>
              {p.u.quote.slice(0, i)}
              <mark>{p.u.matched}</mark>
              {p.u.quote.slice(i + p.u.matched.length)}
            </Show>
          </span>
        </button>
      </li>
    );
  };
  return (
    <Card title={`“${props.term}”`} icon="search" meta={usage() && "total" in (usage() as object) ? t("terms.times", { n: (usage() as TermUsage).total }) : ""} onClose={() => setPeek(null)} closeLabel={t("common.close")}>
      <Show when={usage()} fallback={<Skeleton lines={4} />}>
        {(u) => (
          <Show when={"total" in u() ? (u() as TermUsage) : null} fallback={<p class="error small">{(u() as { error: string }).error}</p>}>
            {(x) => (
              <div class="term-usage">
                <Show when={x().forms.length > 1}>
                  <p class="muted small">{t("terms.forms", { forms: x().forms.join(", ") })}</p>
                </Show>
                <Show when={x().total > 0} fallback={<p class="muted">{t("terms.none")}</p>}>
                  <div class="term-pages" aria-label={t("terms.per_page")}>
                    <For each={x().per_page}>
                      {(pc) => (
                        <button type="button" class="loc-chip" onClick={() => (setPeek(null), props.goTo(pc.page, 0))}>
                          {t("terms.page_count", { page: pc.page, n: pc.count })}
                        </button>
                      )}
                    </For>
                  </div>
                  <Show when={x().definitions.length > 0}>
                    <p class="term-head">{t("terms.defined")}</p>
                    <ul class="term-list">
                      <For each={x().definitions}>{(d) => <Row u={d} />}</For>
                    </ul>
                  </Show>
                  <p class="term-head">{t("terms.used")}</p>
                  <ul class="term-list">
                    <For each={x().uses.slice(0, MAX_SHOWN)}>{(d) => <Row u={d} />}</For>
                  </ul>
                  <Show when={x().uses.length > MAX_SHOWN}>
                    <p class="muted small">{t("terms.more", { n: x().uses.length - MAX_SHOWN })}</p>
                  </Show>
                </Show>
              </div>
            )}
          </Show>
        )}
      </Show>
    </Card>
  );
}
