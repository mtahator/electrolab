// One Markdown for notes and answers (design-language §17.18). Run with
// `pnpm --filter @electropaper/reader-ui test` (Node 24 runs the TypeScript module directly).
import assert from "node:assert/strict";
import { test } from "node:test";

import { citeNumbers, plainText, toBlocks, uncited } from "../src/text/blocks.ts";
import { guessLanguage } from "../src/text/guess.ts";
import { HELP, HELP_GROUPS, findHelp } from "../src/notes/help.ts";

test("headings, emphasis, inline code and links are read; other addresses stay words", () => {
  const b = toBlocks("## Results\n\nThe **loss** is *small*, see `train.py` and [the site](https://example.org) or [this](javascript:alert(1)).");
  assert.deepEqual(b[0], { t: "h", level: 2, children: [{ t: "text", text: "Results" }] });
  const p = b[1];
  assert.equal(p.t, "p");
  assert.deepEqual(p.children[1], { t: "strong", children: [{ t: "text", text: "loss" }] });
  assert.deepEqual(p.children[3], { t: "em", children: [{ t: "text", text: "small" }] });
  assert.ok(p.children.some((x) => x.t === "code" && x.text === "train.py"));
  assert.ok(p.children.some((x) => x.t === "link" && x.href === "https://example.org"));
  assert.ok(!p.children.some((x) => x.t === "link" && x.href.startsWith("javascript")), "only web and mail addresses are links");
});

test("formulas are formulas: Markdown inside them is not formatting, prices are not formulas", () => {
  const b = toBlocks("Energy $E = m*c^2*k$ costs $5 and $6.\n\n$$\n\\int_0^1 f(x)\\,dx\n$$\n\nAnd $$a_1 * b_2$$ inline.");
  const p = b[0];
  assert.deepEqual(
    p.children.filter((x) => x.t === "math"),
    [{ t: "math", latex: "E = m*c^2*k", display: false }],
  );
  assert.match(plainText(p.children), /costs \$5 and \$6\./);
  assert.deepEqual(b[1], { t: "math", latex: "\\int_0^1 f(x)\\,dx" });
  assert.ok(b[2].children.some((x) => x.t === "math" && x.display && x.latex === "a_1 * b_2"));
});

test("bullets, numbered priorities and tasks are lists", () => {
  const b = toBlocks("1. First\n2. Second\n\n- [ ] To do\n- [x] Done\n- Plain");
  assert.equal(b[0].t, "list");
  assert.equal(b[0].ordered, true);
  assert.equal(b[0].start, 1);
  assert.equal(b[0].items.length, 2);
  const tasks = b[1];
  assert.equal(tasks.ordered, false);
  assert.deepEqual(
    tasks.items.map((i) => i.task),
    [false, true, undefined],
  );
  assert.equal(plainText(tasks.items[0].blocks[0].children), "To do");
  assert.equal(toBlocks("3. Third\n4. Fourth")[0].start, 3);
});

test("fenced code keeps its text and language; a table keeps its alignment", () => {
  const b = toBlocks("```python\nfor i in range(3):\n    print(i * 2)\n```\n\n| Name | Value |\n|:--|--:|\n| a | 1.5 |\n| b | 2 |");
  assert.deepEqual(b[0], { t: "code", lang: "python", text: "for i in range(3):\n    print(i * 2)" });
  assert.equal(b[1].t, "table");
  assert.deepEqual(b[1].align, ["left", "right"]);
  assert.equal(plainText(b[1].head[1]), "Value");
  assert.equal(b[1].rows.length, 2);
  assert.equal(plainText(b[1].rows[0][1]), "1.5");
});

test("cites are read in every form, and what states something without one is found", () => {
  assert.deepEqual(citeNumbers("1, 3"), [1, 3]);
  assert.deepEqual(citeNumbers("2–4"), [2, 3, 4]);
  const b = toBlocks("The steps are:\n\n- It trains on data [1].\n- It needs no source.\n\nWeb says so [2, 3].");
  assert.equal(uncited(b[0].children), false, "a lead-in needs no source");
  const items = b[1].items.map((i) => uncited(i.blocks[0].children));
  assert.deepEqual(items, [false, true]);
  assert.ok(b[2].children.some((x) => x.t === "cite" && x.ns.join() === "2,3"));
  assert.equal(uncited(toBlocks("**In short:**")[0].children), false);
});

test("the language of unlabelled code is guessed", () => {
  assert.equal(guessLanguage("def f(x):\n    return x + 1"), "python");
  assert.equal(guessLanguage("import numpy as np\nprint(np.pi)"), "python");
  assert.equal(guessLanguage("const a = 1;\nconsole.log(a);"), "javascript");
  assert.equal(guessLanguage("fn main() {\n    let x: u32 = 1;\n}"), "rust");
  assert.equal(guessLanguage("#include <stdio.h>\nint main(void) { return 0; }"), "c++");
  assert.equal(guessLanguage('{ "a": 1, "b": [2, 3] }'), "json");
  assert.equal(guessLanguage("SELECT name FROM papers WHERE year > 2020;"), "sql");
  assert.equal(guessLanguage("pip install numpy\ncd build && make"), "shell");
  assert.equal(guessLanguage("\\begin{equation} x \\end{equation}"), "latex");
  assert.equal(guessLanguage("just some words"), "");
});

test("the writing help: every group has rows and every example is read as the block it names", () => {
  for (const g of HELP_GROUPS) assert.ok(HELP.some((r) => r.group === g), g);
  for (const r of HELP.filter((x) => x.kind === "md")) {
    const blocks = toBlocks(r.type);
    assert.equal(blocks[0]?.t, r.block, r.name);
  }
  const tasks = toBlocks(HELP.find((r) => r.name === "Tasks").type)[0];
  assert.deepEqual(tasks.items.map((i) => i.task), [false, true]);
});

test("the writing help is found by name, explanation and what is typed", () => {
  assert.ok(findHelp("table").some((r) => r.name === "Table"));
  assert.ok(findHelp("ctrl+j").some((r) => r.name === "Continue writing"));
  assert.ok(findHelp("tick box").some((r) => r.name === "Tasks"));
  assert.equal(findHelp("").length, HELP.length);
  assert.equal(findHelp("zzzz nothing").length, 0);
});
