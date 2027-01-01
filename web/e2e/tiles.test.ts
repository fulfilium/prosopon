/**
 * The tiles host (`web/src/prosopon/tiles.ts`) in its own example (`web/run.sh tiles`), in a browser: what the host owes a
 * desktop of windows (`docs/windows.md`) that no law of `tileshost` can see, as a person does it.
 *
 * Built by `nix build .#prosopon-tiles` (`serve`), so it needs nix.
 */

import assert from "node:assert/strict";
import { join } from "node:path";
import { SHOTS, suite } from "../harness/harness";
import { serve } from "./apps";
import { stands } from "./stands";

const WIDE: readonly [number, number] = [1280, 800];
const app = await suite("tiles", WIDE);
const BASE = await serve("tiles");

// Every window drawn has its names, and every page its heading. The host writes its own address over the one asked for.
const DRAWN = `location.href.startsWith(${JSON.stringify(BASE)}) && document.querySelector("#view .prosopon-names [aria-current]") !== null &&
  [...document.querySelectorAll("#view > .prosopon-tile")].every((t) => t.querySelector("h1") !== null) && document.querySelector("#view > .prosopon-tile") !== null`;

// A new document on a device that keeps no desktop. It is forgotten while no document runs: one that still runs would
// keep it again.
const open = async (address: string, page = app.page): Promise<void> => {
  await page.navigate("about:blank");
  await page.forget(new URL(BASE).origin);
  await page.navigate(`${BASE}#${encodeURIComponent(address)}`, DRAWN);
  // The bar is drawn after the windows, and they are arranged again for the room it leaves within two frames. A press
  // before that places a window as in the taller room.
  await page.waitFor(`document.querySelector("#bar button, #bar a") !== null`);
  await frame(page);
};

// A todo, the letter it came from, that letter's event, and the talk about the todo.
const [TODO, LETTER, EVENT] = ["Book the ferry to the island", "Winter ferry times", "First ferry"];
const [SECOND, THIRD] = ["Return the borrowed telescope", "Choose a colour for the shed door"];
const TALK = `About: ${TODO}`;
const ASKED = "/secretary/talk/todo-0";
// The field of a talk, and the lines a person wrote there.
const FIELD = ".prosopon-tile textarea";
const LINES = `[...document.querySelectorAll(".prosopon-tile *")].filter((p) => p.childElementCount === 0 && p.textContent.startsWith("You: Line"))`;
const focused = `document.querySelector("#view [aria-current]").textContent`;
// The pages on the screen, in the order of the document.
const shows = (...titles: readonly string[]): Promise<void> =>
  app.page.waitFor(`JSON.stringify([...document.querySelectorAll("#view h1")].map((h) => h.textContent)) === ${JSON.stringify(JSON.stringify(titles))}`);
const press = (words: string): Promise<void> => app.page.clickText("a[href], button", words);
// A press on a button of the line at the bottom, by the name a screen reader says.
const line = (name: string): string => `#bar button[aria-label="${name}"]`;
const act = (name: string): Promise<void> => app.page.click(line(name));
// A press on the row of a list, or on a mention, which begins with `words` and may end in a mark.
const follow = (words: string): Promise<unknown> =>
  app.page.evaluate(`[...document.querySelectorAll(".prosopon-tile a")].find((a) => a.textContent.startsWith(${JSON.stringify(words)})).click(); true`);
// The talk about the first todo, made longer than the window holds by what a person writes in it.
const talk = async (): Promise<void> => {
  await open(ASKED);
  for (let i = 1; i <= 12; i++) {
    await app.page.type(FIELD, `Line ${i}`);
    await press("Send");
    await app.page.waitFor(`${LINES}.length === ${i}`);
  }
};
// × over the window that ends in the page named `name`.
const close = (name: string): Promise<void> => app.page.click(`.prosopon-names button[aria-label="Close ${name}"]`);
const go = (way: "back" | "forward"): Promise<unknown> => app.page.evaluate(`history.${way}(); true`);
const at = (): Promise<string> => app.page.evaluate<string>(`decodeURIComponent(location.hash.slice(1))`);
const entries = (): Promise<number> => app.page.evaluate<number>("history.length");
const rect = (selector: string): Promise<{ left: number; right: number; top: number; bottom: number; width: number; height: number }> =>
  app.page.evaluate(`document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect().toJSON()`);
// The line between the two windows, whose middle is its handle.
const LINE = `.prosopon-tileline[data-stands="Between"]`;
const handle = async (): Promise<[number, number]> => {
  const r = await rect(LINE);
  return [r.left + r.width / 2, r.top + r.height / 2];
};
const widths = (): Promise<number[]> =>
  app.page.evaluate<number[]>(`[...document.querySelectorAll("#view > .prosopon-tile")].map((t) => Math.round(t.getBoundingClientRect().width))`);
