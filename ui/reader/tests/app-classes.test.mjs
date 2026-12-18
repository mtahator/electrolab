// The app's own state classes (focus mode, its top bar shown) are on the element that holds every
// part, so no part may use one of their names: the hover card's `.peek { position: fixed }` once
// applied to the whole window when focus mode showed its top bar, and the page went blank.
// Run with `pnpm --filter @electropaper/reader-ui test`.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const src = join(import.meta.dirname, "../src");
const kit = join(import.meta.dirname, "../../kit/src");
const files = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(join(dir, e.name)) : [join(dir, e.name)]));
const keys = (list) => [...list.matchAll(/(?:"([\w-]+)"|([\w-]+))\s*:/g)].map((m) => m[1] ?? m[2]);

/** Classes that style an element of their own: those in the last part of a selector. */
function styled(css) {
  const out = new Set();
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const m of plain.matchAll(/([^{}]+)\{/g)) {
    if (m[1].trim().startsWith("@")) continue;
    for (const sel of m[1].split(",")) {
      const last = sel.trim().split(/[\s>+~]+/).at(-1) ?? "";
      const own = [...last.matchAll(/\.([\w-]+)/g)].map((c) => c[1]);
      if (!own.includes("app")) for (const c of own) out.add(c);
    }
  }
  return out;
}

test("the_app_state_classes_belong_to_no_part", () => {
  const app = readFileSync(join(src, "App.tsx"), "utf8");
  const root = /<div class="app" classList=\{\{([^}]*)\}\}>/.exec(app);
  assert.ok(root, "the app root and its classes");
  const states = keys(root[1]);
  assert.ok(states.includes("focus-mode"));
  const used = new Map();
  const add = (name, file) => used.has(name) || used.set(name, file);
  for (const f of [...files(src), ...files(kit)]) {
    let s = readFileSync(f, "utf8");
    if (f.endsWith(".css")) {
      for (const c of styled(s)) add(c, f);
    } else if (/\.tsx?$/.test(f)) {
      s = s.replace(root[0], "");
      for (const m of s.matchAll(/class(?:Name)?\s*=\s*["{`]+([^"`}]+)/g)) for (const n of m[1].split(/\s+/)) add(n, f);
      for (const m of s.matchAll(/classList=\{\{([^}]*)\}\}/g)) for (const k of keys(m[1])) add(k, f);
      for (const m of s.matchAll(/classList\.(?:add|toggle|remove)\("([\w-]+)"/g)) add(m[1], f);
    }
  }
  for (const k of states) assert.ok(!used.has(k), `"${k}" marks the app and is also the class of a part (${used.get(k)})`);
});
