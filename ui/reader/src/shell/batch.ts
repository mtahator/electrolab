// Several files (Add PDF, a drop, open-with, attaching files) are taken each on its own: one that
// fails is kept with why, the next one is still tried, and the caller names the failures in one
// message after adding and opening the others. Pure.

/** A file's name without its folder. */
export const baseName = (path: string): string => path.split(/[\\/]/).at(-1) || path;

export interface Failed {
  /** The file's name, not its full path. */
  name: string;
  /** Why, in a few words. */
  why: string;
}

/** Run `each` on every file in order; a file that fails is kept with `why` and the next is tried. */
export async function eachFile<T>(paths: readonly string[], each: (path: string) => Promise<T>, why: (e: unknown) => string): Promise<{ done: T[]; failed: Failed[] }> {
  const done: T[] = [];
  const failed: Failed[] = [];
  for (const path of paths) {
    try {
      done.push(await each(path));
    } catch (e) {
      failed.push({ name: baseName(path), why: why(e) });
    }
  }
  return { done, failed };
}

/** "a.pdf (not a PDF), b.pdf (not found)" */
export const listFailed = (failed: readonly Failed[]): string => failed.map((f) => `${f.name} (${f.why})`).join(", ");