// A finger's move reaches the page with the next frame.
const frame = (page = app.page): Promise<unknown> => page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))`);

for (const [size, pages] of [
  [[412, 860], [["Todos"], [TODO], [LETTER], [EVENT]]],
  [[1440, 900], [["Todos"], ["Todos", TODO], [TODO, LETTER], [EVENT, LETTER]]],
] as const) {
  app.scene(`at ${size[0]} px Back and Forward walk the windows as they were opened, × goes back one, and a reload keeps them`, async () => {
    const [list, todo, letter, event] = pages;
    await app.page.viewport(size[0], size[1]);
    await open("/todos/");
    await shows(...list);
    // A link of a page is the desktop's address, which a new tab can read.
    await app.page.waitFor(`document.querySelector('.prosopon-tile a[href="#%2Ftodos%2F0"]') !== null`);
    await follow(TODO);
    await shows(...todo);
    await follow("The mail it came from");
    await shows(...letter);
    const [length, two] = [await entries(), await at()];
    await follow("Where it is in your calendar");
    await shows(...event);
    // × after a mention goes back to the entry before, whose desktop it is: no new entry.
    await close(EVENT);
    await shows(...letter);
    assert.deepEqual([await at(), await entries()], [two, length + 1]);
    await go("back");
    await shows(...todo);
    await go("back");
    await shows(...list);
    await go("forward");
    await shows(...todo);
    await go("forward");
    await shows(...letter);
    // A link to no page, which the letter being read is given here, leaves the windows and the history as they are.
    await app.page.evaluate(`(async () => {
      const a = [...document.querySelectorAll(".prosopon-tile")].find((t) => t.textContent.includes("Dear passengers")).querySelector('a[href^="#%2F"]');
      a.setAttribute("href", "#/nowhere");
      // The host reads the link, which leads nowhere, and it is words from then on.
      await new Promise((done) => requestAnimationFrame(done));
      a.click();
      return true;
    })()`);
    await app.page.reload();
    await app.page.waitFor(DRAWN);
    await shows(...letter);
    assert.deepEqual([await at(), await entries()], [two, length + 1]);
    await app.page.screenshot(join(SHOTS, `tiles-journey-${size[0]}.png`));
    await app.page.viewport(...WIDE);
  });
}

// How many windows the desktop that the device keeps has.
const windows = (): Promise<number> => app.page.evaluate<number>(`JSON.parse(localStorage.getItem("prosopon-tiles")).desktop.left.length + 1`);
// The words of the page headed `title`.
const words = (title: string): Promise<string> =>
  app.page.evaluate<string>(`[...document.querySelectorAll("#view > .prosopon-tile")].find((t) => t.querySelector("h1")?.textContent === ${JSON.stringify(title)}).textContent`);

for (const [width, height] of [[412, 860], [1440, 860]] as const) {
  // What the page shows at each width, of one window at 412 px and of two at 1440 px.
  const seen = (narrow: string, ...wide: readonly string[]): Promise<void> => shows(...(width > 860 ? wide : [narrow]));
  app.scene(`at ${width} px a todo leads to its letter and back, to a talk that changes it, out of its list, and away`, async () => {
    await app.page.viewport(width, height);
    await open("/todos/");
    await follow(TODO);
    await seen(TODO, "Todos", TODO);
    // ↓ turns the thing, adds no entry, and stays under the finger. ‹ shows the list.
    await app.page.waitFor(`document.querySelector('${line("Next")}') !== null`);
    // The middle of the button, which a press that still shrinks it leaves where it is.
    const middle = async (): Promise<readonly number[]> => {
      const r = await rect(line("Next"));
      return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];
    };
    const [under, deep] = [await middle(), await entries()];
    await act("Next");
    await seen(SECOND, "Todos", SECOND);
    await act("Next");
    await seen(THIRD, "Todos", THIRD);
    assert.deepEqual([await middle(), await entries()], [under, deep]);
    await act("Up to Todos");
    // At 412 px the list stands alone, so nothing beside it is there to turn. At 1440 px the thing is still in sight.
    await app.page.waitFor(`(document.querySelector('${line("Next")}') === null) === (innerWidth <= 860)`);
    await follow(TODO);
    await seen(TODO, "Todos", TODO);
    // Home over the windows at 412 px: the page is not in sight, and no key of its acts on it.
    if (width <= 860) {
      await act("Home");
      await app.page.waitFor(`document.querySelector("#bar [data-over]") !== null`);
      await app.page.press("d");
      await frame();
      await app.page.press("Escape");
      await app.page.waitFor(`document.querySelector("#bar [data-over]") === null && document.querySelector('${line("Done")}') !== null`);
    }
    await follow("The mail it came from");
    await seen(LETTER, TODO, LETTER);
    await follow("The todo it became");
    await seen(TODO, TODO, LETTER);
    assert.equal(await windows(), 2, "the todo that was open is gone to, and nothing piles up");
    await act("Ask");
    await seen(TALK, TODO, TALK);
    assert.equal(await windows(), 3, "a window that begins at the talk, without the secretary's list");
    await press("Move it to next week");
    await app.page.waitFor(`document.getElementById("view").textContent.includes("Done. It is on next week now.")`);
    if (width > 860) assert.match(await words(TODO), /Next week/, "the todo in the other window has changed");
    await follow(TODO);
    await seen(TODO, TODO, TALK);
    assert.match(await words(TODO), /Next week/);
    await act("Take out");
    await seen(TODO, "Todos", TODO);
    assert.equal(await windows(), 4, "the list and the todo each have a window");
    await close(TODO);
    await seen("Todos", "Todos", TALK);
    // Home: over the screen at 412 px, where it is an entry of the history, and a column beside the windows at 1440 px.
    const home = async (): Promise<void> => {
      if (width > 860) return;
      await app.page.click(`#bar button[aria-label="Home"]`);
      await app.page.waitFor(`document.querySelector(".prosopon-home-panels").getClientRects().length > 0`);
    };
    const name = (words: string): Promise<unknown> =>
      app.page.evaluate(`[...document.querySelectorAll(".prosopon-home-panels a")].find((a) => a.textContent.startsWith(${JSON.stringify(words)})).click(); true`);
    const marked = (words: string): Promise<boolean> =>
      app.page.evaluate<boolean>(`[...document.querySelectorAll(".prosopon-home-panels a[data-open]")].some((a) => a.textContent.startsWith(${JSON.stringify(words)}))`);
    const length = await entries();
    await home();
    if (width <= 860) assert.equal(await entries(), length + 1);
    await name("Settings");
    await seen("Settings", "Todos", "Settings");
    assert.equal(await app.page.evaluate(`document.querySelector("#bar [data-over]")`), null);
    await go("back");
    await seen("Todos", "Todos", TALK);
    // The letter waits out of sight: it has its dot, and a press brings it.
    await home();
    assert.ok(await marked(LETTER), "a window that waits has its dot");
    await name(LETTER);
    await app.page.waitFor(`[...document.querySelectorAll("#view h1")].some((h) => h.textContent === ${JSON.stringify(LETTER)})`);
    await go("back");
    await seen("Todos", "Todos", TALK);
    await app.page.screenshot(join(SHOTS, `tiles-whole-${width}.png`));
    await app.page.viewport(...WIDE);
  });
}

for (const [width, height] of [[412, 860], [1440, 860]] as const) {
  app.scene(`at ${width} px one application alone has the line and no Home, and its list leads to a todo and back`, async () => {
    await app.page.viewport(width, height);
    await app.page.navigate("about:blank");
    await app.page.forget(new URL(BASE).origin);
    await app.page.navigate(`${BASE}alone.html`, DRAWN);
    await shows("Todos");
    assert.equal(await app.page.evaluate(`document.querySelector("#view .prosopon-names").textContent`), "Todos");
    // The line is there, with nothing to go up to and no Home.
    await app.page.waitFor(`document.querySelector("#bar .prosopon-bottom") !== null`);
    assert.equal(await app.page.evaluate(`document.querySelector("#bar button")`), null);
    const length = await entries();
    await app.page.press("ArrowLeft");
    await frame();
    assert.equal(await entries(), length, "nothing is above, so the key does nothing");
    await follow(TODO);
    await shows(...(width > 860 ? ["Todos", TODO] : [TODO]));
    await app.page.waitFor(`document.querySelector('${line("Up to Todos")}') !== null`);
    await go("back");
    await shows("Todos");
    await app.page.viewport(...WIDE);
  });
}

