import { readSheet } from "../src/player/score.ts";
import {
  beginning,
  frameAt,
  grid,
  jump,
  groupNotes,
  links,
  locate,
  readClock,
  rebound,
} from "../src/practice/timeline.ts";
import assert from "node:assert/strict";
import test from "node:test";

test("measured tile dimensions and a curved jump align at both key edges", () => {
  const { width, height, points } = grid(
    {
      hidden: false,
      placement: [
        140 / 1387,
        134 / 831,
        1062 / 1387,
        603 / 831,
        105 / 1387,
        96 / 831,
      ],
    },
    1387,
    831,
  );
  assert.equal(width, 105);
  assert.equal(height, 96);
  assert.equal(points[7].x, 601);
  assert.equal(jump(points[7], points[7], width, height, 1387, 831), null);
  for (const a of points)
    for (const b of points) {
      if (a === b) continue;
      const j = jump(a, b, width, height, 1387, 831);
      assert(j);
      assert.deepEqual(j.at(0), j.start);
      assert.deepEqual(j.at(1), j.end);
      const mid = j.at(0.5);
      const rise = Math.hypot(
        mid.x - (j.start.x + j.end.x) / 2,
        mid.y - (j.start.y + j.end.y) / 2,
      );
      assert(rise > 8);
      for (const [p, c] of [
        [j.start, a],
        [j.end, b],
      ]) {
        const r = height * 0.17;
        const d = Math.hypot(
          Math.max(0, Math.abs(p.x - c.x) - width / 2 + r),
          Math.max(0, Math.abs(p.y - c.y) - height / 2 + r),
        );
        assert(Math.abs(d - r) < 0.15);
      }
    }
});

test("simultaneous notes stay together and nearby attacks stay separate", () => {
  const s = readSheet(
    JSON.stringify([
      {
        songNotes: [
          { time: 40, key: "1Key0" },
          { time: 0, key: "1Key1" },
          { time: 0, key: "1Key0" },
          { time: 0, key: "1Key0" },
        ],
      },
    ]),
  );
  const beats = groupNotes(s);
  assert.deepEqual(beats, [
    { at: 0, keys: [0, 1] },
    { at: 40, keys: [0] },
  ]);
  assert.equal(beginning(s), -1500);
  assert.equal(frameAt(beats, -750).u, 0.5);
  assert.equal(frameAt(beats, 0).prev, beats[0]);
  assert.equal(frameAt(beats, 20).u, 0.5);
  assert.equal(frameAt(beats, 40).target, undefined);
  assert.equal(frameAt(beats, -1).target, beats[0]);
});
test("a repeated key needs a new box, no detour to a different key", () => {
  assert.deepEqual(links({ keys: [0, 14] }, { keys: [0, 13] }), [
    { start: 0, end: 0 },
    { start: 14, end: 13 },
  ]);
});
test("seek and preview at the 60k event limit", () => {
  const beats = Array.from({ length: 60000 }, (_, i) => ({
    at: 2500 + i * 20,
    keys: [0],
  }));
  assert.equal(locate(beats, beats.at(-1).at), 60000);
  assert.equal(locate(beats, 2499), 0);
  assert.equal(frameAt(beats, 0).u, 0);
  assert.equal(frameAt(beats, 2510).next.at, 2540);
});
test("speed changes preserve the cursor and loop from the count-in", () => {
  const state = {
    at: 100,
    position: -1500,
    running: true,
    speed: 0.5,
    duration: 12000,
    first: -1500,
    repeat: false,
  };
  const t = readClock(state, 4100);
  assert.equal(t, 500);
  const fast = { ...state, position: t, at: 4100, speed: 1.5 };
  assert.equal(readClock(fast, 4500), 1100);
  assert.equal(readClock({ ...fast, running: false }, 6000), 500);
  assert.equal(readClock(fast, 15000), 12000);
  assert.equal(readClock({ ...state, repeat: true }, 27100), -1500);
  assert.equal(readClock({ ...state, repeat: true }, 27200), -1450);
});
// The 2560 × 1317 window capture has a 12 px left inset and a 52 px top inset.
const client = [
  807 / 2536,
  170 / 1253,
  1729 / 2536,
  640 / 1253,
  105 / 2536,
  96 / 1253,
];
test("the detected client coordinates align with all 15 screenshot keys at different DPI scales", () => {
  for (const dpr of [1, 1.25, 1.5, 1.75, 2]) {
    const g = grid(
      { hidden: false, placement: client },
      Math.round(2536 / dpr),
      Math.round(1253 / dpr),
    );
    assert.equal(g.points.length, 15);
    for (const [i, p] of g.points.entries()) {
      const x = [819, 1050, 1280, 1510, 1741][i % 5];
      const y = [222, 457, 692][Math.floor(i / 5)];
      assert(Math.abs(p.x * dpr + 12 - x) <= 1);
      assert(Math.abs(p.y * dpr + 52 - y) <= 1);
    }
    assert(Math.abs(g.width * dpr - 105) < 1);
    assert(Math.abs(g.height * dpr - 96) < 1);
  }
});
test("missing, hidden or invalid measurements leave no grid, even after a successful scan", () => {
  const update = { hidden: false, placement: client };
  assert(grid(update, 2536, 1253));
  assert.equal(grid({ ...update, hidden: true }, 2536, 1253), undefined);
  assert.equal(grid(update, 0, 0), undefined);
  for (const placement of [
    undefined,
    [],
    client.slice(0, 4),
    [0.1, 0.1, 0.8, 0.9, NaN, 0.1],
    [0.8, 0.1, 0.2, 0.9, 0.1, 0.1],
  ]) {
    assert.equal(grid({ hidden: false, placement }, 1920, 1080), undefined);
  }
});
test("repeated notes hop over the same key without covering its letter or another key", () => {
  const g = grid({ hidden: false, placement: client }, 2536, 1253);
  const radius = 9;
  for (const [i, key] of g.points.entries()) {
    const apex = rebound(g, i, 0.5, radius, 1253);
    assert.equal(apex.x, key.x);
    assert(apex.y < rebound(g, i, 0, radius, 1253).y);
    for (let j = 0; j <= 20; j++) {
      const p = rebound(g, i, j / 20, radius, 1253);
      assert(Math.abs(p.x - key.x) + radius < g.width / 2);
      assert(
        g.points.every(
          (other) =>
            Math.abs(p.x - other.x) > g.width / 2 + radius ||
            Math.abs(p.y - other.y) > g.height / 2 + radius,
        ),
      );
    }
  }
});
