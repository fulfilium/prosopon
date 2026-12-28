// The law of a press right after a change, over plain values: what moved and what came are one fact.

import { test } from "node:test";
import assert from "node:assert/strict";
import stay from "../src/prosopon/stay";
import still from "../src/prosopon/still";
import random from "./random";

// A row is only told from another here, never read.
const nodes = Array.from({ length: 6 }, (_, id) => ({ id }) as unknown as Element);
const HEIGHT = 100;
const ROW = 40;

type Page = { readonly rows: readonly Element[]; readonly at: number };
const shown = ({ rows, at }: Page): still.Seen[] =>
  rows.map((node, i) => ({ node, offset: i * ROW, top: i * ROW - at })).filter((s) => s.top + ROW > 0 && s.top < HEIGHT);
const under = (page: Page, y: number): Element | undefined => page.rows[Math.floor((y + page.at) / ROW)];

const over = (run: (next: (below: number) => number, page: Page) => void): void => {
  const next = random(17);
  const rows = (): Element[] => nodes.filter(() => next(3) > 0);
  for (let i = 0; i < 2000; i++) run(next, { rows: rows(), at: next(3) * 15 });
};

test("what stands under the finger after a change is new there, or it stood there before", () =>
  over((next, before) => {
    const after = { ...before, rows: nodes.filter(() => next(3) > 0) };
    const news = still.news(shown(before), shown(after), false);
    for (let y = 0; y < HEIGHT; y += 7) {
      const node = under(after, y);
      if (node !== undefined) assert.equal(news.includes(node), node !== under(before, y));
    }
  }));

test("a scroll makes nothing new", () =>
  over((next, before) => assert.deepEqual(still.news(shown(before), shown({ ...before, at: next(60) }), true), [])));

test("a press counts from half a second on", () => {
  assert.ok(stay.early(1000, 1000) && stay.early(1000, 1499));
  assert.ok(!stay.early(1000, 1500));
});