app.scene("a page out of view is not told, and reads what has changed when it comes back", async () => {
  await app.page.viewport(412, 860);
  await open("/todos/");
  await app.page.evaluate(`window.list = document.querySelector("#view > .prosopon-tile"); window.said = window.list.textContent; true`);
  await follow(TODO);
  await shows(TODO);
  await act("Done");
  await app.page.waitFor(`document.querySelector('${line("Done")}') === null`);
  // A page is told in a task of its own, after the press.
  await app.page.evaluate(`new Promise((done) => setTimeout(() => done(true), 200))`);
  assert.equal(await app.page.evaluate("window.list.textContent === window.said"), true, "the list, out of view, was written again");
  await go("back");
  await shows("Todos");
  await app.page.waitFor(`window.list.isConnected && window.list.textContent !== window.said`);
  await app.page.viewport(...WIDE);
});

app.scene("a name that has changed is written over its window, which keeps the keyboard", async () => {
  await open("/todos/0");
  const name = `.prosopon-names [aria-current]`;
  await app.page.waitFor(`document.querySelector(${JSON.stringify(name)}) !== null`);
  await app.page.evaluate(`window.stayed = true; document.querySelector(${JSON.stringify(name)}).focus(); globalThis.renamed = { "/todos/0": "Ferry booked" }; true`);
  await app.page.press("d");
  await app.page.waitFor(`document.querySelector(${JSON.stringify(name)}).textContent === "Ferry booked"`);
  assert.equal(await app.page.evaluate(`window.stayed === true && document.activeElement === document.querySelector(${JSON.stringify(name)})`), true);
});

app.scene("a window that stays where it is is the same element and is not written to", async () => {
  await app.page.viewport(1440, 900);
  await open("/todos/0");
  await follow("The mail it came from");
  await shows(TODO, LETTER);
  await app.page.evaluate(`(() => {
    const letter = [...document.querySelectorAll("#view > .prosopon-tile")].find((t) => t.textContent.includes("Dear passengers"));
    window.__letter = letter;
    window.__writes = 0;
    new MutationObserver((rs) => rs.forEach((r) => void (r.target === letter && window.__writes++)))
      .observe(document.getElementById("view"), { attributes: true, attributeFilter: ["style"], subtree: true });
    return true;
  })()`);
  // The event takes the place of the todo, and the letter, which was being read, stays.
  await follow("Where it is in your calendar");
  await shows(EVENT, LETTER);
  assert.equal(await app.page.evaluate(`window.__letter.isConnected`), true);
  assert.equal(await app.page.evaluate<number>("window.__writes"), 0, "no style of the letter's tile was written");
  await app.page.viewport(...WIDE);
});

app.scene("a talk that is covered keeps the words typed in it and the line read", async () => {
  await app.page.viewport(412, 860);
  await talk();
  await app.page.type(FIELD, "Ada was here");
  await app.page.evaluate(`document.querySelector(".prosopon-tile").scrollTop = 200; true`);
  const line = `${LINES}[4].getBoundingClientRect().top`;
  const read = await app.page.evaluate<number>(line);
  await mention();
  await shows(TODO);
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll("${FIELD}").length`), 0, "the covered talk is out of the document");
  await close(TODO);
  await shows(TALK);
  assert.equal(await typed(), "Ada was here");
  assert.ok(Math.abs((await app.page.evaluate<number>(line)) - read) < 1, "the line read is where it was");
  await app.page.viewport(...WIDE);
});

app.scene("words typed and not sent are there after their page is let go, and after a reload", async () => {
  await app.page.viewport(412, 860);
  await open(ASKED);
  await app.page.type(FIELD, "Ada was here");
  await app.page.evaluate(`window.__talk = document.querySelector("#view > .prosopon-tile"); true`);
  // Another page of its application takes the talk's place in the window, and the talk is let go.
  await app.page.evaluate(`location.hash = "/secretary/talk/mail-1"; true`);
  await shows("About: The telescope");
  await app.page.evaluate(`location.hash = ${JSON.stringify(encodeURIComponent(ASKED))}; true`);
  await shows(TALK);
  assert.equal(await app.page.evaluate(`window.__talk.isConnected`), false, "the page was let go and mounted again");
  await app.page.waitFor(`document.querySelector("${FIELD}").value === "Ada was here"`);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector("${FIELD}")?.value === "Ada was here"`);
  await app.page.viewport(...WIDE);
});

for (const by of ["Mouse", "Finger"] as const) {
  app.scene(`a line follows the ${by === "Mouse" ? "mouse" : "finger"}, stays where it is let go, and Escape puts it back`, async () => {
    await app.page.viewport(1440, 900);
    await open("/todos/0");
    await shows("Todos", TODO);
    await app.page.touchscreen(by === "Finger");
    try {
      await stands();
      const [x, y] = await handle();
      // A finger takes the line at its padding, which shows nothing.
      const off = by === "Finger" ? 18 : 0;
      const [before, length] = [await widths(), await entries()];
      const [list = 0, page = 0] = before;
      const reads = async (expected: readonly number[], when: string): Promise<void> => {
        await frame();
        assert.deepEqual(await widths(), expected, when);
      };
      await app.page.pointer("Down", [x + off, y], by);
      for (const part of [0.5, 1]) await app.page.pointer("Move", [x + off + 90 * part, y], by);
      await reads([list + 90, page - 90], `while the ${by} holds the line`);
      await app.page.press("Escape");
      await reads(before, "Escape puts the line back");
      await app.page.pointer("Up", [x + off + 90, y], by);
      await reads(before, "and letting go then keeps nothing");
      await app.page.drag([0, 0.5, 1].map((part) => [x + off + 90 * part, y] as const), by);
      await reads([list + 90, page - 90], `after the ${by} let the line go`);
      assert.equal(await entries(), length, "a line makes no new entry");
    } finally {
      await app.page.touchscreen(false);
    }
    await app.page.viewport(...WIDE);
  });
}

