// Formatted text (design-language §17.18): the Assistant's answers drawn from Markdown as
// elements — never as HTML — with formulas, coloured code, copyable inline code, lists, tasks and
// tables. Cites are drawn by the caller.

import { Icon, IconButton, showToast, t } from "@electropaper/kit";
import { For, type JSX, Match, Show, Switch, createMemo, createResource } from "solid-js";

import { openExternal } from "../host";
import { type Block, type Inline, toBlocks, uncited } from "./blocks";
import { highlight, languageOf } from "./code";
import { arrived, drawing } from "./math";

export interface RichTextProps {
  text: string;
  /** Draws the cites `[n]` (missing: they are left out). */
  cite?: (ns: number[]) => JSX.Element;
  /** Marks paragraphs and list items that cite nothing (answers). */
  markUncited?: boolean;
  /** Drawn only, nothing to press (examples, as in the writing help): no Copy buttons. */
  still?: boolean;
  class?: string;
}

export function copyText(text: string): void {
  void navigator.clipboard
    .writeText(text)
    .then(() => showToast(t("text.copied")))
    .catch(() => {});
}

function Formula(p: { latex: string; display: boolean }): JSX.Element {
  const d = createMemo(() => {
    arrived();
    return drawing(p.latex, p.display);
  });
  return (
    <Show when={d()} fallback={<code class="rt-math-raw">{p.display ? `$$${p.latex}$$` : `$${p.latex}$`}</code>}>
      {(f) => (
        <span
          class="rt-math"
          classList={{ "rt-math-display": p.display, "rt-math-unknown": f().unknown.length > 0 }}
          data-tip={f().unknown.length ? t("notes.not_drawn", { commands: f().unknown.join(", ") }) : undefined}
          // The engine's MathML: its text is escaped there, and it holds no links or scripts.
          innerHTML={f().mathml}
        />
      )}
    </Show>
  );
}

function CodeBlock(p: { lang: string; text: string; still?: boolean }): JSX.Element {
  const lang = createMemo(() => languageOf(p.lang, p.text));
  const [runs] = createResource(
    () => [lang(), p.text] as const,
    ([l, text]) => (l ? highlight(text, l).catch(() => null) : null),
  );
  return (
    <figure class="rt-code">
      <figcaption class="rt-code-head">
        <span class="rt-code-lang">{lang()?.name ?? (p.lang || t("text.code"))}</span>
        <Show when={!p.still}>
          <IconButton icon="copy" size="sm" label={t("text.copy_code")} onClick={() => copyText(p.text)} />
        </Show>
      </figcaption>
      <pre class="rt-pre" tabindex="0">
        <code>
          <Show when={runs()} fallback={p.text}>
            {(r) => <For each={r()}>{(x) => (x.cls ? <span class={x.cls}>{x.text}</span> : x.text)}</For>}
          </Show>
        </code>
      </pre>
    </figure>
  );
}

