// Which keys pressed in the page area the page takes (the scroller and what floats in it: the
// annotation cards, replies, free text). A field being typed in keeps typing and caret keys, as in
// the keymap; a focused button keeps Space and Enter, which press it (design language §13).

import { fieldKeeps, isTextField, type KeyLike } from "@electropaper/kit/keymap";

export type KeyTarget = { tagName: string; isContentEditable?: boolean; getAttribute?: (name: string) => string | null } | null;

const PRESS_ROLES = new Set(["button", "checkbox", "radio", "switch", "menuitem", "menuitemcheckbox", "menuitemradio", "option", "tab"]);

/** Whether Space or Enter presses the element itself. */
export function isPressable(el: KeyTarget): boolean {
  if (!el) return false;
  if (el.tagName === "BUTTON" || el.tagName === "SUMMARY") return true;
  const role = el.getAttribute?.("role");
  return !!role && PRESS_ROLES.has(role);
}

/** Whether the page takes a key pressed on `target`: not typing or caret keys from a field (only
 *  shortcuts such as zoom reach the page from there), not Space or Enter from a button. */
export function pageTakes(e: KeyLike, target: KeyTarget): boolean {
  if (isTextField(target)) return !fieldKeeps(e);
  if (e.key === " " || e.key === "Enter") return !isPressable(target);
  return true;
}
