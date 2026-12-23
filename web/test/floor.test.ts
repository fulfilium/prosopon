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

const onStanding = (all: readonly floor.Thing[]): floor.Thing[] => all.filter(t => t.layer !== "sheet");

const tiled = (next: (below: number) => number): floor.Tile[] =>
  Array.from({ length: next(4) }, () => ({ gap: [0, 0, 16, 49, 300][next(5)] ?? 0, things: onStanding(things(next)) }));

// The upper edge of a thing of a tile in the window: its tile's gap, where the tile's own foot places it, and its height.
const edge = (outside: readonly floor.Thing[], tile: floor.Tile, thing: floor.Thing): number => {
  const sheets = outside.filter(t => t.layer === "sheet").map(t => ({ layer: t.layer, height: Math.max(0, t.height - tile.gap) }));
  return tile.gap + floor.stand(floor.foot([...tile.things, ...sheets]), thing.layer) + thing.height;
};

// Every thing that is shown, with its upper edge as it is drawn.
const edges = (outside: readonly floor.Thing[], tiles: readonly floor.Tile[]): { layer: floor.Layer; upper: number }[] => {
  const window = floor.across(outside, tiles);
  const shown = (t: floor.Thing): boolean => t.height > 0;
  return [
    ...outside.filter(shown).map(t => ({ layer: t.layer, upper: floor.stand(window, t.layer) + t.height })),
    ...tiles.flatMap(tile => tile.things.filter(shown).map(t => ({ layer: t.layer, upper: edge(outside, tile, t) }))),
  ];
};

test("a thing of the window never covers a thing of a lower layer, whichever tile that one stands in", () =>
  over((next, outside) => {
    const tiles = tiled(next);
    const window = floor.across(outside, tiles);
    for (const above of outside) {
      if (above.layer === "sheet" || above.height === 0) continue;
      const lower = edges(outside, tiles).filter(e => floor.LAYERS.indexOf(e.layer) < floor.LAYERS.indexOf(above.layer));
      for (const below of lower) assert.ok(floor.stand(window, above.layer) >= below.upper, `${above.layer} covers ${below.layer} in ${JSON.stringify({ outside, tiles })}`);
    }
  }));

test("the window's top is the upper edge of one of the things, and none is higher", () =>
  over((next, outside) => {
    const tiles = tiled(next);
    const window = floor.across(outside, tiles);
    const uppers = edges(outside, tiles).map(e => e.upper);
    // The notice is the last layer, so this is the top of every layer, the sheet with them.
    assert.equal(floor.stand(window, "notice") + window.notice, Math.max(0, ...uppers), JSON.stringify({ outside, tiles }));
  }));

test("with no tile, or one tile that reaches the window's bottom and nothing outside it, the window's foot is that of its things", () =>
  over((_, all) => {
    assert.deepEqual(floor.across(all, []), floor.foot(all));
    assert.deepEqual(floor.across(all.filter(t => t.layer === "sheet"), [{ gap: 0, things: onStanding(all) }]), floor.foot(all));
  }));

test("a tile's gap counts once, however many layers it has", () => {
  const window = floor.across([], [{ gap: 16, things: [{ layer: "dock", height: 100 }, { layer: "line", height: 40 }] }]);
  assert.equal(floor.top(window), 156);
});
