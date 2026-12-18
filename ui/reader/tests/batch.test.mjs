// Several files are added each on its own: one that fails is named (by its name, not its folder)
// with why, and the others are still added. Run with `pnpm --filter @electropaper/reader-ui test`.
import assert from "node:assert/strict";
import { test } from "node:test";

import { baseName, eachFile, listFailed } from "../src/shell/batch.ts";

const notPdf = (path) => Object.assign(new Error(`${path} is not a PDF`), { kind: "unsupported_file" });
const why = (e) => (e.kind === "unsupported_file" ? "not a PDF" : "could not be read");

test("each_file_of_a_batch_is_added_on_its_own", async () => {
  const added = [];
  const r = await eachFile(
    ["/papers/slides.pdf", "C:\\Users\\me\\notes-renamed.pdf", "/papers/rotated-pages.pdf"],
    async (path) => {
      if (path.includes("notes")) throw notPdf(path);
      added.push(path);
      return path;
    },
    why,
  );
  assert.deepEqual(added, ["/papers/slides.pdf", "/papers/rotated-pages.pdf"], "the file after the bad one is still added");
  assert.deepEqual(r.done, added);
  assert.deepEqual(r.failed, [{ name: "notes-renamed.pdf", why: "not a PDF" }]);
  assert.equal(listFailed(r.failed), "notes-renamed.pdf (not a PDF)");
});

test("every failure is named, in order", async () => {
  const r = await eachFile(["/a/x.pdf", "/a/y.pdf"], async (path) => Promise.reject(path.endsWith("x.pdf") ? notPdf(path) : new Error("gone")), why);
  assert.deepEqual(r.done, []);
  assert.equal(listFailed(r.failed), "x.pdf (not a PDF), y.pdf (could not be read)");
});

test("a file's name is shown without its folder", () => {
  assert.equal(baseName("/home/me/papers/a.pdf"), "a.pdf");
  assert.equal(baseName("C:\\Users\\me\\b.pdf"), "b.pdf");
  assert.equal(baseName("c.pdf"), "c.pdf");
});