export function RichText(props: RichTextProps): JSX.Element {
  const blocks = createMemo(() => toBlocks(props.text));

  const Inlines = (p: { xs: Inline[] }): JSX.Element => (
    <For each={p.xs}>
      {(x) => (
        <Switch fallback={null}>
          <Match when={x.t === "text" && x}>{(v) => v().text}</Match>
          <Match when={x.t === "strong" && x}>
            {(v) => (
              <strong>
                <Inlines xs={v().children} />
              </strong>
            )}
          </Match>
          <Match when={x.t === "em" && x}>
            {(v) => (
              <em>
                <Inlines xs={v().children} />
              </em>
            )}
          </Match>
          <Match when={x.t === "del" && x}>
            {(v) => (
              <del>
                <Inlines xs={v().children} />
              </del>
            )}
          </Match>
          <Match when={x.t === "code" && x}>
            {(v) => (
              <Show when={!props.still} fallback={<code class="rt-inline-code">{v().text}</code>}>
                <button type="button" class="rt-inline-code" data-tip={t("text.click_to_copy")} onClick={() => copyText(v().text)}>
                  {v().text}
                </button>
              </Show>
            )}
          </Match>
          <Match when={x.t === "math" && x}>{(v) => <Formula latex={v().latex} display={v().display} />}</Match>
          <Match when={x.t === "link" && x}>
            {(v) => (
              <a class="rt-link" href={v().href} data-tip={v().href} onClick={(e) => (e.preventDefault(), void openExternal(v().href))}>
                <Inlines xs={v().children} />
              </a>
            )}
          </Match>
          <Match when={x.t === "cite" && x}>{(v) => props.cite?.(v().ns) ?? null}</Match>
          <Match when={x.t === "break"}>
            <br />
          </Match>
        </Switch>
      )}
    </For>
  );

  /** A paragraph or list item's words, marked when they state something without a source. */
  const Para = (p: { xs: Inline[]; tight?: boolean }): JSX.Element => {
    const bare = (): boolean => !!props.markUncited && uncited(p.xs);
    const content = (): JSX.Element => <Inlines xs={p.xs} />;
    return p.tight ? (
      <span classList={{ "rt-uncited": bare() }} data-tip={bare() ? t("chat.no_source") : undefined}>
        {content()}
      </span>
    ) : (
      <p classList={{ "rt-uncited": bare() }} data-tip={bare() ? t("chat.no_source") : undefined}>
        {content()}
      </p>
    );
  };

  const Blocks = (p: { blocks: Block[]; tight?: boolean }): JSX.Element => (
    <For each={p.blocks}>
      {(b) => (
        <Switch>
          <Match when={b.t === "p" && b}>{(v) => <Para xs={v().children} tight={p.tight && p.blocks.length === 1} />}</Match>
          <Match when={b.t === "h" && b}>
            {(v) => (
              <div class={`rt-h rt-h${Math.min(v().level, 4)}`} role="heading" aria-level={v().level}>
                <Inlines xs={v().children} />
              </div>
            )}
          </Match>
          <Match when={b.t === "list" && b}>
            {(v) => {
              const items = (): JSX.Element => (
                <For each={v().items}>
                  {(it) => (
                    <li classList={{ "rt-task": it.task !== undefined, "rt-done": it.task === true }}>
                      <Show when={it.task !== undefined}>
                        <span class="rt-check" role="checkbox" aria-checked={it.task === true} aria-readonly="true" aria-label={it.task ? t("text.done") : t("text.to_do")}>
                          <Show when={it.task}>
                            <Icon name="check" size={12} />
                          </Show>
                        </span>
                      </Show>
                      <div class="rt-li-body">
                        <Blocks blocks={it.blocks} tight />
                      </div>
                    </li>
                  )}
                </For>
              );
              return v().ordered ? (
                <ol class="rt-ol" start={v().start} style={{ "counter-reset": `rt-n ${v().start - 1}` }}>
                  {items()}
                </ol>
              ) : (
                <ul class="rt-ul">{items()}</ul>
              );
            }}
          </Match>
          <Match when={b.t === "quote" && b}>
            {(v) => (
              <blockquote class="rt-quote">
                <Blocks blocks={v().blocks} />
              </blockquote>
            )}
          </Match>
          <Match when={b.t === "code" && b}>{(v) => <CodeBlock lang={v().lang} text={v().text} still={props.still} />}</Match>
          <Match when={b.t === "math" && b}>
            {(v) => (
              <div class="rt-display">
                <Formula latex={v().latex} display />
              </div>
            )}
          </Match>
          <Match when={b.t === "table" && b}>
            {(v) => (
              <div class="rt-table-wrap" tabindex="0">
                <table class="rt-table">
                  <thead>
                    <tr>
                      <For each={v().head}>
                        {(c, i) => (
                          <th style={{ "text-align": v().align[i()] || undefined }}>
                            <Inlines xs={c} />
                          </th>
                        )}
                      </For>
                    </tr>
                  </thead>
                  <tbody>
                    <For each={v().rows}>
                      {(r) => (
                        <tr>
                          <For each={r}>
                            {(c, i) => (
                              <td style={{ "text-align": v().align[i()] || undefined }}>
                                <Inlines xs={c} />
                              </td>
                            )}
                          </For>
                        </tr>
                      )}
                    </For>
                  </tbody>
                </table>
              </div>
            )}
          </Match>
          <Match when={b.t === "hr"}>
            <hr class="rt-hr" />
          </Match>
        </Switch>
      )}
    </For>
  );

  return (
    <div class={`rich-text ${props.class ?? ""}`}>
      <Blocks blocks={blocks()} />
    </div>
  );
}
