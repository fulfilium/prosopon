/**
 * The gallery (`web/run.sh gallery`): every piece in every state it has, photographed at a phone's width and at a desk's,
 * in both themes.
 * The pictures are checked in under `web/e2e/gallery/`; the scene writes them there, so a change to a piece shows as a
 * change to a picture. `zbarimg` reads the codes back from the pictures, as a camera would.
 */

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { PHONE, suite } from "../harness/harness";
import { serve } from "./apps";

const DESK: readonly [number, number] = [1280, 800];
const PICTURES = join("web", "e2e", "gallery");
const BASE = await serve("gallery");
mkdirSync(PICTURES, { recursive: true });

/** The page's whole height at `size`'s width, photographed in one picture. */
const phone = await suite("gallery", PHONE);

const photograph = async (name: string, size: readonly [number, number], scheme: "light" | "dark"): Promise<void> => {
  await phone.page.colorScheme(scheme);
  await phone.page.viewport(size[0], size[1]);
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
  // What enters has come to rest; what turns while it waits goes on for ever.
  await phone.page.waitFor(`document.getAnimations().every((a) => a.effect.getComputedTiming().iterations === Infinity)`);
  const height = await phone.page.evaluate<number>(`document.documentElement.scrollHeight`);
  await phone.page.viewport(size[0], Math.max(size[1], height));
  await phone.page.screenshot(join(PICTURES, `${name}.png`));
};

phone.scene("every entry is headed by its piece and its state", async () => {
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
  const heads = await phone.page.evaluate<string[]>(`[...document.querySelectorAll(".example > h2")].map(h => h.textContent)`);
  assert.equal(new Set(heads).size, heads.length, "each piece and state is listed once");
  assert.ok(heads.every((head) => head.includes(": ")));
});

phone.scene("the gallery at a phone's width and at a desk's, in both themes", async () => {
  await photograph("phone", PHONE, "light");
  await photograph("phone-dark", PHONE, "dark");
  await photograph("desk", DESK, "light");
  await photograph("desk-dark", DESK, "dark");
});

// The texts of the gallery's codes, as `components::code` states them.
const CODES = ["https://example.test/#join", `https://example.test/#join.${"0123456789abcdef".repeat(8)}`];

phone.scene("a camera reads each code from the drawn picture, in both themes", async () => {
  for (const name of ["phone", "phone-dark"]) {
    const read = execFileSync("zbarimg", ["--raw", "-q", join(PICTURES, `${name}.png`)], { encoding: "utf8" });
    assert.deepEqual(read.trim().split("\n").sort(), [...CODES].sort(), name);
  }
});

/** Where the bar and the line at its value end, for each such row, and every bar's length, as the page is written `dir`. */
const measured = (dir: "ltr" | "rtl"): Promise<{ bars: number[]; lines: number[]; scales: number[] }> =>
  phone.page.evaluate(`(() => {
    document.documentElement.dir = "${dir}";
    const box = (e) => e.getBoundingClientRect();
    // From the start of the scale, so that a mirror gives the same numbers.
    const end = (e) => "${dir}" === "ltr" ? box(e).right - box(e.parentElement).left : box(e.parentElement).right - box(e).left;
    const ends = (what) => [...document.querySelectorAll(what)].map((e) => Math.round(end(e) * 8) / 8);
    return {
      bars: ends(".prosopon-scale > .prosopon-bar"),
      lines: ends(".prosopon-scale > .prosopon-against"),
      scales: [...new Set([...document.querySelectorAll(".prosopon-scale")].map((e) => box(e).width))],
    };
  })()`);

phone.scene("a line at a bar's value ends where the bar ends, all scales are equally long, and right-to-left is the mirror", async () => {
  for (const [width, height] of [PHONE, DESK]) {
    await phone.page.viewport(width, height);
    await phone.page.navigate(BASE);
    await phone.page.waitFor(`document.querySelectorAll(".prosopon-scale").length > 0`);
    const drawn = await measured("ltr");
    assert.equal(drawn.scales.length, 1);
    assert.ok(drawn.lines.some((line) => drawn.bars.includes(line)));
    assert.deepEqual(await measured("rtl"), drawn);
  }
});

phone.scene("a bar goes to its new place and nothing else on the page moves", async () => {
  await phone.page.viewport(PHONE[0], PHONE[1]);
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".prosopon-scale").length > 0`);
  await phone.page.waitFor(`document.getAnimations().every((a) => a.effect.getComputedTiming().iterations === Infinity)`);
  const moved = await phone.page.evaluate<{ part: number; others: number }>(`(async () => {
    const all = [...document.querySelectorAll(".example, .prosopon-item, .prosopon-item *")];
    const boxes = () => all.map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].join(); });
    const bar = document.querySelector(".prosopon-bar");
    const before = boxes();
    bar.style.setProperty("--p", "0.2");
    bar.getBoundingClientRect();
    for (const a of bar.getAnimations()) { a.pause(); a.currentTime = 100; }
    const part = bar.getBoundingClientRect().width / bar.parentElement.getBoundingClientRect().width;
    const after = boxes();
    return { part, others: all.filter((e, n) => e !== bar && before[n] !== after[n]).length };
  })()`);
  assert.equal(moved.others, 0);
  assert.ok(moved.part > 0.2 && moved.part < 0.82, `on its way at ${moved.part}`);
});

phone.scene("a press anywhere on a row that opens reaches what opens it, or the row's own press", async () => {
  for (const [width, height] of [PHONE, DESK]) {
    await phone.page.viewport(width, height);
    await phone.page.navigate(BASE);
    await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
    const reached = await phone.page.evaluate<string[]>(`[...document.querySelectorAll(".prosopon-item:has(> .prosopon-item-open), .prosopon-unfolds-head")].flatMap((row) => {
      row.scrollIntoView({ block: "center" });
      const r = row.getBoundingClientRect();
      const found = new Set();
      for (let y = r.top + 2; y < r.bottom - 2; y += 4)
        for (let x = r.left + r.width / 4; x < r.right - r.width / 4; x += 4)
          found.add(document.elementFromPoint(x, y).closest(".prosopon-item-open, .prosopon-item-press, .prosopon-unfolds-title, .prosopon-unfolds-head button")?.tagName ?? row.textContent);
      return [...found];
    })`);
    assert.deepEqual(reached.filter((what) => !["BUTTON", "A"].includes(what)), []);
  }
});
