// "Add to notes" hands its quote to the notes editor of the paper, which knows where the cursor
// is. A quote waits until that editor takes it (the panel may open only because of it), and taking
// it removes it: an editor opened again later finds nothing to add.

import { createSignal } from "solid-js";

export interface Quotes {
  /** Changes with every quote added; the open editors take theirs when it does. */
  added(): number;
  add(paper: string, text: string): void;
  /** The quotes waiting for a paper, oldest first. They are gone once taken. */
  take(paper: string): string[];
}

export function quoteBox(): Quotes {
  let waiting: { paper: string; text: string }[] = [];
  const [added, setAdded] = createSignal(0);
  return {
    added,
    add(paper, text) {
      waiting = [...waiting, { paper, text }];
      setAdded((n) => n + 1);
    },
    take(paper) {
      const mine = waiting.filter((q) => q.paper === paper);
      if (mine.length) waiting = waiting.filter((q) => q.paper !== paper);
      return mine.map((q) => q.text);
    },
  };
}
