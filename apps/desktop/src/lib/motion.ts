// SPDX-License-Identifier: AGPL-3.0-only
// Motion in script (D15), for what CSS cannot do alone: a number rolling to its
// new value. Same rules as the tokens: the brand curve, 120-200 ms, no bounce,
// nothing at all under prefers-reduced-motion.

/** cubic-bezier(x1, y1, x2, y2) as an easing function of t in [0, 1]. */
export function bezier(x1: number, y1: number, x2: number, y2: number): (t: number) => number {
  const ax = 1 + 3 * x1 - 3 * x2;
  const bx = 3 * x2 - 6 * x1;
  const cx = 3 * x1;
  const ay = 1 + 3 * y1 - 3 * y2;
  const by = 3 * y2 - 6 * y1;
  const cy = 3 * y1;
  const x = (s: number) => ((ax * s + bx) * s + cx) * s;
  const dx = (s: number) => (3 * ax * s + 2 * bx) * s + cx;
  const y = (s: number) => ((ay * s + by) * s + cy) * s;
  return (t) => {
    if (t <= 0) return 0;
    if (t >= 1) return 1;
    let s = t;
    for (let i = 0; i < 8; i++) {
      const d = dx(s);
      if (Math.abs(d) < 1e-6) break;
      s -= (x(s) - t) / d;
    }
    return y(Math.min(1, Math.max(0, s)));
  };
}

/** --ease: cubic-bezier(.2, 0, 0, 1). */
export const ease = bezier(0.2, 0, 0, 1);

export function reducedMotion(): boolean {
  return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** --duration-slow; the plan's ceiling for any animation is 250 ms. */
export const ROLL_MS = 200;

/**
 * Calls `set` with values from `from` to `to` over `ms`, on animation frames.
 * Returns a stop function. Under reduced motion, sets `to` at once.
 */
export function roll(from: number, to: number, set: (v: number) => void, ms = ROLL_MS): () => void {
  if (from === to || reducedMotion()) {
    set(to);
    return () => {};
  }
  const t0 = performance.now();
  let id = requestAnimationFrame(function frame(now) {
    const p = Math.min(1, (now - t0) / ms);
    set(from + (to - from) * ease(p));
    if (p < 1) id = requestAnimationFrame(frame);
  });
  return () => cancelAnimationFrame(id);
}
