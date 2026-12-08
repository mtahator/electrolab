// Markdown read into plain blocks (design-language §17.18): what the Assistant's answers and any
// formatted text are drawn from. Pure — no page, no markup — so it is tested on its own and the
// text can never become HTML.

import { markdownParser } from "./syntax.ts";

type Node = ReturnType<typeof markdownParser.parse>["topNode"];

export type Inline =
  | { t: "text"; text: string }
  | { t: "strong" | "em" | "del"; children: Inline[] }
  | { t: "code"; text: string }
  | { t: "math"; latex: string; display: boolean }
  | { t: "link"; href: string; children: Inline[] }
  | { t: "cite"; ns: number[] }
  | { t: "break" };

export type Align = "left" | "right" | "center" | "";

export type Block =
  | { t: "p"; children: Inline[] }
  | { t: "h"; level: number; children: Inline[] }
  | { t: "list"; ordered: boolean; start: number; items: Item[] }
  | { t: "quote"; blocks: Block[] }
  | { t: "code"; lang: string; text: string }
  | { t: "math"; latex: string }
  | { t: "table"; align: Align[]; head: Inline[][]; rows: Inline[][][] }
  | { t: "hr" };

/** A list item; `task` is set on `- [ ]` (false) and `- [x]` (true) items. */
export interface Item {
  task?: boolean;
  blocks: Block[];
}

/** `[2]`, `[1, 3]`, `[2–4]` as the numbers they name (at most 20 in a range). */
export function citeNumbers(inner: string): number[] {
  const out: number[] = [];
  for (const part of inner.split(",")) {
    const m = part.trim().match(/^(\d+)\s*[-–]\s*(\d+)$/);
    if (m) for (let n = Number(m[1]); n <= Number(m[2]) && n - Number(m[1]) < 20; n++) out.push(n);
    else if (/^\d+$/.test(part.trim())) out.push(Number(part.trim()));
  }
  return out;
}

const CITE = /\[(\d+(?:\s*[,–-]\s*\d+)*)\]/g;
const MARKS = new Set(["EmphasisMark", "CodeMark", "LinkMark", "HeaderMark", "QuoteMark", "ListMark", "StrikethroughMark", "MathMark", "TaskMarker", "TableDelimiter", "LinkTitle", "LinkLabel"]);

/** Plain text with its cites taken apart. */
function textWithCites(text: string, out: Inline[]): void {
  let last = 0;
  for (const m of text.matchAll(CITE)) {
    if ((m.index ?? 0) > last) out.push({ t: "text", text: text.slice(last, m.index) });
    out.push({ t: "cite", ns: citeNumbers(m[1] ?? "") });
    last = (m.index ?? 0) + m[0].length;
  }
  if (last < text.length) out.push({ t: "text", text: text.slice(last) });
}

/** Addresses opened by a click: the web and mail only. */
function safeHref(href: string): string | null {
  const h = href.trim().replace(/^<|>$/g, "");
  return /^(https?:\/\/|mailto:)/i.test(h) ? h : null;
}

