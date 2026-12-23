// The laws of the foot of the window, over plain values.

import { test } from "node:test";
import assert from "node:assert/strict";
import floor from "../src/prosopon/floor";

const random = (seed: number) => {
  let state = seed;
  return (below: number): number => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % below;
  };
};

// Few heights, so that ties and hidden things are common.
const things = (next: (below: number) => number): floor.Thing[] =>
  Array.from({ length: next(8) }, () => ({ layer: floor.LAYERS[next(floor.LAYERS.length)] ?? "bar", height: [0, 0, 20, 44, 64, 300][next(6)] ?? 0 }));

const shuffled = <T>(all: readonly T[], next: (below: number) => number): T[] =>
  all.map(t => [next(1000), t] as const).sort((a, b) => a[0] - b[0]).map(([, t]) => t);

const over = (run: (next: (below: number) => number, all: floor.Thing[]) => void): void => {
  const next = random(11);
  for (let i = 0; i < 2000; i++) run(next, things(next));
};

test("a thing never covers a thing of a layer that it stands on", () =>
  over((_, all) => {
    const heights = floor.foot(all);
    floor.LAYERS.forEach((above, i) => {
      // A sheet stands on nothing: it covers what is under it.
      if (above === "sheet") return;
      for (const below of floor.LAYERS.slice(0, i)) assert.ok(floor.stand(heights, above) >= floor.stand(heights, below) + heights[below], `${above} covers ${below} in ${JSON.stringify(heights)}`);
    });
  }));

test("the offsets depend on the set, not on the order the things come in", () =>
  over((next, all) => assert.deepEqual(floor.foot(shuffled(all, next)), floor.foot(all))));

test("a thing of height 0 changes nothing", () =>
  over((next, all) => assert.deepEqual(floor.foot([...all, { layer: floor.LAYERS[next(floor.LAYERS.length)] ?? "bar", height: 0 }]), floor.foot(all))));

test("a sheet is lifted by nothing under it, and a notice stands on the sheet or on what it covers", () =>
  over((_, all) => {
    const heights = floor.foot(all);
    assert.equal(floor.stand(heights, "sheet"), 0);
    assert.equal(floor.stand(heights, "notice"), Math.max(heights.bar + heights.dock + heights.line, heights.sheet));
    assert.equal(floor.top(heights), heights.bar + heights.dock + heights.line + heights.notice);
  }));

test("while a sheet is open no layer gets lower, and when it closes the foot is read afresh", () =>
  over((next, all) => {
    const before = floor.foot(all);
    const now = floor.foot(things(next));
    const held = floor.held(before, now);
    if (now.sheet === 0) assert.deepEqual(held, now);
    else for (const layer of floor.LAYERS) assert.equal(held[layer], Math.max(before[layer], now[layer]));
  }));
