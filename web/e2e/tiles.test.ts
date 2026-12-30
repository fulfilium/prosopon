/**
 * The tiles host (`web/src/prosopon/tiles.ts`) in its own example (`web/run.sh tiles`), in a browser: the three laws of
 * the host, and the person's acts on the tiles it draws.
 *
 * Built by `nix build .#prosopon-tiles` (`serve`), so it needs nix.
 */

import assert from "node:assert/strict";
import { join } from "node:path";
import { SHOTS, suite } from "../harness/harness";
import { serve } from "./apps";

const WIDE: readonly [number, number] = [1280, 800];
const app = await suite("tiles", WIDE);
const BASE = await serve("tiles");

const open = async (address: string): Promise<void> => {
  await app.page.navigate(`${BASE}#${encodeURIComponent(address)}`);
  await app.page.waitFor(`document.querySelector(".prosopon-tile .page") !== null`);
};
const tiles = `document.querySelectorAll("#view > .prosopon-tile")`;
const width = (n: number): Promise<number> => app.page.evaluate<number>(`${tiles}[${n}].getBoundingClientRect().width`);

app.scene("a tile whose place the tree did not move is the same element and is not written to", async () => {
  await open("/note/1");
  // The list is told apart from what is drawn after it, and every style written under the view is counted per element.
  await app.page.evaluate(`(() => {
    const list = ${tiles}[0];
    window.__list = list;
    window.__writes = [];
    new MutationObserver((rs) => rs.forEach((r) => window.__writes.push(r.target === list ? "list" : "other")))
      .observe(document.getElementById("view"), { attributes: true, attributeFilter: ["style"], subtree: true });
    return true;
  })()`);
  // Another note opened from the note beside the list: a tree of the same two tiles, the second now another page.
  await app.page.evaluate(`history.pushState(null, "", "#" + encodeURIComponent("/note/2")); dispatchEvent(new PopStateEvent("popstate")); true`);
  await app.page.waitFor(`[...document.querySelectorAll("h1")].some((h) => h.textContent === "Ada's second note")`);
  assert.equal(await app.page.evaluate(`${tiles}[0] === window.__list`), true, "the list's element is the one drawn before");
  assert.deepEqual(await app.page.evaluate(`window.__writes.filter((w) => w === "list")`), [], "no style of the list tile was written");
});