app.scene("the keys of a line take it to its ends, the line read stays, and Back keeps where the line is", async () => {
  await app.page.viewport(1440, 900);
  await talk();
  const now = (name: string): Promise<number> => app.page.evaluate<number>(`Number(document.querySelector(${JSON.stringify(LINE)}).getAttribute("aria-value${name}"))`);
  await app.page.evaluate(`document.querySelector(${JSON.stringify(LINE)}).focus(); true`);
  await app.page.press("Home");
  await app.page.waitFor(`document.querySelector(${JSON.stringify(LINE)}).getAttribute("aria-valuenow") === document.querySelector(${JSON.stringify(LINE)}).getAttribute("aria-valuemin")`);
  const least = await now("now");
  await app.page.press("ArrowRight");
  assert.ok((await now("now")) > least, "the arrow takes the line on");
  // The talk is widest here. With the line at its far end the talk is narrow, its words wrap anew, and the line that
  // was at the top still is.
  const page = `[...document.querySelectorAll("#view > .prosopon-tile")].find((t) => t.querySelector("textarea") !== null)`;
  const read = `(() => { const t = ${page}; return ${LINES}.find((p) => p.getBoundingClientRect().bottom > t.getBoundingClientRect().top + 1).textContent; })()`;
  await app.page.evaluate(`(() => { const t = ${page}; t.scrollTop += ${LINES}[4].getBoundingClientRect().top - t.getBoundingClientRect().top + 3; return true; })()`);
  const top = await app.page.evaluate<string>(read);
  await app.page.press("End");
  assert.equal(await now("now"), await now("max"), "End takes the line to its far end");
  assert.equal(await app.page.evaluate<string>(read), top, "with the line at its end");
  const set = await now("now");
  await mention();
  await shows(TODO, TALK);
  await go("back");
  await shows("Todos", TALK);
  assert.equal(await now("now"), set, "the line is where it was put");
  await app.page.viewport(...WIDE);
});


const typed = (): Promise<string> => app.page.evaluate<string>(`document.querySelector("${FIELD}").value`);
// The mention of the todo in its talk is followed where it stands, as a driven click would first scroll it into view.
const mention = (): Promise<unknown> =>
  app.page.evaluate(`[...document.querySelectorAll(".prosopon-tile a")].find((a) => a.textContent.startsWith(${JSON.stringify(TODO)}) && a.closest(".prosopon-tile").querySelector("textarea") !== null).click(); true`);
// The bar offers a todo's buttons once the desktop with that todo in focus is kept, which a reload at a bare address needs.
const keptOnTodo = (): Promise<void> => app.page.waitFor(`document.querySelector('${line("Done")}') !== null`);
// The pages whose code the example is not to get, as with no connection.
const unreachable = (...pages: readonly string[]): Promise<unknown> => app.page.evaluate(`globalThis.unreachable = ${JSON.stringify(pages)}; true`);
const UNLOADED = "This page could not be loaded.";

for (const [width, height] of [[412, 860], [1440, 900]] as const) {
  app.scene(`at ${width} px a page that cannot load says so in its own window, and the same press loads it later`, async () => {
    await app.page.viewport(width, height);
    await open(ASKED);
    await app.page.type(FIELD, "Ada was here");
    await unreachable("/todos/0");
    await mention();
    await app.page.waitFor(`document.querySelector(".prosopon-tile .unloaded")?.textContent.includes(${JSON.stringify(UNLOADED)})`);
    assert.equal(await app.page.evaluate(focused), TODO);
    await app.page.screenshot(join(SHOTS, `tiles-unloaded-${width}.png`));
    if (width > 860) {
      // Beside the talk, the same link is pressed again with the message up: it changes no window, and loads again.
      assert.equal(await typed(), "Ada was here");
      await unreachable();
      await mention();
    } else {
      await close(TODO);
      await shows(TALK);
      assert.equal(await typed(), "Ada was here");
      await unreachable();
      await mention();
    }
    await shows(...(width > 860 ? [TODO, TALK] : [TODO]));
    await app.page.screenshot(join(SHOTS, `tiles-loaded-${width}.png`));
    await app.page.viewport(...WIDE);
  });
}

app.scene("a page that failed to load is loaded again by Forward, and by the link in its message", async () => {
  await app.page.viewport(412, 860);
  await open(ASKED);
  await app.page.type(FIELD, "Ada was here");
  await unreachable("/todos/0");
  await mention();
  // The message's heading is the page's name, so the unloaded page and the loaded one are told apart by its words.
  await app.page.waitFor(`document.querySelector(".prosopon-tile .unloaded") !== null`);
  await go("back");
  await shows(TALK);
  assert.equal(await typed(), "Ada was here");
  await go("forward");
  await app.page.waitFor(`document.querySelector(".prosopon-tile .unloaded") !== null`);
  await unreachable();
  await press("Try again");
  await app.page.waitFor(`document.querySelector(".prosopon-tile .unloaded") === null`);
  await shows(TODO);
  await app.page.viewport(...WIDE);
});

app.scene("a bar pulled down after a reload shows the page behind it while it is held, and Escape hides it again", async () => {
  await app.page.viewport(412, 860);
  await open(ASKED);
  await mention();
  await shows(TODO);
  await keptOnTodo();
  await app.page.navigate("about:blank");
  await app.page.navigate(`${BASE}#${encodeURIComponent("/todos/0")}`, DRAWN);
  await shows(TODO);
  await stands();
  const bar = await rect(".prosopon-tileline");
  const [x, y] = [bar.left + bar.width / 2, bar.top + bar.height / 2];
  await app.page.pointer("Down", [x, y], "Mouse");
  for (const part of [0.2, 0.5]) await app.page.pointer("Move", [x, y + 760 * part], "Mouse");
  await shows("Todos", TODO);
  await app.page.screenshot(join(SHOTS, "tiles-held-412.png"));
  const running = (): Promise<string | undefined> => app.page.evaluate<string | undefined>(`document.getElementById("view").dataset.running`);
  const held = await running();
  await app.page.press("Escape");
  await app.page.pointer("Up", [x, y + 380], "Mouse");
  await shows(TODO);
  // The list is kept, hidden, as a page that had been on the screen is.
  assert.deepEqual([held, await running()], ["2", "2"]);
  await app.page.viewport(...WIDE);
});

