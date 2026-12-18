// A time limit that waits while it is held: a toast stays while it is pointed at or focused, and
// counts on from where it was when let go (at least `LEAVE_MS` more). Pure; the clock is passed in
// for tests.

export interface Clock {
  set(fn: () => void, ms: number): number;
  clear(id: number): void;
  now(): number;
}

export interface Countdown {
  /** Stop counting (the pointer is over it, or the focus in it). */
  pause(): void;
  /** Count on from where it was paused. */
  resume(): void;
  /** Never call `done` (it was closed another way). */
  stop(): void;
}

/** Time left after the pointer or the focus leaves, at least: enough to come back to it. */
export const LEAVE_MS = 2000;

const real: Clock = { set: (fn, ms) => window.setTimeout(fn, ms), clear: (id) => window.clearTimeout(id), now: () => Date.now() };

export function countdown(ms: number, done: () => void, clock: Clock = real): Countdown {
  let left = ms;
  let since = clock.now();
  let timer: number | null = null;
  let over = false;
  const fire = (): void => {
    timer = null;
    over = true;
    done();
  };
  timer = clock.set(fire, left);
  return {
    pause() {
      if (timer === null) return;
      clock.clear(timer);
      timer = null;
      left -= clock.now() - since;
    },
    resume() {
      if (timer !== null || over) return;
      left = Math.max(left, LEAVE_MS);
      since = clock.now();
      timer = clock.set(fire, left);
    },
    stop() {
      if (timer !== null) clock.clear(timer);
      timer = null;
      over = true;
    },
  };
}