app.scene("a page hidden keeps what was typed in it, and has it again when it is drawn again", async () => {
  await open("/note/1");
  await app.page.type("textarea", "Ada was here");
  await app.page.viewport(390, 844);
  await app.page.waitFor(`document.querySelector("#view").dataset.running === "2" && ${tiles}.length === 1`);
  // At phone width the focused page stands alone; the list goes behind it and the note is kept running beside it.
  await app.page.click(`.prosopon-crumbs a:first-child`);
  await app.page.waitFor(`[...document.querySelectorAll("h1")].some((h) => h.textContent === "Notes")`);
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll("textarea").length`), 0, "the hidden note is out of the document");
  assert.equal(await app.page.evaluate<string>(`document.getElementById("view").dataset.running`), "2", "and still running");
  await app.page.click(`.prosopon-crumbs a:nth-child(2)`);
  await app.page.waitFor(`document.querySelector("textarea") !== null`);
  assert.equal(await app.page.evaluate<string>(`document.querySelector("textarea").value`), "Ada was here");

  // A notice of the application's own, above the page, comes and goes while the note is hidden: the line read stays where
  // it was, and a note left at its top comes back with the notice in view.
  const line = `document.querySelectorAll(".prosopon-tile .page p")[20].getBoundingClientRect().top`;
  const notice = (shown: boolean): Promise<unknown> =>
    app.page.evaluate(shown
      ? `document.body.prepend(Object.assign(document.createElement("div"), { id: "gone", textContent: "The connection is gone.", style: "height: 120px" })); true`
      : `document.getElementById("gone").remove(); true`);
  // Followed where it stands: a driven click first scrolls the crumb into view, and the note would be left at its top.
  const follow = (crumb: string): Promise<unknown> => app.page.evaluate(`document.querySelector(".prosopon-crumbs a:${crumb}").click(); true`);
  const away = async (meanwhile: () => Promise<unknown>): Promise<void> => {
    await follow("first-child");
    await app.page.waitFor(`document.querySelector("textarea") === null`);
    await meanwhile();
    await follow("nth-child(2)");
    await app.page.waitFor(`document.querySelector("textarea") !== null`);
  };
  await app.page.evaluate(`scrollTo(0, 500); true`);
  for (const shown of [true, false]) {
    const at = await app.page.evaluate<number>(line);
    await away(() => notice(shown));
    assert.ok(Math.abs((await app.page.evaluate<number>(line)) - at) < 1, `the line moved as the notice ${shown ? "came" : "went"}`);
  }
  await app.page.evaluate(`scrollTo(0, 0); true`);
  await away(() => notice(true));
  assert.equal(await app.page.evaluate(`scrollY`), 0, "the note read at the top is at the top, under the notice");
  await notice(false);
  await app.page.viewport(...WIDE);
});

app.scene("the first of three lines moves as far as the pointer, and the panes past the next line keep their width", async () => {
  await app.page.viewport(2560, 800);
  await open("/note/1~|!(|(%2F,*,%2Fnote%2F2,%2Fnote%2F3))");
  assert.equal(await app.page.evaluate<number>(`${tiles}.length`), 4);
  const widths = (): Promise<number[]> => app.page.evaluate<number[]>(`[...${tiles}].map((t) => Math.round(t.getBoundingClientRect().width))`);
  const line = (): Promise<[number, number]> =>
    app.page.evaluate<[number, number]>(`(() => { const r = document.querySelector(".prosopon-tileline").getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 4] })()`);
  // A finger's move reaches the page with the next frame.
  const reads = async (expected: readonly number[], when: string): Promise<void> => {
    await app.page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))`);
    assert.deepEqual(await widths(), expected, when);
  };
  const address = await app.page.evaluate<string>(`location.hash`);
  try {
    for (const { by, off, move } of [
      { by: "Mouse", off: 0, move: -90 },
      { by: "Finger", off: 18, move: 60 },
    ] as const) {
      await app.page.touchscreen(by === "Finger");
      const [x, y] = await line();
      const before = await widths();
      const [first = 0, second = 0, ...others] = before;
      const moved = [first + move, second - move, ...others];
      await app.page.pointer("Down", [x + off, y], by);
      for (const part of [0.5, 1]) await app.page.pointer("Move", [x + off + move * part, y], by);
      await reads(moved, `while the ${by} holds the line`);
      await app.page.press("Escape");
      await reads(before, "Escape puts the line back");
      await app.page.pointer("Up", [x + off + move, y], by);
      await reads(before, "and letting go then keeps nothing");
      await app.page.drag([0, 0.5, 1].map((part) => [x + off + move * part, y] as const), by);
      await reads(moved, `after the ${by} let the line go`);
    }
  } finally {
    await app.page.touchscreen(false);
  }
  assert.equal(await app.page.evaluate<string>(`location.hash`), address, "no address holds a line");
  await app.page.viewport(...WIDE);
});

app.scene("a divider's keys take its line to the ends of where it may stand, and to the notches between them", async () => {
  await open("/note/2");
  const now = (name: string): Promise<number> => app.page.evaluate<number>(`Number(document.querySelector(".prosopon-tileline").getAttribute("aria-value${name}"))`);
  await app.page.evaluate(`document.querySelector(".prosopon-tileline").focus(); true`);
  await app.page.press("Home");
  assert.equal(await now("now"), await now("min"));
  const least = await width(0);
  await app.page.press("ArrowRight");
  assert.ok((await width(0)) > least, "the arrow takes the line on");
  await app.page.press("End");
  assert.equal(await now("now"), await now("max"));
});