export function toBlocks(src: string): Block[] {
  const tree = markdownParser.parse(src);
  const slice = (from: number, to: number): string => src.slice(from, to);

  /** The inline content of `node` between `from` and `to`. */
  const inlines = (node: Node, from = node.from, to = node.to): Inline[] => {
    const out: Inline[] = [];
    let pos = from;
    const gap = (end: number): void => {
      if (end > pos) textWithCites(slice(pos, end).replace(/\n[ \t]*/g, "\n"), out);
    };
    for (let c = node.firstChild; c; c = c.nextSibling) {
      if (c.to <= from || c.from >= to) continue;
      gap(c.from);
      pos = c.to;
      const inside = (): Inline[] => {
        const marks = c.getChildren("EmphasisMark").concat(c.getChildren("StrikethroughMark"));
        const a = marks[0]?.to ?? c.from;
        const b = marks[marks.length - 1]?.from ?? c.to;
        return inlines(c, a, b);
      };
      switch (c.name) {
        case "Emphasis":
          out.push({ t: "em", children: inside() });
          break;
        case "StrongEmphasis":
          out.push({ t: "strong", children: inside() });
          break;
        case "Strikethrough":
          out.push({ t: "del", children: inside() });
          break;
        case "InlineCode": {
          const m = c.getChildren("CodeMark");
          out.push({ t: "code", text: slice(m[0]?.to ?? c.from, m[1]?.from ?? c.to).trim() });
          break;
        }
        case "InlineMath": {
          const m = c.getChildren("MathMark");
          const display = (m[0]?.to ?? 0) - (m[0]?.from ?? 0) === 2;
          out.push({ t: "math", latex: slice(m[0]?.to ?? c.from, m[1]?.from ?? c.to).trim(), display });
          break;
        }
        case "Link": {
          const marks = c.getChildren("LinkMark");
          const url = c.getChild("URL");
          const words = (): Inline[] => inlines(c, marks[0]?.to ?? c.from, marks[1]?.from ?? c.to);
          const href = url ? safeHref(slice(url.from, url.to)) : null;
          if (href) out.push({ t: "link", href, children: words() });
          else if (!url) textWithCites(slice(c.from, c.to), out);
          else out.push(...words());
          break;
        }
        case "Autolink":
        case "URL": {
          const raw = slice(c.from, c.to).replace(/^<|>$/g, "");
          const href = safeHref(raw.includes("://") || raw.startsWith("mailto:") ? raw : `https://${raw}`);
          out.push(href ? { t: "link", href, children: [{ t: "text", text: raw }] } : { t: "text", text: raw });
          break;
        }
        case "HardBreak":
          out.push({ t: "break" });
          break;
        case "Escape":
          out.push({ t: "text", text: slice(c.from + 1, c.to) });
          break;
        default:
          if (!MARKS.has(c.name)) textWithCites(slice(c.from, c.to), out);
      }
    }
    gap(to);
    return out;
  };

  const blocksOf = (parent: Node, skip: Set<string> = new Set()): Block[] => {
    const out: Block[] = [];
    for (let c = parent.firstChild; c; c = c.nextSibling) {
      if (skip.has(c.name)) continue;
      const b = block(c);
      if (b) out.push(b);
    }
    return out;
  };

  const block = (n: Node): Block | null => {
    const heading = n.name.match(/^(?:ATX|Setext)Heading(\d)$/);
    if (heading) {
      const marks = n.getChildren("HeaderMark");
      const a = n.name.startsWith("ATX") ? (marks[0]?.to ?? n.from) : n.from;
      const b = n.name.startsWith("ATX") && marks.length > 1 ? (marks[marks.length - 1]?.from ?? n.to) : n.name.startsWith("Setext") ? (marks[0]?.from ?? n.to) : n.to;
      return { t: "h", level: Number(heading[1]), children: trim(inlines(n, a, b)) };
    }
    switch (n.name) {
      case "Paragraph": {
        const children = trim(inlines(n));
        const only = children.length === 1 ? children[0] : undefined;
        if (only?.t === "math" && only.display) return { t: "math", latex: only.latex };
        return { t: "p", children };
      }
      case "BulletList":
      case "OrderedList": {
        const ordered = n.name === "OrderedList";
        const first = n.getChild("ListItem")?.getChild("ListMark");
        const start = ordered && first ? Number.parseInt(slice(first.from, first.to), 10) || 1 : 1;
        const items: Item[] = n.getChildren("ListItem").map((li) => {
          const task = li.getChild("Task");
          if (!task) return { blocks: blocksOf(li, new Set(["ListMark"])) };
          const marker = task.getChild("TaskMarker");
          const done = marker ? /x/i.test(slice(marker.from, marker.to)) : false;
          const rest = blocksOf(li, new Set(["ListMark", "Task"]));
          return { task: done, blocks: [{ t: "p", children: trim(inlines(task, marker?.to ?? task.from)) }, ...rest] };
        });
        return { t: "list", ordered, start, items };
      }
      case "Blockquote":
        return { t: "quote", blocks: blocksOf(n, new Set(["QuoteMark"])) };
      case "FencedCode": {
        const info = n.getChild("CodeInfo");
        const code = n.getChild("CodeText");
        return { t: "code", lang: info ? slice(info.from, info.to).trim().split(/\s+/)[0] ?? "" : "", text: code ? slice(code.from, code.to) : "" };
      }
      case "CodeBlock": {
        const lines = slice(n.from, n.to).split("\n");
        return { t: "code", lang: "", text: lines.map((l) => l.replace(/^ {4}|^\t/, "")).join("\n") };
      }
      case "DisplayMath":
        return { t: "math", latex: slice(n.from, n.to).replace(/^\s*\$\$/, "").replace(/\$\$\s*$/, "").trim() };
      case "HorizontalRule":
        return { t: "hr" };
      case "Table": {
        const cells = (row: Node): Inline[][] => row.getChildren("TableCell").map((cell) => trim(inlines(cell)));
        const header = n.getChild("TableHeader");
        const delim = n.getChildren("TableDelimiter").find((d) => /-/.test(slice(d.from, d.to)));
        const align: Align[] = delim
          ? slice(delim.from, delim.to)
              .replace(/^\s*\||\|\s*$/g, "")
              .split("|")
              .map((s) => {
                const x = s.trim();
                return x.startsWith(":") && x.endsWith(":") ? "center" : x.endsWith(":") ? "right" : x.startsWith(":") ? "left" : "";
              })
          : [];
        return { t: "table", align, head: header ? cells(header) : [], rows: n.getChildren("TableRow").map(cells) };
      }
      case "LinkReference":
        return null;
      default: {
        const text = slice(n.from, n.to).trim();
        return text ? { t: "p", children: [{ t: "text", text }] } : null;
      }
    }
  };

  return blocksOf(tree.topNode);
}

/** Space at the ends of a run of inline content taken off. */
function trim(xs: Inline[]): Inline[] {
  const out = [...xs];
  const first = out[0];
  if (first?.t === "text") out[0] = { t: "text", text: first.text.replace(/^\s+/, "") };
  const last = out[out.length - 1];
  if (last?.t === "text") out[out.length - 1] = { t: "text", text: last.text.replace(/\s+$/, "") };
  return out.filter((x) => x.t !== "text" || x.text !== "");
}

/** Whether a run of inline content cites something. */
export function cites(xs: Inline[]): boolean {
  return xs.some((x) => x.t === "cite" || ("children" in x && cites(x.children)));
}

/** A paragraph or list item that states something without a source (design §17.18): one that
 *  cites nothing and is not a lead-in ending in a colon. */
export function uncited(children: Inline[]): boolean {
  if (cites(children)) return false;
  const text = plainText(children).trim();
  return text !== "" && !text.endsWith(":");
}

/** The words of inline content. */
export function plainText(xs: Inline[]): string {
  return xs
    .map((x) => {
      switch (x.t) {
        case "text":
        case "code":
          return x.text;
        case "math":
          return x.latex;
        case "break":
          return "\n";
        case "cite":
          return "";
        default:
          return plainText(x.children);
      }
    })
    .join("");
}