app.scene("a finger's tap on a grey bar presses nothing that comes under it", async () => {
  await app.page.viewport(412, 860);
  await open("/todos/0");
  await follow("The mail it came from");
  await shows(LETTER);
  await app.page.touchscreen(true);
  try {
    await stands();
    const bar = await rect(".prosopon-tileline");
    const on: [number, number] = [bar.left + bar.width / 2, bar.top + bar.height / 2];
    await app.page.pointer("Down", on, "Finger");
    await app.page.pointer("Up", on, "Finger");
    await shows(TODO, LETTER);
    // The click of a tap comes after it, so the page is left a moment to hear one.
    await app.page.evaluate(`new Promise((done) => setTimeout(() => done(true), 300))`);
    assert.equal(await app.page.evaluate(focused), LETTER, "the focus stays with the letter");
  } finally {
    await app.page.touchscreen(false);
  }
  await app.page.viewport(...WIDE);
});

app.scene("a finger takes × up to its edge, though a line stands beside it", async () => {
  await app.page.viewport(1440, 900);
  await open("/todos/0");
  await follow("The mail it came from");
  await shows(TODO, LETTER);
  await app.page.touchscreen(true);
  try {
    assert.equal(await app.page.evaluate(`(() => {
      const x = document.querySelector('.prosopon-names button[aria-label="Close ${TODO}"]');
      const r = x.getBoundingClientRect();
      return document.elementFromPoint(r.right - 2, r.top + r.height / 2) === x;
    })()`), true);
  } finally {
    await app.page.touchscreen(false);
  }
  await app.page.viewport(...WIDE);
});

app.scene("a line dragged over a page until it is out of sight, then left with Escape, leaves the line read", async () => {
  await app.page.viewport(1440, 900);
  await talk();
  await mention();
  await shows(TODO, TALK);
  const page = `[...document.querySelectorAll("#view > .prosopon-tile")].find((t) => t.querySelector("textarea") !== null)`;
  const read = `${LINES}.find((p) => p.getBoundingClientRect().bottom > ${page}.getBoundingClientRect().top + 40).textContent`;
  await app.page.evaluate(`${page}.scrollTop = 300; true`);
  const top = await app.page.evaluate<string>(read);
  await stands();
  const bar = await rect(".prosopon-tileline");
  const [x, y] = [bar.left + bar.width / 2, bar.top + bar.height / 2];
  await app.page.pointer("Down", [x, y], "Mouse");
  // Step by step, as a hand goes, so the talk is drawn at each width before it is out of sight.
  for (let step = 1; step <= 12; step++) {
    await app.page.pointer("Move", [x + ((1430 - x) * step) / 12, y], "Mouse");
    await frame();
  }
  await shows(TODO);
  await app.page.press("Escape");
  await app.page.pointer("Up", [1430, y], "Mouse");
  await shows(TODO, TALK);
  assert.equal(await app.page.evaluate<string>(read), top);
  await app.page.viewport(...WIDE);
});

app.scene("a line that leaves the page while it is held takes its Escape with it", async () => {
  await open("/todos/");
  await shows("Todos");
  await follow(TODO);
  await shows("Todos", TODO);
  await stands();
  const bar = await rect(".prosopon-tileline");
  const [x, y] = [bar.left + bar.width / 2, bar.top + bar.height / 2];
  await app.page.pointer("Down", [x, y], "Mouse");
  await app.page.pointer("Move", [x + 40, y], "Mouse");
  await go("back");
  await shows("Todos");
  await app.page.pointer("Up", [x + 40, y], "Mouse");
  await app.page.evaluate(`document.addEventListener("keydown", (k) => { window.__heard = k.key }, { once: true }); true`);
  await app.page.press("Escape");
  assert.equal(await app.page.evaluate(`window.__heard ?? null`), "Escape", "the page hears the next Escape");
});

// Law 1 on the page: no two things of different layers overlap, but a sheet over what it covers.
const covering = `(() => {
  const covered = (a, b) => a === "sheet" && ["bar", "dock", "line"].includes(b);
  const things = [...document.querySelectorAll("[data-foot]")].filter((e) => e.offsetHeight > 0);
  return things.flatMap((a, i) => things.slice(i + 1).filter((b) => {
    const [x, y] = [a.dataset.foot, b.dataset.foot];
    const [p, q] = [a.getBoundingClientRect(), b.getBoundingClientRect()];
    return x !== y && !covered(x, y) && !covered(y, x) && p.top < q.bottom - 0.5 && q.top < p.bottom - 0.5 && p.left < q.right - 0.5 && q.left < p.right - 0.5;
  }).map((b) => a.dataset.foot + " over " + b.dataset.foot));
})()`;

// The field of a talk and what stands under it, at the foot of its window.
const FOOT = ".prosopon-tile .prosopon-write-foot";

for (const size of [[390, 844], [360, 780], [1440, 900]] as const) {
  app.scene(`at ${size[0]} px nothing at the foot covers what it stands on`, async () => {
    await app.page.viewport(size[0], size[1]);
    await talk();
    await app.page.evaluate(`dispatchEvent(new Event("online")); true`);
    await app.page.waitFor(`!document.querySelector(".prosopon-toast").hidden && ${covering}.length === 0`);
    await app.page.waitFor(`document.getAnimations().length === 0`);
    // The notice is up, and the field takes the press over it and over the window's bar.
    assert.equal(await app.page.evaluate(`(() => {
      const b = document.querySelector("${FIELD}").getBoundingClientRect();
      return document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2) === document.querySelector("${FIELD}") && b.bottom <= document.getElementById("bar").getBoundingClientRect().top + 0.5;
    })()`), true);
    await app.page.screenshot(join(SHOTS, `tiles-foot-${size[0]}.png`));
    // The page's last words scroll clear of the foot.
    const scroller = `(document.querySelector(".prosopon-tiled > .prosopon-tile:has(textarea)") ?? document.documentElement)`;
    assert.equal(await app.page.evaluate(`${scroller}.scrollHeight > ${scroller}.clientHeight`), true, "the talk is longer than what holds it");
    await app.page.evaluate(`(() => { const s = ${scroller}; s.scrollTop = s.scrollHeight; return true; })()`);
    await app.page.waitFor(`${LINES}.at(-1).getBoundingClientRect().bottom <= document.querySelector("${FOOT}").getBoundingClientRect().top + 0.5`);
    await app.page.viewport(...WIDE);
  });
}

