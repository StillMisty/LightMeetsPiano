import type { Score } from "../player/score";

export type Beat = { at: number; keys: number[] };
export const lead = 1500;

/** Only group notes that actually start together, preserving fast ornaments. */
export function groupNotes(score: Score): Beat[] {
  const beats: Beat[] = [];
  for (const [at, key] of score.notes) {
    const last = beats[beats.length - 1];
    if (last && last.at === at) last.keys.push(key);
    else beats.push({ at, keys: [key] });
  }
  return beats;
}

/** Cursor is the first future beat, even when scrubbing backwards. */
export function locate(beats: Beat[], t: number) {
  let a = 0,
    b = beats.length;
  while (a < b) {
    const i = (a + b) >>> 1;
    if (beats[i].at <= t) a = i + 1;
    else b = i;
  }
  return a;
}

export function frameAt(beats: Beat[], t: number) {
  const i = locate(beats, t);
  const prev = beats[i - 1],
    target = beats[i],
    next = beats[i + 1];
  const from = prev?.at ?? (target ? target.at - lead : 0);
  const u = target ? Math.max(0, (t - from) / (target.at - from)) : 0;
  return { prev, target, next, u, index: i };
}

// For each destination use a nearby source, keeping chord paths sparse.
export function links(from: Beat, to: Beat) {
  return to.keys.map((end) => {
    const d = (k: number) =>
      ((k % 5) - (end % 5)) ** 2 +
      (Math.floor(k / 5) - Math.floor(end / 5)) ** 2;
    return { start: from.keys.reduce((a, b) => (d(b) < d(a) ? b : a)), end };
  });
}

export function beginning(score: Score) {
  return Math.min(0, score.notes[0][0] - lead);
}

// Both WebViews use the same absolute monotonic clock, even if the controller is hidden.
export type Transport = {
  at: number;
  position: number;
  running: boolean;
  speed: number;
  duration: number;
  first: number;
  repeat: boolean;
};
export const now = () => performance.timeOrigin + performance.now();
export function readClock(state: Transport, stamp: number) {
  const t =
    state.position +
    (state.running ? Math.max(0, stamp - state.at) * state.speed : 0);
  if (t < state.duration) return t;
  return state.running && state.repeat
    ? state.first + ((t - state.first) % (state.duration - state.first))
    : state.duration;
}
export type Update = {
  clock: Transport;
  placement?: Placement;
  hidden: boolean;
  beats?: Beat[];
};
// All six values are relative to the game client, independent of display DPI.
export type Placement = [number, number, number, number, number, number];
// Every update has to stand on its own. Never reuse the last placement when
// the instrument disappears or the current viewport is still being measured.
export function grid(
  { hidden, placement }: Pick<Update, "hidden" | "placement">,
  w: number,
  h: number,
) {
  if (
    hidden ||
    w < 1 ||
    h < 1 ||
    !Array.isArray(placement) ||
    placement.length !== 6 ||
    !placement.every((v) => Number.isFinite(v) && v > 0 && v <= 1)
  )
    return;
  const [l, t, r, b, width, height] = placement;
  const dx = (r - l) / 4,
    dy = (b - t) / 2;
  if (width > dx || height > dy) return;
  return {
    width: width * w,
    height: height * h,
    points: Array.from({ length: 15 }, (_, i) => ({
      x: (l + (i % 5) * dx) * w,
      y: (t + Math.floor(i / 5) * dy) * h,
    })),
  };
}
export type Grid = NonNullable<ReturnType<typeof grid>>;

type Point = { x: number; y: number };
// For a repeated note the marker hops just above that key. Alternating the
// direction joins consecutive hops without moving to a different key.
export function rebound(
  g: Grid,
  key: number,
  phase: number,
  radius: number,
  viewH: number,
) {
  const { x, y } = g.points[key];
  const gap = g.points[5].y - g.points[0].y - g.height;
  const above = key < 5 ? y - g.height / 2 : gap;
  const below = key >= 10 ? viewH - y - g.height / 2 : gap;
  const up = above >= radius * 3.5 || above >= below;
  const lift = Math.min(g.height * 0.3, (up ? above : below) - radius * 2.6);
  if (lift <= 0) return;
  return {
    x: x + (phase - 0.5) * g.width * 0.52,
    y:
      y +
      (up ? -1 : 1) *
        (g.height / 2 + radius * 1.3 + lift * 4 * phase * (1 - phase)),
  };
}

// One clipped quadratic controls both the hairline and the moving marker.
// Bend upward for horizontal travel, sideways for vertical travel.
export function jump(
  a: Point,
  b: Point,
  w: number,
  h: number,
  viewW: number,
  viewH: number,
) {
  const dx = b.x - a.x,
    dy = b.y - a.y;
  const length = Math.hypot(dx, dy);
  if (length < 1) return null;
  const vertical = Math.abs(dy) > Math.abs(dx) * 1.35;
  const midX = (a.x + b.x) / 2,
    midY = (a.y + b.y) / 2;
  const s = vertical
    ? (midX > viewW * 0.5 ? 1 : -1) * Math.sign(dy)
    : -(Math.sign(dx) || 1);
  const height = Math.min(length * 0.235, Math.min(w, h) * 1.18);
  const cx = Math.min(
    viewW - 6,
    Math.max(6, midX - ((s * dy) / length) * height * 2),
  );
  const cy = Math.min(
    viewH - 6,
    Math.max(6, midY + ((s * dx) / length) * height * 2),
  );
  const curve = (u: number) => ({
    x: (1 - u) ** 2 * a.x + 2 * u * (1 - u) * cx + u * u * b.x,
    y: (1 - u) ** 2 * a.y + 2 * u * (1 - u) * cy + u * u * b.y,
  });
  // Intersect the actual curve with the rounded key, not its straight chord.
  function edge(p: Point, back: boolean) {
    let lo = 0,
      hi = 0.5;
    const radius = Math.min(w, h) * 0.17;
    for (let i = 0; i < 13; i++) {
      const t = (lo + hi) / 2,
        q = curve(back ? 1 - t : t);
      const x = Math.max(0, Math.abs(q.x - p.x) - w / 2 + radius);
      const y = Math.max(0, Math.abs(q.y - p.y) - h / 2 + radius);
      if (x * x + y * y < radius * radius) lo = t;
      else hi = t;
    }
    return back ? 1 - hi : hi;
  }
  const u = edge(a, false),
    v = edge(b, true);
  if (v <= u) return null;
  const start = curve(u),
    end = curve(v),
    mid = curve((u + v) / 2);
  return {
    start,
    end,
    control: {
      x: 2 * mid.x - (start.x + end.x) / 2,
      y: 2 * mid.y - (start.y + end.y) / 2,
    },
    at: (phase: number) => curve(u + (v - u) * phase),
  };
}
