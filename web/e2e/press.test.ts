// `press.ts` over a page of its own: the instant of a press, and that a press which acted as it began does nothing more,
// whatever stands under the finger by then. And who hears a key pressed anywhere on the page.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { serveSite, suite } from "../harness/harness";

const site = mkdtempSync(join(tmpdir(), "prosopon-press-"));
copyFileSync("web/serve.mjs", join(site, "serve.mjs"));
copyFileSync("crates/components/src/components.css", join(site, "components.css"));
execFileSync("esbuild", ["web/src/prosopon/press.ts", "--bundle", "--format=esm", `--outfile=${join(site, "press.js")}`], { encoding: "utf8" });
writeFileSync(
  join(site, "index.html"),
  `<!doctype html><meta charset="utf-8"><style>button { display: block; width: 200px; height: 60px }</style>
<button id="release">Release</button><button id="down">Down</button><button id="turns">Record</button>
<button id="plain">Plain</button><button id="off" disabled>Off</button><label for="box"><input id="box" type="checkbox">Box</label>
<a id="link" href="#went">Link</a><div style="height: 3000px"></div>
<script type="module">
  import { pressed } from "./press.js"
  window.said = []
  const wall = ev => Math.round(Date.now() - (performance.now() - ev.timeStamp))
  addEventListener("pointerdown", ev => (window.went = wall(ev)), true)
  for (const type of ["pointerup", "keyup"]) addEventListener(type, ev => (window.left = wall(ev)), true)
  for (const on of ["release", "down"])
    pressed(document.getElementById(on), on === "down" ? "down" : "press", moment => said.push([on, moment]))
  // A button that hears the click itself, as a click listener does.
  for (const id of ["plain", "off"]) document.getElementById(id).addEventListener("click", () => said.push([id, 0]))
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

// `#page` and what is in it hear strokes: each says its name with the key it took, and takes the keys in its `data-hears`.
writeFileSync(
  join(site, "keys.html"),
  `<!doctype html><meta charset="utf-8"><link rel="stylesheet" href="components.css"><style>:root { --act: blue } button, input { display: block; width: 200px; height: 40px }</style>
<div id="page" data-hears="j,PageDown, ,Enter,Escape,Ctrl k,Ctrl +"><button id="other">Other</button><input id="field"><input id="clears"><select id="pick"><option>a</option></select><input id="slider" type="range">
<div id="row" data-hears="j,x"><button id="inner">Inner</button></div></div><div id="bar" data-hears="j,b"><button id="low">Low</button></div>
<script type="module">
  import { strike, strokes } from "./press.js"
  window.strike = strike
  window.said = []
  addEventListener("keydown", ev => (window.went = Math.round(Date.now() - (performance.now() - ev.timeStamp))), true)
  // What the page would hear of a key that no list took.
  document.addEventListener("keydown", ev => said.push("page's " + ev.key))
  window.hears = e => strokes(e, words => {
    const [at, again, ctrl, key] = words.split("\\0")
    const named = (ctrl === "" ? "" : "Ctrl ") + key
    if (!e.dataset.hears.split(",").includes(named)) return false
    window.at = Number(at)
    said.push(e.id + (again === "" ? " " : " again ") + named)
    return true
  })
  // As a field that takes its Escape says so.
  document.getElementById("clears").addEventListener("keydown", ev => ev.key === "Escape" && ev.preventDefault())
  for (const e of document.querySelectorAll("[data-hears]")) hears(e)
  for (const e of document.querySelectorAll("button")) e.addEventListener("click", () => said.push("click " + e.id))
</script>`,
);

// A page the painter draws, opened and closed as a host does it. Two of its elements hear: a patch removes one, and the
// other goes with the page.
for (const [from, to] of [["prosopon/painter", "painter"], ["wire/generated/viewtree", "wire"]])
  execFileSync("esbuild", [`web/src/${from}.ts`, "--bundle", "--format=esm", `--outfile=${join(site, `${to}.js`)}`], { encoding: "utf8" });
writeFileSync(
  join(site, "painted.html"),
  `<!doctype html><meta charset="utf-8"><style>body { margin: 0 } div div { width: 300px; height: 150px; touch-action: none }</style><div id="root"></div>
<script type="module">
  import painter from "./painter.js"
  import { EVENTS, OP, TAGS } from "./wire.js"
  // Every number here is under 128, so it is one byte.
  const hearing = id => [OP.Element, id, 0, 0, TAGS.indexOf("button"), OP.Listen, id, EVENTS.indexOf("stroke"), OP.Listen, id, EVENTS.indexOf("click")]
  window.visit = () => {
    const box = document.getElementById("root").appendChild(document.createElement("div"))
    const painted = painter.create(box, () => new Text(""), painter.PLAIN, () => false)
    painted.apply(new Uint8Array([...hearing(1), ...hearing(2), OP.Remove, 1]))
    painted.destroy()
    box.remove()
  }
  window.OP = OP
  window.slider = () => {
    window.said = []
    const painted = painter.create(document.getElementById("root"), () => new Text(""), painter.PLAIN, (id, on, words) => said.push(words) > 0)
    painted.apply(new Uint8Array([OP.Element, 1, 0, 0, TAGS.indexOf("input"), OP.Listen, 1, EVENTS.indexOf("slide")]))
    Object.assign(painted.node(1), { type: "range", max: "10", defaultValue: "2" }).style.width = "300px"
  }
  window.region = () => {
    window.said = []
    window.painted = painter.create(document.getElementById("root"), () => new Text(""), painter.PLAIN, (id, on, words) => said.push(words) > 0)
    painted.apply(new Uint8Array([OP.Element, 1, 0, 0, TAGS.indexOf("div"), OP.Listen, 1, EVENTS.indexOf("fingers")]))
  }
</script>`,
);

// Two regions that hear their fingers, and room around them; what they hear is kept as [finger, phase, region, x, y].
writeFileSync(
  join(site, "fingers.html"),
  `<!doctype html><meta charset="utf-8"><style>body { margin: 0; overflow: hidden } div { width: 300px; height: 150px; touch-action: none } span { display: block; height: 50px }</style>
<div id="a"><span></span></div><div id="b"></div><iframe style="height: 40px"></iframe>
<script type="module">
  import { fingers } from "./press.js"
  window.heard = []
  fingers(target => target.closest("#a, #b"), finger => {
    const tell = (phase, at) => heard.push([finger.id, phase, finger.region.id, at.x, at.y])
    tell("Landed", finger)
    return { move: at => tell("Moved", at), end: tell }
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

scene("a held Enter presses a button that acts as it is left once", async () => {
  await open();
  for (const id of ["release", "plain"]) {
    await page.evaluate(`document.getElementById("${id}").focus()`);
    for (const step of ["Down", "Repeat", "Repeat", "Up"] as const) await page.key(step, "Enter");
  }
  assert.deepEqual(await acts(), ["release", "plain"]);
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

type Step = Parameters<typeof page.touch>[0];
type Down = readonly [number, number, number];
const touch = (step: Step, ...fingers: Down[]): Promise<void> => page.touch(step, fingers);
// A finger, by its number, on the middle of `#id`.
const on = async (number: number, id: string): Promise<Down> => [number, ...(await centre(id))];
const marked = (): Promise<string[]> => page.evaluate(`[...document.querySelectorAll("[data-pressed]")].map(e => e.id)`);
// The click of a finger that shared the screen comes a task after it lifts.
const settled = (): Promise<unknown> => page.evaluate(`new Promise((done) => setTimeout(done, 100))`);

scene("two fingers on two buttons, lifted in either order, press each once", async () => {
  for (const order of [[0, 1], [1, 0]] as const) {
    await open();
    const fingers = [await on(1, "release"), await on(2, "plain")] as const;
    await touch("Start", fingers[0]);
    await touch("Start", ...fingers);
    assert.deepEqual(await marked(), ["release", "plain"]);
    for (const at of order) await touch("End", fingers[at]);
    await settled();
    assert.deepEqual((await acts()).sort(), ["plain", "release"], `lifted in the order ${order.join()}`);
    assert.deepEqual(await marked(), []);
  }
});

scene("a button is pressed beside a finger that stays, which may hold a button that acted as it was landed on", async () => {
  await open();
  const held = await on(1, "down");
  await touch("Start", held);
  for (const id of ["release", "plain"]) {
    const other = await on(2, id);
    await touch("Start", held, other);
    await touch("End", other);
  }
  await settled();
  assert.deepEqual(await acts(), ["down", "release", "plain"]);
  await touch("End", held);
  await settled();
  assert.deepEqual(await acts(), ["down", "release", "plain"]);
  // The finger that started the recording lifts beside another, over what is now "Stop".
  await open();
  const first = await on(1, "plain");
  const record = await on(2, "turns");
  await touch("Start", first);
  await touch("Start", first, record);
  await touch("End", record);
  await touch("End", first);
  await settled();
  assert.deepEqual(await acts(), ["record", "plain"]);
});

scene("beside another finger, sliding off, a disabled button and a cancel press nothing, and a box is ticked once", async () => {
  await open();
  // A page that can scroll takes a slide for a scroll, which is the next scene's.
  await page.evaluate(`document.body.style.touchAction = "none"`);
  const held = await on(1, "down");
  await touch("Start", held);
  const other = await on(2, "release");
  await touch("Start", held, other);
  await touch("Move", held, [2, 400, 600]);
  await touch("End", [2, 400, 600]);
  for (const id of ["off", "link", "box"]) {
    const finger = await on(2, id);
    await touch("Start", held, finger);
    // A disabled button does not look pressed either.
    assert.ok(!(await marked()).includes("off"));
    await touch("End", finger);
  }
  await settled();
  assert.deepEqual(await acts(), ["down"]);
  assert.equal(await page.evaluate(`document.getElementById("box").checked`), true);
  assert.equal(await page.evaluate(`location.hash`), "");
  await touch("Start", held, await on(2, "plain"));
  await touch("Cancel");
  await settled();
  assert.deepEqual([await acts(), await marked()], [["down"], []]);
});

scene("a scroll that begins on a button presses nothing, also beside another finger", async () => {
  await open();
  const [x, y] = await centre("plain");
  const held: Down = [1, 380, 600];
  await touch("Start", held);
  await touch("Start", held, [2, x, y]);
  for (const up of [40, 80, 120, 160]) await touch("Move", held, [2, x, y - up]);
  await touch("End", [2, x, y - 160]);
  await touch("End", held);
  await page.waitFor(`scrollY > 0`);
  await settled();
  assert.deepEqual([await acts(), await marked()], [[], []]);
});

const openKeys = async (): Promise<void> => {
  await page.navigate(`${address}keys.html`);
  await page.waitFor(`window.said !== undefined`);
};
const stroke = async (key: string): Promise<void> => {
  await page.key("Down", key);
  await page.key("Up", key);
};
const heard = (): Promise<string[]> => page.evaluate(`said.splice(0)`);
const chord = (key: string, mods: string): Promise<unknown> =>
  page.evaluate(`document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: "${key}", ${mods}, bubbles: true, cancelable: true }))`);

scene("a key is heard anywhere, with its instant, also after a finger pressed a button", async () => {
  await openKeys();
  for (const key of [" ", "Enter", "PageDown", "j"]) {
    await stroke(key);
    const late = await page.evaluate<number>(`Math.abs(at - went)`);
    assert.ok(late <= 2, `the key ${JSON.stringify(key)} told an instant ${late} ms from its own`);
    // In a page that nobody touched, no list is nearer than the first one in the document.
    assert.deepEqual(await heard(), [`page ${key}`]);
  }
  await page.click("#other");
  await heard();
  for (const key of [" ", "Enter"]) await stroke(key);
  assert.deepEqual(await heard(), ["page  ", "page Enter"]);
});

scene("the list nearest to the focus is asked first, and a key that no list has is the browser's", async () => {
  await openKeys();
  await page.evaluate(`document.getElementById("inner").focus()`);
  for (const key of ["j", "x", "PageDown", "b", "q"]) await stroke(key);
  assert.deepEqual(await heard(), ["row j", "row x", "page PageDown", "bar b", "page's q"]);
  await page.evaluate(`document.getElementById("low").focus()`);
  await stroke("j");
  assert.deepEqual(await heard(), ["bar j"]);
});

scene("a control reached with the keyboard keeps its Space and Enter, and a slider the keys that move it", async () => {
  await openKeys();
  await stroke("Tab");
  for (const key of [" ", "Enter", "j"]) await stroke(key);
  assert.deepEqual((await heard()).filter((name) => !name.startsWith("page's")), ["click other", "click other", "page j"]);
  await page.evaluate(`document.getElementById("slider").focus()`);
  await stroke("PageDown");
  await stroke("j");
  assert.deepEqual(await heard(), ["page's PageDown", "page j"]);
});

scene("a field keeps what is typed and not a chord with Control, and every other chord is the browser's", async () => {
  await openKeys();
  await page.click("#field");
  for (const key of ["j", " "]) await stroke(key);
  assert.equal(await page.evaluate(`document.getElementById("field").value`), "j ");
  assert.deepEqual(await heard(), ["page's j", "page's  "]);
  await chord("k", "ctrlKey: true");
  assert.deepEqual(await heard(), ["page Ctrl k"]);
  await chord("j", "isComposing: true");
  await page.evaluate(`document.activeElement.blur()`);
  await chord("j", "ctrlKey: true");
  await chord("j", "metaKey: true");
  await chord("j", "altKey: true");
  await chord("k", "ctrlKey: true, shiftKey: true");
  await chord("+", "ctrlKey: true, shiftKey: true");
  await chord("Enter", "shiftKey: true");
  assert.deepEqual(await heard(), ["page's j", "page's j", "page's j", "page's j", "page's k", "page Ctrl +", "page's Enter"]);
  // AltGr, which types a sign, holds Control and Alt on some systems.
  await chord("j", "ctrlKey: true, altKey: true, modifierAltGraph: true");
  assert.deepEqual(await heard(), ["page j"]);
});

scene("a field that takes Escape has it, the page has one that no field took, and a select keeps its own", async () => {
  await openKeys();
  for (const id of ["clears", "pick"]) {
    await page.evaluate(`document.getElementById("${id}").focus()`);
    await stroke("Escape");
    assert.deepEqual(await heard(), ["page's Escape"], id);
  }
  await page.click("#field");
  // Safari's end of a composition, and a key held since before.
  for (const mods of ["keyCode: 229", "repeat: true"]) await chord("Escape", mods);
  assert.deepEqual(await heard(), ["page's Escape", "page's Escape"]);
  await stroke("Escape");
  // The page's own listener hears it on the way up, before the window's lists do.
  assert.deepEqual(await heard(), ["page's Escape", "page Escape"]);
});

scene("on an Apple keyboard Command makes the chords of Control, and one that no list takes is the browser's", async () => {
  await openKeys();
  await page.evaluate(`Object.defineProperty(navigator, "platform", { get: () => "iPhone" })`);
  await page.click("#field");
  await chord("k", "metaKey: true");
  await chord("c", "metaKey: true");
  await chord("k", "metaKey: true, ctrlKey: true");
  assert.deepEqual(await heard(), ["page Ctrl k", "page's c", "page's k"]);
});

scene("a stroke given with no key is heard by who a key would be, past a focused field, and not under a layer", async () => {
  await openKeys();
  await page.click("#field");
  await heard();
  assert.equal(await page.evaluate(`strike("k", true)`), true);
  assert.equal(await page.evaluate(`strike("q", false)`), false);
  assert.deepEqual(await heard(), ["page Ctrl k"]);
  // A sheet whose button shuts it as it is pressed, as a program's does: a listener on the document finds it gone.
  await page.evaluate(`{
    document.body.insertAdjacentHTML("beforeend", '<div data-layer="s" id="sheet"><button id="shut">Shut</button></div>')
    document.getElementById("shut").addEventListener("click", () => document.getElementById("sheet").remove())
    document.addEventListener("click", () => said.push("struck " + strike("k", true)))
  }`);
  assert.equal(await page.evaluate(`strike("k", true)`), false);
  await page.click("#shut");
  assert.deepEqual(await heard(), ["page Ctrl k", "struck true"]);
});

scene("a held key goes on with the list that heard it, and with no other when that one is gone", async () => {
  await openKeys();
  await page.evaluate(`document.getElementById("low").focus()`);
  for (const step of ["Down", "Repeat", "Up"] as const) await page.key(step, "j");
  assert.deepEqual(await heard(), ["bar j", "bar again j"]);
  // As a list that opens a sheet does: another button takes the focus while Space is down.
  await page.click("#other");
  await heard();
  await page.key("Down", " ");
  await page.evaluate(`document.getElementById("low").focus({ focusVisible: true })`);
  for (const step of ["Repeat", "Up"] as const) await page.key(step, " ");
  assert.deepEqual(await heard(), ["page  ", "page again  "], "the button that took the focus is not pressed");
  // With Control let go first, the key that is still down is no letter.
  await page.click("#field");
  await chord("k", "ctrlKey: true");
  await chord("k", "repeat: true");
  await page.key("Up", "k");
  assert.deepEqual((await heard()).filter(name => name !== "click other"), ["page Ctrl k"]);
  await page.evaluate(`document.activeElement.blur()`);
  // The first press opened a sheet, and the page under it is not asked.
  await page.key("Down", "j");
  await page.evaluate(`document.body.insertAdjacentHTML("beforeend", '<div data-layer="s" id="sheet">Sheet</div>')`);
  for (const step of ["Repeat", "Up"] as const) await page.key(step, "j");
  assert.deepEqual(await heard(), ["page j"]);
  await page.evaluate(`document.getElementById("sheet").remove()`);
  // Held since before anything heard it.
  await page.key("Repeat", "j");
  assert.deepEqual(await heard(), ["page's j"]);
});

scene("under a sheet no list is asked, and one on the sheet is", async () => {
  await openKeys();
  await page.evaluate(`document.body.insertAdjacentHTML("beforeend", '<div data-layer="s" id="sheet" data-hears="x"><button id="close">Close</button></div>')`);
  for (const key of ["j", "x"]) await stroke(key);
  assert.deepEqual(await heard(), ["page's j", "page's x"]);
  await page.evaluate(`hears(document.getElementById("sheet"))`);
  for (const key of ["j", "x"]) await stroke(key);
  assert.deepEqual(await heard(), ["page's j", "sheet x"]);
  // A sheet of a tile that is behind is in the document and not shown.
  await page.evaluate(`document.body.insertAdjacentHTML("beforeend", '<div data-layer="behind" hidden></div>')`);
  await stroke("x");
  assert.deepEqual(await heard(), ["sheet x"]);
  // A sheet at the head leaves the bar at the window's foot free.
  await page.evaluate(`(document.getElementById("bar").dataset.foot = "", document.getElementById("sheet").dataset.edge = "head")`);
  for (const key of ["b", "j"]) await stroke(key);
  assert.deepEqual(await heard(), ["bar b", "bar j"]);
});

scene("a list that does not show or is inert is not asked", async () => {
  await openKeys();
  await page.evaluate(`document.getElementById("page").style.visibility = "hidden"`);
  await stroke("j");
  await page.evaluate(`document.getElementById("bar").inert = true`);
  await stroke("j");
  assert.deepEqual(await heard(), ["bar j", "page's j"]);
  // No box of its own, and its children show; then nothing of it shows.
  await page.evaluate(`document.getElementById("page").style = "display: contents"`);
  await stroke("j");
  await page.evaluate(`document.body.style.display = "none"`);
  await stroke("j");
  assert.deepEqual(await heard(), ["page j", "page's j"]);
});

scene("of two tiles, the one whose page is in focus is asked", async () => {
  await openKeys();
  await page.evaluate(`document.body.insertAdjacentHTML("beforeend", '<div class="prosopon-tiled">' +
    ["one", "two"].map(id => '<div class="prosopon-tile"><p id="' + id + '" data-hears="z">' + id + '</p></div>').join("") + '</div>')`);
  await page.evaluate(`["one", "two"].forEach(id => hears(document.getElementById(id)))`);
  // The desktop marks the tile of the page in focus (`tiles.ts`).
  const focus = (id: string): Promise<unknown> =>
    page.evaluate(`["one", "two"].forEach(i => document.getElementById(i).parentElement.toggleAttribute("data-focus", i === "${id}"))`);
  await focus("two");
  await stroke("z");
  // A touch in another tile changes nothing by itself: the desktop says where the focus is.
  await page.click("#one");
  await stroke("z");
  await focus("one");
  await stroke("z");
  assert.deepEqual(await heard(), ["two z", "two z", "one z"]);
  // What stands in no tile is every tile's.
  await page.click("#other");
  for (const key of ["z", "b"]) await stroke(key);
  assert.deepEqual(await heard(), ["click other", "one z", "bar b"]);
});

scene("no ring stands on a button that a mouse gave the focus and that Space would not press", async () => {
  await openKeys();
  const ring = (): Promise<string> => page.evaluate(`getComputedStyle(document.activeElement).outlineStyle`);
  await page.click("#inner");
  for (const key of ["j", " "]) await stroke(key);
  assert.equal(await ring(), "none");
  // Space went to the page's list and not to the button.
  assert.deepEqual(await heard(), ["click inner", "row j", "page  "]);
  await stroke("Tab");
  assert.equal(await ring(), "solid");
  assert.deepEqual(await page.evaluate(`document.querySelectorAll("[data-quiet]").length`), 0);
});

scene("a heading that the page focused keeps no key", async () => {
  await openKeys();
  await stroke("Tab");
  await page.evaluate(`document.body.insertAdjacentHTML("afterbegin", '<h1 tabindex="-1">Takes</h1>')`);
  await page.evaluate(`document.querySelector("h1").focus({ focusVisible: true })`);
  await stroke(" ");
  assert.deepEqual((await heard()).filter((name) => !name.startsWith("page's")), ["page  "]);
});

// A finger's id is only its own, so they are told here by the order in which they were first heard.
const ids: number[] = [];
const openFingers = async (): Promise<void> => {
  await page.navigate(`${address}fingers.html`);
  await page.waitFor(`window.heard !== undefined`);
  ids.length = 0;
};
type Heard = [number, string, string, number, number];
const fingersHeard = async (): Promise<Heard[]> =>
  (await page.evaluate<Heard[]>(`heard.splice(0)`)).map(([id, ...rest]) => {
    if (!ids.includes(id)) ids.push(id);
    return [ids.indexOf(id) + 1, ...rest];
  });

scene("a slider says each number that the finger shows, and the last one again when it lets go", async () => {
  await page.navigate(`${address}painted.html`);
  await page.waitFor(`window.slider !== undefined`);
  await page.evaluate(`slider()`);
  const [x, y, wide] = await page.evaluate<[number, number, number]>(`(({ x, y, width, height }) => [x, y + height / 2, width])(document.querySelector("input").getBoundingClientRect())`);
  const heard = async (): Promise<string[]> => (await page.evaluate<string[]>(`said.splice(0)`)).map(words => words.replace("\0", " "));
  await page.pointer("Down", [x + wide * 0.2, y], "Finger");
  await page.pointer("Move", [x + wide * 0.5, y], "Finger");
  await page.pointer("Move", [x + wide * 1.1, y], "Finger");
  await page.pointer("Up", [x + wide * 1.1, y], "Finger");
  assert.deepEqual(await heard(), ["Moves 5", "Moves 10", "Rests 10"]);
  const at = `document.querySelector("input").value`;
  assert.equal(await page.evaluate(at), "2", "a program that takes no number keeps the knob");
  await page.evaluate(`document.querySelector("input").focus()`);
  await page.press("ArrowLeft");
  assert.deepEqual(await heard(), ["Moves 1", "Rests 1"]);
  // A finger that lands on the line to scroll the page.
  await page.evaluate(`void (document.body.style.height = "3000px")`);
  await page.touch("Start", [[1, x + wide * 0.3, y]]);
  for (let n = 1; n < 8; n++) await page.touch("Move", [[1, x + wide * 0.3, y - 8 * n]]);
  await page.touch("End", []);
  await page.waitFor(`scrollY > 0`);
  assert.equal((await heard()).at(-1) ?? "Rests 2", "Rests 2");
  assert.equal(await page.evaluate(at), "2", "it moved nothing");
});

scene("a region hears each of its fingers, and its end also when it is cancelled, the region leaves or the window loses the focus", async () => {
  await openFingers();
  // `b` stands under `a`, from 150.
  await touch("Start", [1, 20, 30]);
  await touch("Start", [1, 20, 30], [2, 40, 170]);
  await touch("Move", [1, 25, 160], [2, 40, 170]);
  await touch("End", [2, 40, 170]);
  await touch("End", [1, 25, 160]);
  assert.deepEqual(await fingersHeard(), [
    [1, "Landed", "a", 20, 30],
    [2, "Landed", "b", 40, 20],
    [1, "Moved", "a", 25, 160],
    [2, "Lifted", "b", 40, 20],
    [1, "Lifted", "a", 25, 160],
  ]);
  const ended = async (): Promise<unknown> => (await fingersHeard()).map(([id, phase]) => [id, phase]);
  await touch("Start", [3, 20, 30]);
  await touch("Cancel");
  assert.deepEqual(await ended(), [[3, "Landed"], [3, "Lost"]]);
  // The finger rests, on a child of the region, and stays down.
  await touch("Start", [4, 20, 30]);
  await page.evaluate(`window.a = document.getElementById("a"), a.remove()`);
  await page.waitFor(`heard.length === 2`);
  await touch("Move", [4, 60, 60]);
  await touch("End", [4, 60, 60]);
  assert.deepEqual(await ended(), [[4, "Landed"], [4, "Lost"]]);
  await page.evaluate(`document.body.prepend(a)`);
  await touch("Start", [5, 20, 30]);
  await page.evaluate(`document.querySelector("iframe").contentWindow.focus()`);
  await page.waitFor(`heard.length === 2`);
  await touch("End", [5, 20, 30]);
  assert.deepEqual(await ended(), [[5, "Landed"], [5, "Lost"]]);
});

scene("through any run of real touches, each finger that began ends exactly once, and nothing is heard of it after", async () => {
  // A small generator, so that a run that fails can be run again.
  let seed = 7;
  const below = (n: number): number => (seed = (seed * 48271) % 2147483647) % n;
  let next = 0;
  let told = 0;
  for (let run = 0; run < 12; run++) {
    await openFingers();
    const down = new Map<number, [number, number]>();
    const all = (): Down[] => [...down].map(([id, [x, y]]) => [id, x, y]);
    const done: string[] = [];
    for (let step = 0; step < 30; step++) {
      const what = below(8);
      const some = all()[below(down.size || 1)];
      if (what < 3 && down.size < 4) {
        down.set(++next, [10 + below(280), 10 + below(340)]);
        await touch("Start", ...all());
        done.push("start");
      } else if (what === 3 && some) {
        down.set(some[0], [10 + below(280), 10 + below(340)]);
        await touch("Move", ...all());
        done.push("move");
      } else if (what === 4 && some) {
        down.delete(some[0]);
        await touch("End", some);
        done.push("end");
      } else if (what === 5 && down.size > 0) {
        down.clear();
        await touch("Cancel");
        done.push("cancel");
      } else if (what === 6) {
        const id = below(2) === 0 ? "a" : "b";
        await page.evaluate(`window.out ??= new Map(), out.has("${id}") ? (document.body.prepend(out.get("${id}")), out.delete("${id}")) : (out.set("${id}", document.getElementById("${id}")), out.get("${id}").remove())`);
        done.push(`toggle ${id}`);
      } else if (what === 7) {
        await page.evaluate(`document.querySelector("iframe").contentWindow.focus(), window.focus()`);
        done.push("blur");
      }
    }
    if (down.size > 0) await touch("End", ...all());
    const heard = await fingersHeard();
    const of = new Map<number, string>();
    for (const [id, phase] of heard) of.set(id, `${of.get(id) ?? ""}${phase === "Landed" ? "L" : phase === "Moved" ? "M" : "E"}`);
    for (const [id, phases] of of) assert.match(phases, /^LM*E$/, `finger ${id} of run ${run}: ${done.join(", ")}`);
    told += of.size;
  }
  assert.ok(told > 50, `only ${told} fingers landed on a region`);
});

scene("a painted region tells its program of each finger, and of its end when the program takes it off the page", async () => {
  await page.navigate(`${address}painted.html`);
  await page.waitFor(`window.region !== undefined`);
  await page.evaluate(`region()`);
  await touch("Start", [1, 20, 30]);
  await touch("Start", [1, 20, 30], [2, 100, 40]);
  await touch("End", [2, 100, 40]);
  await page.evaluate(`painted.apply(new Uint8Array([OP.Remove, 1]))`);
  await page.waitFor(`said.length === 4`);
  await touch("End", [1, 20, 30]);
  const said = await page.evaluate<string[][]>(`said.map(words => words.split("\\0"))`);
  assert.deepEqual(
    said.map(([, phase, x, y, wide, high]) => [phase, x, y, wide, high]),
    [["Landed", "20", "30", "300", "150"], ["Landed", "100", "40", "300", "150"], ["Lifted", "100", "40", "300", "150"], ["Lost", "20", "30", "300", "150"]],
  );
});

scene("a page that hears keys is opened and closed many times, and what the browser holds does not grow", async () => {
  await page.navigate(`${address}painted.html`);
  await page.waitFor(`window.visit !== undefined`);
  // The first visit adds the listeners that hear every page's keys, which stay.
  await page.evaluate(`visit()`);
  const before = await page.counts();
  await page.evaluate(`for (let i = 0; i < 50; i++) visit()`);
  const after = await page.counts();
  assert.deepEqual({ nodes: after.nodes, listeners: after.listeners }, { nodes: before.nodes, listeners: before.listeners });
});