app.scene("on a tiled page a notice stands in the tile it answers, and one that answers none covers no field", async () => {
  await app.page.viewport(1440, 900);
  await open(ASKED);
  // A device that is full: what is typed cannot be kept, which the talk says.
  await app.page.evaluate(`IDBObjectStore.prototype.put = () => { throw new DOMException("full", "QuotaExceededError") }; true`);
  await app.page.type(FIELD, "Ada was here");
  await app.page.waitFor(`(() => {
    const n = [...document.querySelectorAll(".prosopon-toast")].find((e) => e.textContent.startsWith("Not kept"));
    if (n === undefined) return false;
    const [at, t, f] = [n, document.querySelector(".prosopon-tiled > .prosopon-tile:has(textarea)"), document.querySelector("${FOOT}")].map((e) => e.getBoundingClientRect());
    return at.height > 0 && at.left >= t.left - 0.5 && at.right <= t.right + 0.5 && at.bottom <= f.top + 0.5;
  })() && ${covering}.length === 0`);
  await app.page.screenshot(join(SHOTS, "tiles-notice-answered.png"));
  // The refusal ends, and then news arrives that answers no act.
  await app.page.waitFor(`[...document.querySelectorAll(".prosopon-toast")].every((e) => e.hidden || e.getBoundingClientRect().height === 0)`, { timeout: 20_000 });
  await app.page.evaluate(`dispatchEvent(new Event("online")); true`);
  await app.page.waitFor(`[...document.querySelectorAll(".prosopon-toast")].some((e) => !e.hidden && e.textContent === "Back online.") && ${covering}.length === 0`);
  const notice = await app.page.evaluate<{ left: number; right: number; bottom: number }>(
    `[...document.querySelectorAll(".prosopon-toast")].find((e) => !e.hidden && e.textContent === "Back online.").getBoundingClientRect().toJSON()`,
  );
  const foot = await rect(FOOT);
  assert.ok(Math.abs((notice.left + notice.right) / 2 - 720) < 1, "it stands in the middle of the window, held to no tile");
  assert.ok(notice.bottom <= foot.top + 0.5, `the notice ends at ${notice.bottom}, over the field's foot at ${foot.top}`);
  await app.page.screenshot(join(SHOTS, "tiles-notice-window.png"));
  await app.page.viewport(...WIDE);
});

// The arrow up: its name goes on with why it is pale.
const ARROW_UP = `#bar button[aria-label^="Previous"]`;
// What a button of the line, or a part of it, shows outside the button's row, which clips it, or outside the window.
const CUT = `(() => {
  const row = document.querySelector("#bar .prosopon-bottom-row");
  const held = row.getBoundingClientRect();
  return [...row.querySelectorAll(":scope > .prosopon-button")].flatMap((button) =>
    [button, ...button.querySelectorAll("*")].filter((part) => {
      const b = part.getBoundingClientRect();
      return b.height > 0 && (b.top < held.top - 0.5 || b.bottom > held.bottom + 0.5 || held.bottom > innerHeight + 0.5 || b.left < held.left - 0.5 || b.right > held.right + 0.5);
    }).map((part) => button.textContent + " cuts " + part.textContent));
})()`;
// The height of the row, and whether a key is named.
const STANDS = `(() => {
  const row = document.querySelector("#bar .prosopon-bottom-row");
  return { tall: row.getBoundingClientRect().height, keyed: getComputedStyle(row.querySelector(".prosopon-key")).display !== "none" };
})()`;
// The height of the row, and where each window begins and ends.
const EDGES = `[document.querySelector("#bar .prosopon-bottom-row").getBoundingClientRect().height,
  ...[...document.querySelectorAll("#view > .prosopon-tile")].map((t) => [t.getBoundingClientRect().top, t.getBoundingClientRect().bottom])]`;

// A computer with a mouse, where the line names its keys. The browser of the other scenes says it has no pointer.
const mouse = await suite("tiles-mouse", WIDE, ["--blink-settings=primaryHoverType=2,availableHoverTypes=2,primaryPointerType=4,availablePointerTypes=4"]);

for (const [width, height] of [[360, 515], [412, 860], [1440, 900]] as const) {
  app.scene(`at ${width} px nothing in the line at the bottom is cut, with a mouse and on a touch screen, and it keeps one height`, async () => {
    for (const touch of [false, true]) {
      const page = touch ? app.page : mouse.page;
      const kind = touch ? "touch" : "mouse";
      await page.viewport(width, height);
      await page.touchscreen(touch);
      try {
        // The first of the todos, so the arrow up says why it is pale.
        await open("/todos/0", page);
        await page.waitFor(`document.querySelector('${ARROW_UP}')?.textContent.includes("First")`);
        assert.deepEqual(await page.evaluate(CUT), [], kind);
        const before = await page.evaluate<{ tall: number; keyed: boolean }>(STANDS);
        // Where the line is narrow it names no key, also with a mouse.
        assert.equal(before.keyed, !touch && width > 900, kind);
        await page.screenshot(join(SHOTS, `tiles-line-${width}-${kind}.png`));
        // The second has no reason under its arrows.
        await page.click(line("Next"));
        await page.waitFor(`!document.querySelector('${ARROW_UP}')?.textContent.includes("First")`);
        assert.deepEqual([await page.evaluate(CUT), await page.evaluate(`${STANDS}.tall`)], [[], before.tall], kind);

        // Two windows, one above the other where the screen is narrow. The letter's page offers fewer actions than
        // the todo's, and Home over the windows offers none.
        await page.viewport(width, width > 900 ? height : 1400);
        await open("/todos/0", page);
        await page.evaluate(`[...document.querySelectorAll(".prosopon-tile a")].find((a) => a.textContent.startsWith("The mail it came from")).click(); true`);
        await page.waitFor(`document.querySelector('${line("Done")}') === null && document.querySelectorAll("#view > .prosopon-tile").length === 2`);
        await page.still();
        await frame(page);
        const edges = await page.evaluate<unknown[]>(EDGES);
        await page.click("#view > .prosopon-tile h1");
        await page.waitFor(`document.querySelector('${line("Done")}') !== null`);
        await page.still();
        await frame(page);
        assert.deepEqual(await page.evaluate(EDGES), edges, kind);
        if (width < 900) {
          await page.click(`#bar button[aria-label="Home"]`);
          await page.waitFor(`document.querySelector("#bar [data-over]") !== null`);
          assert.equal(await page.evaluate(`${STANDS.replace('row.querySelector(".prosopon-key")', "row")}.tall`), before.tall, kind);
        }
      } finally {
        await page.touchscreen(false);
      }
    }
    await app.page.viewport(...WIDE);
  });
}

