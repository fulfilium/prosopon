// `press.ts` over a page of its own: the instant of a press, and that a press which acted as it began does nothing more,
// whatever stands under the finger by then.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { serveSite, suite } from "../harness/harness";

const site = mkdtempSync(join(tmpdir(), "prosopon-press-"));
copyFileSync("web/serve.mjs", join(site, "serve.mjs"));
execFileSync("esbuild", ["web/src/prosopon/press.ts", "--bundle", "--format=esm", `--outfile=${join(site, "press.js")}`], { encoding: "utf8" });
writeFileSync(
  join(site, "index.html"),
  `<!doctype html><meta charset="utf-8"><style>button { display: block; width: 200px; height: 60px }</style>
<button id="release">Release</button><button id="down">Down</button><button id="turns">Record</button>
<script type="module">
  import { pressed } from "./press.js"
  window.said = []
  addEventListener("pointerdown", ev => (window.went = Math.round(Date.now() - (performance.now() - ev.timeStamp))), true)
  for (const on of ["release", "down"])
    pressed(document.getElementById(on), on === "down" ? "down" : "press", moment => said.push([on, moment]))
  // Acts as it goes down, and is at once another button with another act, as a redraw makes it.
  const turns = document.getElementById("turns")
  const stop = pressed(turns, "down", () => {
    said.push(["record", 0])
    stop()
    turns.textContent = "Stop"
    pressed(turns, "press", () => said.push(["stop", 0]))
  })
</script>`,
);

const address = await serveSite(site);
const { page, scene } = await suite("press");

const acts = (): Promise<string[]> => page.evaluate(`said.map(([name]) => name)`);
const centre = (id: string): Promise<[number, number]> =>
  page.evaluate(`(({ x, y, width, height }) => [x + width / 2, y + height / 2])(document.getElementById("${id}").getBoundingClientRect())`);
const open = async (): Promise<void> => {
  await page.navigate(address);
  await page.waitFor(`window.said !== undefined`);
};
const hold = 300; // ms
const held = (): Promise<unknown> => page.evaluate(`new Promise((done) => setTimeout(done, ${hold}))`);

scene("both kinds tell the instant the finger went down, and only one waits for it to leave", async () => {
  await open();
  for (const id of ["release", "down"]) {
    await page.pointer("Down", await centre(id), "Finger");
    await held();
    await page.pointer("Up", await centre(id), "Finger");
    await page.waitFor(`said.some(([name]) => name === "${id}")`);
    const late = await page.evaluate<number>(`Math.abs(said.at(-1)[1] - went)`);
    // The instant the finger left is a whole hold away. A few ms are the wall clock's, corrected between its two readings.
    assert.ok(late < hold / 2, `${id} told an instant ${late} ms from the finger's`);
  }
  assert.deepEqual(await acts(), ["release", "down"]);
});

scene("a finger that slides off takes back a release and nothing else", async () => {
  await open();
  for (const id of ["release", "down"]) await page.drag([await centre(id), [350, 500]], "Mouse");
  assert.deepEqual(await acts(), ["down"]);
  await page.click("#release");
  assert.deepEqual(await acts(), ["down", "release"]);
});

scene("a held key presses once, and a click with no pointer presses", async () => {
  await open();
  for (const key of ["Enter", " "]) {
    await page.evaluate(`document.getElementById("down").focus()`);
    for (const step of ["Down", "Repeat", "Repeat", "Up"] as const) await page.key(step, key);
  }
  assert.deepEqual(await acts(), ["down", "down"]);
  await page.evaluate(`document.getElementById("down").click(), document.getElementById("release").click()`);
  assert.deepEqual(await acts(), ["down", "down", "down", "release"]);
});

scene("the press that acted as it began does nothing to the button that stands there next", async () => {
  await open();
  await page.clickText("button", "Record");
  assert.deepEqual(await acts(), ["record"]);
  await page.clickText("button", "Stop");
  assert.deepEqual(await acts(), ["record", "stop"]);
  for (const key of ["Enter", " "]) {
    await open();
    await page.evaluate(`document.getElementById("turns").focus()`);
    for (const step of ["Down", "Repeat", "Up"] as const) await page.key(step, key);
    assert.deepEqual(await acts(), ["record"], `the key ${JSON.stringify(key)}`);
  }
});