app.scene("the pinned page is docked beside the tiles and let go by its close button", async () => {
  await open("/");
  await app.page.click(`a[href="/outline"]`);
  await app.page.waitFor(`[...document.querySelectorAll("h1")].some((h) => h.textContent === "Outline")`);
  assert.equal(await app.page.evaluate<number>(`${tiles}.length`), 2);
  await app.page.click("button");
  await app.page.waitFor(`${tiles}.length === 1`);
  assert.equal(await app.page.evaluate<string>(`decodeURIComponent(location.hash.slice(1))`), "/");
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

for (const size of [[390, 844], [360, 780], [1440, 900]] as const) {
  app.scene(`at ${size[0]} px nothing at the foot covers what it stands on`, async () => {
    await app.page.viewport(size[0], size[1]);
    await open("/note/1");
    // A comment posted leaves its notice up, and then the sheet opens again under it.
    await app.page.click(".handle");
    await app.page.evaluate(`document.querySelector(".composer textarea").value = "Ada's comment"`);
    await app.page.click(".composer button:first-of-type");
    await app.page.click(".handle");
    await app.page.waitFor(`document.querySelector(".prosopon-sheet") !== null && !document.querySelector(".prosopon-toast").hidden`);
    await app.page.waitFor(`${covering}.length === 0`);
    await app.page.waitFor(`document.getAnimations().length === 0`);
    // The notice is up and the sheet's buttons take the press.
    assert.equal(await app.page.evaluate(`(() => {
      const b = document.querySelector(".prosopon-sheet button").getBoundingClientRect();
      return document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2).closest(".prosopon-sheet") !== null;
    })()`), true);
    // A refusal is read over the open sheet, which stays.
    await app.page.click(".composer button:first-of-type");
    await app.page.waitFor(`document.querySelector(".prosopon-toast").textContent.startsWith("Refused") && document.querySelector(".prosopon-sheet") !== null`);
    await app.page.waitFor(`${covering}.length === 0`);
    await app.page.screenshot(join(SHOTS, `tiles-refused-${size[0]}.png`));
    await app.page.click(".composer button:last-child");
    await app.page.waitFor(`document.querySelector(".prosopon-sheet") === null`);
    await app.page.waitFor(`${covering}.length === 0`);
    await app.page.screenshot(join(SHOTS, `tiles-closed-${size[0]}.png`));
    // The page's last words scroll clear of the foot.
    const scroller = `(document.querySelector(".prosopon-tiled > .prosopon-tile:has(.handle)") ?? document.documentElement)`;
    assert.equal(await app.page.evaluate(`${scroller}.scrollHeight > ${scroller}.clientHeight`), true, "the note is longer than what holds it");
    await app.page.evaluate(`(() => { const s = ${scroller}; s.scrollTop = s.scrollHeight; return true; })()`);
    await app.page.waitFor(`(() => {
      const last = document.querySelector(".prosopon-tile .page p:last-child").getBoundingClientRect();
      return [...document.querySelectorAll("[data-foot]")].filter((e) => e.offsetHeight > 0).every((e) => e.getBoundingClientRect().top >= last.bottom - 0.5);
    })()`);
    await app.page.viewport(...WIDE);
  });
}

// Where an element is drawn.
const rect = (selector: string): Promise<{ left: number; right: number; top: number; bottom: number }> =>
  app.page.evaluate(`document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect().toJSON()`);

app.scene("on a tiled page a notice stands in the tile it answers, and one that answers none covers no composer", async () => {
  await app.page.viewport(1440, 900);
  // The scenes before this one left an Undo that lasts a minute.
  await app.page.navigate("about:blank");
  await open("/note/1");
  // The tiles reach the window's bottom, so the composer is docked on the tab bar, and news still stands above it.
  assert.ok((await rect(".prosopon-tiled > .prosopon-tile:has(.handle)")).bottom >= 900, "the tile reaches the window's bottom");
  await app.page.waitFor(`document.querySelector(".prosopon-toast").hidden`);
  await app.page.evaluate(`dispatchEvent(new Event("online")); true`);
  // Asked in one reading, and of a notice that shows: one that has gone covers nothing.
  await app.page.waitFor(`(() => {
    const [n, l] = [".prosopon-toast", ".prosopon-pinned"].map((s) => document.querySelector(s).getBoundingClientRect());
    return n.height > 0 && document.querySelector(".prosopon-toast").textContent === "Back online." && n.bottom <= l.top + 0.5 && ${covering}.length === 0;
  })()`);
  await app.page.screenshot(join(SHOTS, "tiles-notice-bottom.png"));
  await app.page.waitFor(`document.querySelector(".prosopon-toast").hidden`);
  // Tiles that end above the window's bottom, clear of the tab bar by 16 px.
  await app.page.evaluate(`document.head.append(Object.assign(document.createElement("style"), {
    textContent: ".prosopon-tiled > .prosopon-tile { max-height: " + (innerHeight - document.querySelector(".tabbar").offsetHeight - 16) + "px } body:has(#view.prosopon-tiled) { overflow: clip }",
  })); true`);
  await app.page.waitFor(`document.querySelector(".tabbar").getBoundingClientRect().top - document.querySelector(".prosopon-tiled > .prosopon-tile:has(.handle)").getBoundingClientRect().bottom >= 15`);
  // A refusal answers the note.
  await app.page.click(".handle");
  await app.page.click(".composer button:first-of-type");
  await app.page.click(".composer button:last-child");
  await app.page.waitFor(`document.querySelector(".prosopon-sheet") === null && ${covering}.length === 0`);
  await app.page.waitFor(`(() => {
    const [n, t, l] = [".prosopon-toast", ".prosopon-tiled > .prosopon-tile:has(.handle)", ".prosopon-pinned"].map((s) => document.querySelector(s).getBoundingClientRect());
    return n.height > 0 && n.left >= t.left - 0.5 && n.right <= t.right + 0.5 && n.bottom <= l.top + 0.5 && l.top - n.bottom < 32;
  })()`);
  await app.page.screenshot(join(SHOTS, "tiles-notice-answered.png"));
  // The refusal ends, and then news arrives that answers no act.
  await app.page.waitFor(`document.querySelector(".prosopon-toast").hidden`);
  await app.page.evaluate(`dispatchEvent(new Event("online")); true`);
  await app.page.waitFor(`!document.querySelector(".prosopon-toast").hidden && ${covering}.length === 0`);
  const [notice, handle] = [await rect(".prosopon-toast"), await rect(".handle")];
  assert.ok(Math.abs((notice.left + notice.right) / 2 - 720) < 1, "it stands in the middle of the window, held to no tile");
  assert.ok(handle.bottom <= (await rect(".tabbar")).top - 15, "the tiles end above the window's bottom");
  assert.ok(notice.bottom <= handle.top + 0.5, `the notice ends at ${notice.bottom}, over the composer's handle at ${handle.top}`);
  await app.page.screenshot(join(SHOTS, "tiles-notice-window.png"));
  await app.page.viewport(...WIDE);
});

// At 720 px wide the list and the note stack in a window 900 px high, and the note stands alone in one 600 px high.
app.scene("a note that stacks or unstacks stays at its top, and part way down keeps its place in its box", async () => {
  const resize = async (height: number, stacked: boolean): Promise<void> => {
    await app.page.viewport(720, height);
    await app.page.waitFor(`${tiles}.length === ${stacked ? 2 : 1} && document.querySelector("#view").classList.contains("prosopon-tiled") === ${stacked}`);
  };
  const note = `document.querySelector(".prosopon-tile:has(.handle)")`;
  const paragraph = `${note}.querySelectorAll(".page p")[20].getBoundingClientRect().top`;
  const top = (): Promise<number> => app.page.evaluate<number>(`${note}.getBoundingClientRect().top`);
  const y = (): Promise<number> => app.page.evaluate<number>(paragraph);
  const scrolled = (): Promise<readonly number[]> => app.page.evaluate<number[]>(`[scrollY, ${note}.scrollTop]`);

  await app.page.viewport(720, 600);
  await open("/note/1");
  await app.page.evaluate(`scrollTo(0, 0); true`);
  await resize(900, true);
  assert.deepEqual(await scrolled(), [0, 0], "stacked at its top");
  await app.page.screenshot(join(SHOTS, "tiles-stacked-top.png"));
  await resize(600, false);
  assert.deepEqual(await scrolled(), [0, 0], "alone again at its top");

  // A paragraph crosses the top, so it is what stands still: the last thing pressed is the composer's handle, which stands
  // at the window's foot and not in the page.
  await app.page.evaluate(`scrollTo(0, scrollY + ${note}.querySelectorAll(".page p")[17].getBoundingClientRect().top + 4); document.querySelector(".handle").dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })); true`);
  const alone = await y();
  await resize(900, true);
  const stacked = await y();
  assert.ok((await top()) > 0, "the note's tile starts below the list's");
  assert.ok(Math.abs(stacked - (await top()) - alone) < 2, `as far from the box's top: ${stacked - (await top())} and ${alone}`);
  await app.page.screenshot(join(SHOTS, "tiles-stacked-down.png"));
  // A tile's place is a share of the window, so the box's top has moved with the window by the time it is drawn again.
  const stood = ((await top()) * 600) / 900 + alone;
  await resize(600, false);
  assert.ok(Math.abs((await y()) - stood) < 2, `where it stood on the screen: ${await y()} and ${stood}`);
  await app.page.viewport(...WIDE);
});
