// One keymap for the whole UI: actions are named, keys are data (user-remappable later).

export type Action = () => void;
/** What a shortcut needs to know of a key press (a KeyboardEvent, or a plain object in tests). */
export type KeyLike = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">;

const bindings = new Map<string, Action>();

/** The shortcut key held: Ctrl on Windows and Linux, Cmd on a Mac. Every shortcut asks this, so
 *  one place maps the two (plan C11). */
export const primary = (e: { ctrlKey: boolean; metaKey: boolean }): boolean => e.ctrlKey || e.metaKey;

/** Whether an element takes typed text; typing, moving the caret and the editing shortcuts then
 *  belong to it. */
export function isTextField(el: { tagName: string; isContentEditable?: boolean } | null | undefined): boolean {
  return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable === true);
}

/** Normalise "Ctrl+Shift+O" / KeyboardEvent into one form. */
export function chord(e: KeyLike | string): string {
  if (typeof e === "string") {
    return e
      .split("+")
      .map((p) => p.trim().toLowerCase())
      .sort((a, b) => order(a) - order(b) || a.localeCompare(b))
      .join("+");
  }
  const parts: string[] = [];
  if (primary(e)) parts.push("ctrl");
  if (e.altKey) parts.push("alt");
  if (e.shiftKey) parts.push("shift");
  parts.push(e.key.toLowerCase());
  return parts.join("+");
}

function order(p: string): number {
  return ["ctrl", "alt", "shift"].indexOf(p) === -1 ? 9 : ["ctrl", "alt", "shift"].indexOf(p);
}

/** Bind a key chord to an action; returns a function that removes the binding. */
export function bind(keys: string, action: Action): () => void {
  const k = chord(keys);
  bindings.set(k, action);
  return () => bindings.delete(k);
}

// Alt+arrows move the caret by a word on a Mac.
const TEXT_KEYS = new Set(["ctrl+z", "ctrl+y", "ctrl+shift+z", "ctrl+a", "ctrl+c", "ctrl+v", "ctrl+x", "ctrl+shift+c", "alt+arrowleft", "alt+arrowright"]);

/** Whether a key pressed in a text field stays with the field: typing and its editing keys (undo,
 *  select all, copy, delete, the caret keys…) do; only other shortcuts with Ctrl or Alt reach the
 *  app. Every handler of keys that can come from a field asks this (the keymap, the page). */
export function fieldKeeps(e: KeyLike): boolean {
  return !(primary(e) || e.altKey) || TEXT_KEYS.has(chord(e));
}

/** Install the global listener once. */
export function installKeymap(target: Window = window): void {
  target.addEventListener("keydown", (e) => {
    // A focused editor or control that handled the key keeps it.
    if (e.defaultPrevented) return;
    if (isTextField(e.target as HTMLElement | null) && fieldKeeps(e)) return;
    const action = bindings.get(chord(e));
    if (action) {
      e.preventDefault();
      action();
    }
  });
}
