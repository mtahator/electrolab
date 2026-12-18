// Text typed into a mark's card (its comment, or the words of free text), kept until it is stored.
// It is stored after a pause and at once when the card closes, whatever closes it: Esc, a click
// elsewhere, another mark, another tab (design language §9.3: every change is stored immediately).

type Timers = { set: (fn: () => void, ms: number) => unknown; clear: (id: unknown) => void };

const WINDOW_TIMERS: Timers = {
  set: (fn, ms) => setTimeout(fn, ms),
  clear: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
};

export function textDraft(store: (id: string, text: string) => void, wait = 1000, timers: Timers = WINDOW_TIMERS) {
  let draft: { id: string; text: string } | null = null;
  let timer: unknown = null;
  const flush = (): void => {
    if (timer !== null) timers.clear(timer);
    timer = null;
    const d = draft;
    draft = null;
    if (d) store(d.id, d.text);
  };
  return {
    /** The field of mark `id` now holds `text`. */
    typed(id: string, text: string): void {
      if (draft && draft.id !== id) flush();
      draft = { id, text };
      if (timer !== null) timers.clear(timer);
      timer = timers.set(flush, wait);
    },
    /** Store what is typed now (the field was left, or the card closes). */
    flush,
    /** Whether mark `id` has typed text not stored yet: the field then shows what was typed, not
     *  the stored text, which trails it. */
    pending: (id: string): boolean => draft?.id === id,
  };
}
