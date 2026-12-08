// Settings → Scholarly sources (P1.M6.UI.7, design §17.15): whether references may be looked up
// online, and the log of every request — what was asked, of which source, when, and the answer.

import { t } from "@electropaper/kit";
import { For, type JSX, Show, onMount } from "solid-js";

import { loadNetLog, netLog, network, setNetwork } from "./state";

const SOURCE: Record<string, string> = {
  open_alex: "OpenAlex",
  semantic_scholar: "Semantic Scholar",
  arxiv: "arXiv",
  crossref: "Crossref",
  europe_pmc: "Europe PMC",
  entry: "—",
};

const time = (ms: number): string => new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });

export function ScholarlySources(): JSX.Element {
  onMount(() => void loadNetLog());
  return (
    <section class="scholarly">
      <h3>{t("refs.settings_title")}</h3>
      <p class="muted">{t("refs.settings_note")}</p>
      <label class="settings-row">
        <span>{t("refs.settings_allow")}</span>
        <input type="checkbox" checked={network().allowed} onChange={(e) => void setNetwork({ allowed: e.currentTarget.checked })} />
      </label>
      <h4>{t("refs.log_title")}</h4>
      <Show when={netLog().length > 0} fallback={<p class="muted small">{t("refs.log_empty")}</p>}>
        <table class="net-log">
          <thead>
            <tr>
              <th>{t("refs.log_when")}</th>
              <th>{t("refs.log_source")}</th>
              <th>{t("refs.log_request")}</th>
              <th>{t("refs.log_answer")}</th>
            </tr>
          </thead>
          <tbody>
            <For each={netLog().slice(0, 200)}>
              {(e) => (
                <tr>
                  <td>{time(e.at_ms)}</td>
                  <td>{SOURCE[e.source] ?? e.source}</td>
                  <td class="net-url" title={e.url}>
                    {e.url}
                  </td>
                  <td>{e.cached ? t("refs.log_cached") : e.status === 0 ? t("refs.log_no_answer") : `${e.status} · ${e.ms} ms`}</td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </Show>
    </section>
  );
}
