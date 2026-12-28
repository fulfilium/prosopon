// `press.ts` over a page of its own: the instant of a press, and that a press which acted as it began does nothing more,
// whatever stands under the finger by then. And the keys that press a button from anywhere on the page.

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
  const wall = ev => Math.round(Date.now() - (performance.now() - ev.timeStamp))
  addEventListener("pointerdown", ev => (window.went = wall(ev)), true)
  for (const type of ["pointerup", "keyup"]) addEventListener(type, ev => (window.left = wall(ev)), true)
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

writeFileSync(
  join(site, "keys.html"),
  `<!doctype html><meta charset="utf-8"><style>button, input { display: block; width: 200px; height: 40px }</style>
<button id="other">Other</button><input id="field"><button id="play" aria-keyshortcuts="Space Enter">Play</button>
<button id="back" aria-keyshortcuts="PageDown">Back</button><button id="second" aria-keyshortcuts="Space">Second</button>
<script type="module">
  import { pressed, shortcuts } from "./press.js"
  window.said = []
  addEventListener("keydown", ev => (window.went = Math.round(Date.now() - (performance.now() - ev.timeStamp))), true)
  // What a page's own key subscription hears.
  document.addEventListener("keydown", ev => ev.key === " " && said.push(["page", 0]))
  shortcuts()
  for (const id of ["other", "play", "back", "second"])
    pressed(document.getElementById(id), id === "back" ? "down" : "press", moment => said.push([id, moment]))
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

scene("each kind tells the instant at which it acts: one as the finger comes down, one as it leaves", async () => {
  await open();
  for (const id of ["release", "down"]) {
    await page.pointer("Down", await centre(id), "Finger");
    await held();
    await page.pointer("Up", await centre(id), "Finger");
    await page.waitFor(`said.some(([name]) => name === "${id}")`);
    const late = await page.evaluate<number>(`Math.abs(said.at(-1)[1] - ${id === "down" ? "went" : "left"})`);
    // The other instant is a whole hold away. A few ms are the wall clock's, corrected between its two readings.
    assert.ok(late < hold / 2, `${id} told an instant ${late} ms from its act`);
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

scene("a release pressed by Space tells the instant the key came up", async () => {
  await open();
  await page.evaluate(`document.getElementById("release").focus()`);
  await page.key("Down", " ");
  await held();
  await page.key("Up", " ");
  await page.waitFor(`said.length === 1`);
  const late = await page.evaluate<number>(`Math.abs(said[0][1] - left)`);
  assert.ok(late < hold / 2, `told an instant ${late} ms from the key coming up`);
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

const openKeys = async (): Promise<void> => {
  await page.navigate(`${address}keys.html`);
  await page.waitFor(`window.said !== undefined`);
};
const stroke = async (key: string): Promise<void> => {
  await page.key("Down", key);
  await page.key("Up", key);
};
const fresh = (): Promise<unknown> => page.evaluate(`void (said.length = 0)`);
const set = (id: string, name: string, value: string): Promise<unknown> =>
  page.evaluate(`document.getElementById("${id}").setAttribute("${name}", "${value}")`);

scene("a key presses the button that names it, with the key's instant, also after a finger pressed another", async () => {
  await openKeys();
  for (const key of [" ", "Enter", "PageDown"]) {
    await stroke(key);
    const late = await page.evaluate<number>(`Math.abs(said.at(-1)[1] - went)`);
    assert.ok(late <= 2, `the key ${JSON.stringify(key)} told an instant ${late} ms from its own`);
  }
  assert.deepEqual(await acts(), ["play", "play", "back"]);
  for (const id of ["other", "back"]) {
    await page.click(`#${id}`);
    await fresh();
    await stroke(" ");
    await stroke("Enter");
    assert.deepEqual(await acts(), ["play", "play"], `after a press of ${id}`);
  }
});

scene("a button reached with the keyboard keeps its Space and Enter, and not another button's key", async () => {
  await openKeys();
  await stroke("Tab");
  await stroke(" ");
  await stroke("Enter");
  await stroke("PageDown");
  assert.deepEqual((await acts()).filter((name) => name !== "page"), ["other", "other", "back"]);
});

scene("a field keeps the key, and a chord is the browser's", async () => {
  await openKeys();
  await page.click("#field");
  await stroke(" ");
  assert.equal(await page.evaluate(`document.getElementById("field").value`), " ");
  assert.deepEqual(await acts(), ["page"]);
  await page.evaluate(`document.activeElement.blur(), void (said.length = 0)`);
  await page.evaluate(`document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", ctrlKey: true, bubbles: true }))`);
  assert.deepEqual(await acts(), []);
});

scene("a held key presses once, also when its press takes the button away and focuses another", async () => {
  await openKeys();
  for (const step of ["Down", "Repeat", "Repeat", "Up"] as const) await page.key(step, " ");
  assert.deepEqual(await acts(), ["play"]);
  await fresh();
  // As a button that opens a sheet does: what names the key goes, and another button takes the focus.
  await page.evaluate(`document.getElementById("play").addEventListener("click", () => {
    document.getElementById("play").remove();
    document.getElementById("other").focus({ focusVisible: true });
  })`);
  for (const step of ["Down", "Repeat", "Repeat", "Up"] as const) await page.key(step, "Enter");
  assert.deepEqual(await acts(), ["play"]);
});

scene("of two buttons the first that is on has the key, and a button that is off has none", async () => {
  await openKeys();
  await set("play", "disabled", "");
  await stroke(" ");
  await set("second", "aria-disabled", "true");
  await stroke(" ");
  // Both are shown, so the key is still theirs and the page does not hear it.
  assert.deepEqual(await acts(), ["second"]);
  await fresh();
  await set("play", "style", "display: none");
  await set("second", "style", "visibility: hidden");
  await stroke(" ");
  assert.deepEqual(await acts(), ["page"]);
});

scene("under a sheet nothing is pressed, and a button on the sheet that names the key has it", async () => {
  await openKeys();
  await page.evaluate(`document.body.insertAdjacentHTML("beforeend", '<div data-layer="s"><button id="close">Close</button></div>')`);
  await page.evaluate(`document.getElementById("close").addEventListener("click", () => said.push(["close", 0]))`);
  await page.click("#close");
  await fresh();
  await stroke(" ");
  await stroke("PageDown");
  assert.deepEqual(await acts(), []);
  await set("close", "aria-keyshortcuts", "Space");
  await stroke(" ");
  assert.deepEqual(await acts(), ["close"]);
  // A sheet of a tile that is behind is in the document and not shown.
  await fresh();
  await page.evaluate(`document.body.insertAdjacentHTML("beforeend", '<div data-layer="behind" hidden></div>')`);
  await stroke(" ");
  assert.deepEqual(await acts(), ["close"]);
});

scene("a heading that the page focused keeps no key", async () => {
  await openKeys();
  await stroke("Tab");
  await page.evaluate(`document.body.insertAdjacentHTML("afterbegin", '<h1 tabindex="-1">Takes</h1>')`);
  await page.evaluate(`document.querySelector("h1").focus({ focusVisible: true })`);
  await stroke(" ");
  assert.deepEqual(await acts(), ["play"]);
});