// A button that a scene puts at the head of the page `from`, which leads to `to` at its click, by the same `lead` as a page's `Place.go`.
const leadingButton = (from: string, title: string, to: string): Promise<unknown> =>
  app.page.evaluate(`(() => {
    const tile = [...document.querySelectorAll("#view > .prosopon-tile")].find((t) => t.querySelector("h1").textContent === ${JSON.stringify(title)});
    const button = Object.assign(document.createElement("button"), { className: "leads", textContent: "Reply" });
    button.addEventListener("click", () => desk.host.press({ type: "Go", from: ${JSON.stringify(from)}, to: ${JSON.stringify(to)} }));
    tile.prepend(button);
    return true;
  })()`);
const pressLeading = async (): Promise<void> => {
  await app.page.click("button.leads");
  await app.page.evaluate(`document.querySelector("button.leads")?.remove(); true`);
};
// The focus as it is a moment later, when all that the press set going has run.
const focusedAfter = async (): Promise<string> => (await frame(), app.page.evaluate<string>(focused));

for (const [width, height] of [[412, 860], [1440, 900]] as const) {
  app.scene(`at ${width} px the window that a button leads to keeps the focus`, async () => {
    await app.page.viewport(width, height);
    await open("/todos/0");
    const mail = await app.page.evaluate<string>(
      `decodeURIComponent([...document.querySelectorAll(".prosopon-tile a")].find((a) => a.textContent.startsWith("The mail it came from")).hash.slice(1))`,
    );
    await leadingButton("/todos/0", TODO, ASKED);
    await pressLeading();
    await shows(...(width > 860 ? [TODO, TALK] : [TALK]));
    assert.equal(await focusedAfter(), TALK);
    await app.page.screenshot(join(SHOTS, `tiles-leads-${width}.png`));
    // Beside the talk the todo is on the screen without the focus.
    if (width > 860) {
      await leadingButton("/todos/0", TODO, mail);
      await pressLeading();
      await shows(TODO, LETTER);
      assert.equal(await focusedAfter(), LETTER);
      await app.page.screenshot(join(SHOTS, "tiles-leads-unfocused-1440.png"));
    }
    await app.page.viewport(...WIDE);
  });
}

// Last, since Chromium counts no more than 50 entries of history, which the journeys above count.
// Whether the key `w` of a talk was heard: its field has the keyboard.
const writing = (): Promise<boolean> => app.page.evaluate<boolean>(`document.activeElement instanceof HTMLTextAreaElement`);
const leftOff = (): Promise<unknown> => app.page.evaluate(`document.activeElement.blur(); true`);

app.scene("a key is heard by the page in focus, which a press or Tab gives, also after a reload", async () => {
  await app.page.viewport(1440, 900);
  await open(ASKED);
  await mention();
  await shows(TODO, TALK);
  await keptOnTodo();
  await app.page.navigate("about:blank");
  await app.page.navigate(`${BASE}#${encodeURIComponent("/todos/0")}`, DRAWN);
  await shows(TODO, TALK);
  assert.equal(await app.page.evaluate(focused), TODO);
  // The todo is in focus, and it has no such key.
  await app.page.press("w");
  await frame();
  assert.equal(await writing(), false);
  await app.page.clickText("*", "Secretary: I have read this. What would you like to do?");
  await app.page.press("w");
  await app.page.waitFor(`document.activeElement instanceof HTMLTextAreaElement`);
  assert.equal(await typed(), "", "the key that begins the words is not one of them");
  await app.page.screenshot(join(SHOTS, "tiles-keys-1440.png"));
  await leftOff();
  // Back to the todo, and Tab walks on into the talk, which is then in focus.
  await app.page.clickText("p, span, div", "Friday");
  await app.page.waitFor(`${focused} === ${JSON.stringify(TODO)}`);
  for (let i = 0; i < 60 && !(await app.page.evaluate<boolean>(`document.activeElement.closest(".prosopon-tile")?.querySelector("textarea") != null`)); i += 1)
    await app.page.press("Tab", { shift: true });
  await app.page.waitFor(`${focused} === ${JSON.stringify(TALK)}`);
  if (await writing()) await leftOff();
  await app.page.press("w");
  await app.page.waitFor(`document.activeElement instanceof HTMLTextAreaElement`);
  await app.page.viewport(...WIDE);
});

// The shape of an application whose strip is the bar of `Topline::over`, as `components::topline` draws it, with its
// windows in the shell under it. The tiles example draws no bar, so the scene puts one over its windows.
const topped = (): Promise<unknown> =>
  app.page.evaluate(`(() => {
    const style = document.createElement("style");
    style.textContent = ".prosopon-topped:has(> .prosopon-tiled) { flex: 1 1 0; min-height: 0 } .prosopon-topped:has(> .prosopon-tiled) > #view { flex: 1 1 0; min-height: 0 } .prosopon-topped > #view { max-width: none; padding: 0 }";
    const view = document.getElementById("view");
    const top = document.createElement("div");
    top.className = "prosopon-topped";
    top.innerHTML = '<div class="prosopon-topline" data-head=""><div class="prosopon-topline-line">Ada</div><div class="prosopon-topline-says" data-head="" role="status"></div></div>';
    document.head.append(style);
    view.before(top);
    top.append(view);
    view.classList.add("prosopon-shell");
    dispatchEvent(new Event("resize"));
    return true;
  })()`);
// The sentence that hangs under the bar, or none.
const say = (words: string | null): Promise<unknown> =>
  app.page.evaluate(`(() => {
    document.querySelector(".prosopon-topline-says").innerHTML = ${JSON.stringify(words === null ? "" : `<button class="prosopon-fold prosopon-tap"><span class="prosopon-topline-words">${words}</span></button>`)};
    return true;
  })()`);
