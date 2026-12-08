// Formulas drawn by the Understanding engine (LaTeX to MathML, nothing downloaded; notes-writing
// §2), one cache for the whole window: notes and answers ask for what they show, every formula of
// a moment in one call, and each formula is made once.

import type { DrawnFormula } from "@electropaper/bindings";
import { createSignal } from "solid-js";

import { bus } from "../host";

const drawn = new Map<string, DrawnFormula>();
const asked = new Set<string>();
let waiting: { latex: string; display: boolean }[] = [];
const listeners = new Set<() => void>();
/** Changes each time drawings arrive (answers redraw on it). */
const [arrived, setArrived] = createSignal(0);
export { arrived };

const keyOf = (latex: string, display: boolean): string => `${display ? "d" : "i"}${latex}`;

/** The drawing of a formula, or nothing yet: then it is asked for, and `then` is called once when
 *  the drawings of this moment arrive. */
export function drawing(latex: string, display: boolean, then?: () => void): DrawnFormula | undefined {
  const key = keyOf(latex, display);
  const d = drawn.get(key);
  if (d) return d;
  if (then) listeners.add(then);
  if (asked.has(key)) return undefined;
  asked.add(key);
  if (waiting.length === 0) setTimeout(askWaiting, 0);
  waiting.push({ latex, display });
  return undefined;
}

function askWaiting(): void {
  const formulas = waiting.splice(0, 500);
  const told = [...listeners];
  listeners.clear();
  void bus("understanding.math_markup", { formulas })
    .then((r) => {
      r.drawn.forEach((d, i) => {
        const f = formulas[i];
        if (f) drawn.set(keyOf(f.latex, f.display), d);
      });
    })
    .catch(() => {
      // Not drawn: the formula stays as typed; asked again next time the app starts.
    })
    .finally(() => {
      setArrived((n) => n + 1);
      for (const f of told) f();
      if (waiting.length) setTimeout(askWaiting, 0);
    });
}
