// The Library's last change (a removal, a move, a sort), undone once: by the Undo in its toast or
// by Ctrl+Z on the Library, whichever comes first. A newer change takes its place. Pure.

export interface UndoSlot {
  /** Keep a change's undo as the last one; returns what the toast's Undo runs. */
  keep(undo: () => Promise<void>): () => Promise<void>;
  /** There is a change to undo. */
  has(): boolean;
  /** Undo the last change; false when there was none. */
  run(): Promise<boolean>;
}

export function undoSlot(): UndoSlot {
  let last: { undo: () => Promise<void> } | null = null;
  const take = async (entry: { undo: () => Promise<void> } | null): Promise<boolean> => {
    if (!entry || last !== entry) return false;
    last = null;
    await entry.undo();
    return true;
  };
  return {
    keep(undo) {
      const entry = { undo };
      last = entry;
      return async () => void (await take(entry));
    },
    has: () => last !== null,
    run: () => take(last),
  };
}

/** The Library's (kept outside the view: Ctrl+Z is the app's key). */
export const libraryUndo = undoSlot();