// Where the names over each window begin, and how far the document is scrolled, once the page has been read again.
const heads = async (): Promise<number[]> => {
  await frame();
  return app.page.evaluate<number[]>(`[...document.querySelectorAll("#view .prosopon-names")].map((n) => Math.round(n.getBoundingClientRect().top))`);
};
// Where the heading and the first words of the page headed `title` stand, which is what is read.
const headingAt = async (title: string): Promise<number> => {
  await frame();
  return app.page.evaluate<number>(`Math.round([...document.querySelectorAll("#view h1")].find((h) => h.textContent === ${JSON.stringify(title)}).getBoundingClientRect().top)`);
};
const SENTENCE = "Not sent: the letter to Ada is kept on this device.";

// A phone holds two windows at once by its grey bar, pulled down to the middle and let go.
const two = async (): Promise<void> => {
  const bar = await rect(".prosopon-tileline");
  const [x, y] = [bar.left + bar.width / 2, bar.top + bar.height / 2];
  await app.page.pointer("Down", [x, y], "Mouse");
  for (const part of [0.2, 0.4]) await app.page.pointer("Move", [x, y + 844 * part], "Mouse");
  await app.page.pointer("Up", [x, y + 844 * 0.4], "Mouse");
  await app.page.waitFor(`document.querySelectorAll("#view > .prosopon-tile").length === 2`);
  await frame();
};

app.scene("at 390 px a sentence that comes and goes over two windows moves none of them and leaves no band", async () => {
  await app.page.viewport(390, 844);
  await open("/todos/");
  await shows("Todos");
  await follow(TODO);
  await shows(TODO);
  await follow("The mail it came from");
  await shows(LETTER);
  await two();
  await topped();
  const before = await heads();
  assert.equal(before.length, 2, "each window has its names");
  await app.page.screenshot(join(SHOTS, "tiles-sentence-before.png"));
  await say(SENTENCE);
  assert.deepEqual(await heads(), before, "while it hangs");
  assert.equal(await app.page.evaluate(`(() => {
    const r = document.querySelector(".prosopon-names button").getBoundingClientRect();
    return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2).closest(".prosopon-topline-says") !== null;
  })()`), true, "the sentence covers the window's ×, and takes the press there");
  await app.page.screenshot(join(SHOTS, "tiles-sentence-hangs.png"));
  await say(null);
  assert.deepEqual(await heads(), before, "after it went");
  await app.page.screenshot(join(SHOTS, "tiles-sentence-after.png"));
  await app.page.viewport(...WIDE);
});

// Whether the document scrolls (one page, and none waiting) or each window does.
const tiledIs = (tiled: boolean): Promise<void> => app.page.waitFor(`document.getElementById("view").classList.contains("prosopon-tiled") === ${tiled}`);

app.scene("at 390 px a sentence that hangs while the document begins to scroll, or stops, moves no line and leaves no band", async () => {
  await app.page.viewport(390, 844);
  // Where the headings and names stand after each step, the same walk with the sentence and without.
  const walk = async (words: string | null): Promise<number[][]> => {
    await open("/todos/");
    await shows("Todos");
    await follow(TODO);
    await shows(TODO);
    await follow("The mail it came from");
    await shows(LETTER);
    await two();
    await topped();
    await say(words);
    await close(LETTER);
    await shows(TODO);
    const closed = [await headingAt(TODO), ...(await heads())];
    await go("back");
    await shows("Todos");
    await tiledIs(false);
    const alone = [await headingAt("Todos")];
    await go("forward");
    await shows(TODO);
    await tiledIs(true);
    const opened = [await headingAt(TODO), ...(await heads())];
    await say(null);
    return [closed, alone, opened, [await headingAt(TODO), ...(await heads())]];
  };
  const walked = await walk(null);
  assert.deepEqual(await walk(SENTENCE), walked);
  await app.page.viewport(...WIDE);
});

app.scene("at 390 px a list read half way keeps its line when a sentence hangs as its window comes back", async () => {
  await app.page.viewport(390, 600);
  const walk = async (words: string | null): Promise<number[]> => {
    await open("/todos/");
    await shows("Todos");
    await topped();
    await app.page.evaluate(`scrollTo(0, 150); true`);
    await follow(TODO);
    await shows(TODO);
    await tiledIs(true);
    await say(words);
    await go("back");
    await shows("Todos");
    await tiledIs(false);
    const back = await headingAt("Todos");
    await say(null);
    return [back, await headingAt("Todos")];
  };
  const walked = await walk(null);
  assert.ok(walked[0]! < 0, `the list is read half way, its heading at ${walked[0]}`);
  assert.deepEqual(await walk(SENTENCE), walked);
  await app.page.viewport(...WIDE);
});

app.scene("at 1440 px a list read half way keeps its line when a window opens beside it under a sentence", async () => {
  const row = `Math.round([...document.querySelectorAll(".prosopon-tile a")].find((a) => a.textContent.startsWith("Repair the garden lamp")).getBoundingClientRect().top)`;
  const walk = async (words: string | null): Promise<number> => {
    await app.page.viewport(1440, 600);
    await open("/todos/");
    await shows("Todos");
    await topped();
    await app.page.evaluate(`scrollTo(0, 150); true`);
    await say(words);
    await follow(TODO);
    await shows("Todos", TODO);
    await tiledIs(true);
    await frame();
    return app.page.evaluate<number>(row);
  };
  const walked = await walk(null);
  assert.equal(await walk(SENTENCE), walked);
  await app.page.viewport(...WIDE);
});

app.scene("at 390 px a page that Back or Forward mounts again, drawn alone, opens at its top", async () => {
  await app.page.viewport(390, 300);
  const top = async (title: string): Promise<void> => {
    await shows(title);
    await tiledIs(false);
    await app.page.waitFor(`scrollY === 0`);
  };
  const scrolled = async (y: number): Promise<void> => {
    await app.page.evaluate(`scrollTo(0, ${y}); true`);
    assert.equal(await app.page.evaluate(`scrollY`), y, "the page scrolls");
  };
  await open("/todos/");
  await shows("Todos");
  await scrolled(150);
  await follow(TODO);
  await top(TODO);
  // After a reload the host holds the drawn page alone.
  await app.page.reload();
  await app.page.waitFor(DRAWN);
  await scrolled(60);
  await go("back");
  await top("Todos");
  await app.page.reload();
  await app.page.waitFor(DRAWN);
  await scrolled(150);
  await go("forward");
  await top(TODO);
  await app.page.viewport(...WIDE);
});
