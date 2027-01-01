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
const open = async (address: string): Promise<void> => {
  await app.page.navigate("about:blank");
  await app.page.forget(new URL(BASE).origin);
  await app.page.navigate(`${BASE}#${encodeURIComponent(address)}`, DRAWN);
};

const [NOTE, LETTER, TALK] = ["Ada's first note", "Grace's first letter", "The talk about the first letter"];
// What a person types in a note, and its paragraphs, which only the one note drawn has.
const SCRATCH = "[id^=scratch]";
const PARAGRAPHS = `[...document.querySelectorAll(".prosopon-tile p")].filter((p) => p.textContent.startsWith("Paragraph"))`;
// The pages on the screen, in the order of the document.
const shows = (...titles: readonly string[]): Promise<void> =>
  app.page.waitFor(`JSON.stringify([...document.querySelectorAll("#view h1")].map((h) => h.textContent)) === ${JSON.stringify(JSON.stringify(titles))}`);
const press = (words: string): Promise<void> => app.page.clickText("a[href], button", words);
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
const frame = (): Promise<unknown> => app.page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))`);

app.scene("a window that stays where it is is the same element and is not written to", async () => {
  await app.page.viewport(1440, 900);
  await open("/note/1");
  await press("The letter it came from");
  await shows(NOTE, LETTER);
  await app.page.evaluate(`(() => {
    const letter = [...document.querySelectorAll("#view > .prosopon-tile")].find((t) => t.textContent.includes("Dear Ada"));
    window.__letter = letter;
    window.__writes = 0;
    new MutationObserver((rs) => rs.forEach((r) => void (r.target === letter && window.__writes++)))
      .observe(document.getElementById("view"), { attributes: true, attributeFilter: ["style"], subtree: true });
    return true;
  })()`);
  // The talk takes the place of the note, and the letter, which was being read, stays.
  await press("The talk about it");
  await shows(TALK, LETTER);
  assert.equal(await app.page.evaluate(`window.__letter.isConnected`), true);
  assert.equal(await app.page.evaluate<number>("window.__writes"), 0, "no style of the letter's tile was written");
  await app.page.viewport(...WIDE);
});

app.scene("a note that is covered keeps the words typed in it and the line read", async () => {
  await app.page.viewport(412, 860);
  await open("/note/1");
  await app.page.type(SCRATCH, "Ada was here");
  await app.page.evaluate(`document.querySelector(".prosopon-tile").scrollTop = 500; true`);
  const line = `${PARAGRAPHS}[14].getBoundingClientRect().top`;
  const read = await app.page.evaluate<number>(line);
  // The mention is followed where it stands: a driven click first scrolls it into view, and the note would be left there.
  await app.page.evaluate(`[...document.querySelectorAll("a")].find((a) => a.textContent === "The letter it came from").click(); true`);
  await shows(LETTER);
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll("${SCRATCH}").length`), 0, "the covered note is out of the document");
  await close("Letter 1");
  await shows(NOTE);
  assert.equal(await app.page.evaluate<string>(`document.querySelector("${SCRATCH}").value`), "Ada was here");
  assert.ok(Math.abs((await app.page.evaluate<number>(line)) - read) < 1, "the line read is where it was");
  await app.page.viewport(...WIDE);
});

for (const by of ["Mouse", "Finger"] as const) {
  app.scene(`a line follows the ${by === "Mouse" ? "mouse" : "finger"}, stays where it is let go, and Escape puts it back`, async () => {
    await app.page.viewport(1440, 900);
    await open("/note/1");
    await shows("Notes", NOTE);
    await app.page.touchscreen(by === "Finger");
    try {
      await stands();
      const [x, y] = await handle();
      // A finger takes the line at its padding, which shows nothing.
      const off = by === "Finger" ? 18 : 0;
      const [before, length] = [await widths(), await entries()];
      const [list = 0, note = 0] = before;
      const reads = async (expected: readonly number[], when: string): Promise<void> => {
        await frame();
        assert.deepEqual(await widths(), expected, when);
      };
      await app.page.pointer("Down", [x + off, y], by);
      for (const part of [0.5, 1]) await app.page.pointer("Move", [x + off + 90 * part, y], by);
      await reads([list + 90, note - 90], `while the ${by} holds the line`);
      await app.page.press("Escape");
      await reads(before, "Escape puts the line back");
      await app.page.pointer("Up", [x + off + 90, y], by);
      await reads(before, "and letting go then keeps nothing");
      await app.page.drag([0, 0.5, 1].map((part) => [x + off + 90 * part, y] as const), by);
      await reads([list + 90, note - 90], `after the ${by} let the line go`);
      assert.equal(await entries(), length, "a line makes no new entry");
    } finally {
      await app.page.touchscreen(false);
    }
    await app.page.viewport(...WIDE);
  });
}

app.scene("the keys of a line take it to its ends, the line read stays, and Back keeps where the line is", async () => {
  await app.page.viewport(1440, 900);
  await open("/note/1");
  const now = (name: string): Promise<number> => app.page.evaluate<number>(`Number(document.querySelector(${JSON.stringify(LINE)}).getAttribute("aria-value${name}"))`);
  await app.page.evaluate(`document.querySelector(${JSON.stringify(LINE)}).focus(); true`);
  await app.page.press("Home");
  await app.page.waitFor(`document.querySelector(${JSON.stringify(LINE)}).getAttribute("aria-valuenow") === document.querySelector(${JSON.stringify(LINE)}).getAttribute("aria-valuemin")`);
  const least = await now("now");
  await app.page.press("ArrowRight");
  assert.ok((await now("now")) > least, "the arrow takes the line on");
  // The note is widest here. With the line at its far end the note is narrow, its words wrap anew, and the paragraph that
  // was at the top still is.
  const note = `[...document.querySelectorAll("#view > .prosopon-tile")].find((t) => t.querySelector("${SCRATCH}") !== null)`;
  const read = `(() => { const t = ${note}; return ${PARAGRAPHS}.find((p) => p.getBoundingClientRect().bottom > t.getBoundingClientRect().top + 1).textContent; })()`;
  await app.page.evaluate(`(() => { const t = ${note}; t.scrollTop += ${PARAGRAPHS}[14].getBoundingClientRect().top - t.getBoundingClientRect().top + 3; return true; })()`);
  const top = await app.page.evaluate<string>(read);
  await app.page.press("End");
  assert.equal(await now("now"), await now("max"), "End takes the line to its far end");
  assert.equal(await app.page.evaluate<string>(read), top, "with the line at its end");
  const set = await now("now");
  await press("The letter it came from");
  await shows(NOTE, LETTER);
  await go("back");
  await shows("Notes", NOTE);
  assert.equal(await now("now"), set, "the line is where it was put");
  await app.page.viewport(...WIDE);
});

const focused = `document.querySelector("#view [aria-current]").textContent`;

const typed = (): Promise<string> => app.page.evaluate<string>(`document.querySelector("${SCRATCH}").value`);
// The mention in the note is followed where it stands, as a driven click would first scroll it into view.
const mention = (): Promise<unknown> => app.page.evaluate(`[...document.querySelectorAll("a")].find((a) => a.textContent === "The letter it came from").click(); true`);
// The pages whose code the example is not to get, as with no connection.
const unreachable = (...pages: readonly string[]): Promise<unknown> => app.page.evaluate(`globalThis.unreachable = ${JSON.stringify(pages)}; true`);
const UNLOADED = "This page could not be loaded.";

for (const [width, height] of [[412, 860], [1440, 900]] as const) {
  app.scene(`at ${width} px a page that cannot load says so in its own window, and the same press loads it later`, async () => {
    await app.page.viewport(width, height);
    await open("/note/1");
    await app.page.type(SCRATCH, "Ada was here");
    await unreachable("/mail/1");
    await mention();
    await app.page.waitFor(`document.querySelector(".prosopon-tile .unloaded")?.textContent.includes(${JSON.stringify(UNLOADED)})`);
    assert.equal(await app.page.evaluate(focused), "Letter 1");
    await app.page.screenshot(join(SHOTS, `tiles-unloaded-${width}.png`));
    if (width > 860) {
      // Beside the note, the same link is pressed again with the message up: it changes no window, and loads again.
      assert.equal(await typed(), "Ada was here");
      await unreachable();
      await mention();
    } else {
      await close("Letter 1");
      await shows(NOTE);
      assert.equal(await typed(), "Ada was here");
      await unreachable();
      await mention();
    }
    await shows(...(width > 860 ? [NOTE, LETTER] : [LETTER]));
    await app.page.screenshot(join(SHOTS, `tiles-loaded-${width}.png`));
    await app.page.viewport(...WIDE);
  });
}

app.scene("a page that failed to load is loaded again by Forward, and by the link in its message", async () => {
  await app.page.viewport(412, 860);
  await open("/note/1");
  await app.page.type(SCRATCH, "Ada was here");
  await unreachable("/mail/1");
  await mention();
  await shows("Letter 1");
  await go("back");
  await shows(NOTE);
  assert.equal(await typed(), "Ada was here");
  await go("forward");
  await shows("Letter 1");
  await unreachable();
  await press("Try again");
  await shows(LETTER);
  await app.page.viewport(...WIDE);
});

app.scene("a bar pulled down after a reload shows the page behind it while it is held, and Escape hides it again", async () => {
  await app.page.viewport(412, 860);
  await open("/note/1");
  await press("The letter it came from");
  await shows(LETTER);
  await app.page.navigate("about:blank");
  await app.page.navigate(`${BASE}#${encodeURIComponent("/mail/1")}`, DRAWN);
  await shows(LETTER);
  await stands();
  const bar = await rect(".prosopon-tileline");
  const [x, y] = [bar.left + bar.width / 2, bar.top + bar.height / 2];
  await app.page.pointer("Down", [x, y], "Mouse");
  for (const part of [0.2, 0.5]) await app.page.pointer("Move", [x, y + 760 * part], "Mouse");
  await app.page.waitFor(`document.querySelector(${JSON.stringify(SCRATCH)}) !== null && ${PARAGRAPHS}.length > 0`);
  await shows(NOTE, LETTER);
  await app.page.screenshot(join(SHOTS, "tiles-held-412.png"));
  const running = (): Promise<string | undefined> => app.page.evaluate<string | undefined>(`document.getElementById("view").dataset.running`);
  const held = await running();
  await app.page.press("Escape");
  await app.page.pointer("Up", [x, y + 380], "Mouse");
  await shows(LETTER);
  // The note is kept, hidden, as a page that had been on the screen is.
  assert.deepEqual([held, await running()], ["2", "2"]);
  await app.page.viewport(...WIDE);
});

app.scene("a finger's tap on a grey bar presses nothing that comes under it", async () => {
  await app.page.viewport(412, 860);
  await open("/note/1");
  await press("The letter it came from");
  await shows(LETTER);
  await app.page.touchscreen(true);
  try {
    await stands();
    const bar = await rect(".prosopon-tileline");
    const on: [number, number] = [bar.left + bar.width / 2, bar.top + bar.height / 2];
    await app.page.pointer("Down", on, "Finger");
    await app.page.pointer("Up", on, "Finger");
    await shows(NOTE, LETTER);
    // The click of a tap comes after it, so the page is left a moment to hear one.
    await app.page.evaluate(`new Promise((done) => setTimeout(() => done(true), 300))`);
    assert.equal(await app.page.evaluate(focused), "Letter 1", "the focus stays with the letter");
  } finally {
    await app.page.touchscreen(false);
  }
  await app.page.viewport(...WIDE);
});

app.scene("a finger takes × up to its edge, though a line stands beside it", async () => {
  await app.page.viewport(1440, 900);
  await open("/note/1");
  await press("The letter it came from");
  await shows(NOTE, LETTER);
  await app.page.touchscreen(true);
  try {
    assert.equal(await app.page.evaluate(`(() => {
      const x = document.querySelector('.prosopon-names button[aria-label="Close Note 1"]');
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
  await open("/note/1");
  await press("The letter it came from");
  await shows(NOTE, LETTER);
  const note = `document.querySelector("#view > .prosopon-tile")`;
  const read = `${PARAGRAPHS}.find((p) => p.getBoundingClientRect().bottom > ${note}.getBoundingClientRect().top + 40).textContent`;
  await app.page.evaluate(`${note}.scrollTop = 600; true`);
  const top = await app.page.evaluate<string>(read);
  await stands();
  const bar = await rect(".prosopon-tileline");
  const [x, y] = [bar.left + bar.width / 2, bar.top + bar.height / 2];
  await app.page.pointer("Down", [x, y], "Mouse");
  // Step by step, as a hand goes, so the note is drawn at each width before it is out of sight.
  for (let step = 1; step <= 12; step++) {
    await app.page.pointer("Move", [x - ((x - 10) * step) / 12, y], "Mouse");
    await frame();
  }
  await shows(LETTER);
  await app.page.press("Escape");
  await app.page.pointer("Up", [10, y], "Mouse");
  await shows(NOTE, LETTER);
  assert.equal(await app.page.evaluate<string>(read), top);
  await app.page.viewport(...WIDE);
});

app.scene("a line that leaves the page while it is held takes its Escape with it", async () => {
  await open("/");
  await shows("Notes");
  await press(NOTE);
  await shows("Notes", NOTE);
  await stands();
  const bar = await rect(".prosopon-tileline");
  const [x, y] = [bar.left + bar.width / 2, bar.top + bar.height / 2];
  await app.page.pointer("Down", [x, y], "Mouse");
  await app.page.pointer("Move", [x + 40, y], "Mouse");
  await go("back");
  await shows("Notes");
  await app.page.pointer("Up", [x + 40, y], "Mouse");
  await app.page.evaluate(`document.addEventListener("keydown", (k) => { window.__heard = k.key }, { once: true }); true`);
  await app.page.press("Escape");
  assert.equal(await app.page.evaluate(`window.__heard ?? null`), "Escape", "the page hears the next Escape");
});

for (const [size, pages] of [
  [[412, 860], [["Notes"], [NOTE], [LETTER], [TALK]]],
  [[1440, 900], [["Notes"], ["Notes", NOTE], [NOTE, LETTER], [TALK, LETTER]]],
] as const) {
  app.scene(`at ${size[0]} px Back and Forward walk the windows as they were opened, × goes back one, and a reload keeps them`, async () => {
    const [list, note, letter, talk] = pages;
    await app.page.viewport(size[0], size[1]);
    await open("/");
    await shows(...list);
    await press(NOTE);
    await shows(...note);
    await press("The letter it came from");
    await shows(...letter);
    const [length, two] = [await entries(), await at()];
    await press("The talk about it");
    await shows(...talk);
    // × after a mention goes back to the entry before, whose desktop it is: no new entry.
    await close("Talk 1");
    await shows(...letter);
    assert.deepEqual([await at(), await entries()], [two, length + 1]);
    await go("back");
    await shows(...note);
    await go("back");
    await shows(...list);
    await go("forward");
    await shows(...note);
    await go("forward");
    await shows(...letter);
    // A link to no page, which the letter being read is given here, leaves the windows and the history as they are.
    await app.page.evaluate(`(async () => {
      const a = [...document.querySelectorAll(".prosopon-tile")].find((t) => t.textContent.includes("Dear Ada")).querySelector('a[href^="#%2F"]');
      a.setAttribute("href", "#/note/9");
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
      const last = ${PARAGRAPHS}[39].getBoundingClientRect();
      return [...document.querySelectorAll("[data-foot]")].filter((e) => e.offsetHeight > 0).every((e) => e.getBoundingClientRect().top >= last.bottom - 0.5);
    })()`);
    await app.page.viewport(...WIDE);
  });
}

app.scene("on a tiled page a notice stands in the tile it answers, and one that answers none covers no composer", async () => {
  await app.page.viewport(1440, 900);
  await open("/note/1");
  // The tiles reach the bar, so the composer is docked on it, and news still stands above it.
  assert.ok((await rect(".prosopon-tiled > .prosopon-tile:has(.handle)")).bottom >= (await rect("#bar")).top - 1, "the tile reaches the bar");
  await app.page.waitFor(`document.querySelector(".prosopon-toast").hidden`);
  await app.page.evaluate(`dispatchEvent(new Event("online")); true`);
  // Asked in one reading, and of a notice that shows: one that has gone covers nothing.
  await app.page.waitFor(`(() => {
    const [n, l] = [".prosopon-toast", ".prosopon-pinned"].map((s) => document.querySelector(s).getBoundingClientRect());
    return n.height > 0 && document.querySelector(".prosopon-toast").textContent === "Back online." && n.bottom <= l.top + 0.5 && ${covering}.length === 0;
  })()`);
  await app.page.screenshot(join(SHOTS, "tiles-notice-bottom.png"));
  await app.page.waitFor(`document.querySelector(".prosopon-toast").hidden`);
  // Tiles that end above the window's bottom, clear of the bar by 16 px.
  await app.page.evaluate(`document.head.append(Object.assign(document.createElement("style"), {
    textContent: ".prosopon-tiled > .prosopon-tile:has(.handle) { max-height: " + (document.querySelector("#bar").getBoundingClientRect().top - document.querySelector(".prosopon-tiled > .prosopon-tile:has(.handle)").getBoundingClientRect().top - 16) + "px } body:has(#view.prosopon-tiled) { overflow: clip }",
  })); true`);
  await app.page.waitFor(`document.querySelector("#bar").getBoundingClientRect().top - document.querySelector(".prosopon-tiled > .prosopon-tile:has(.handle)").getBoundingClientRect().bottom >= 15`);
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
  assert.ok(handle.bottom <= (await rect("#bar")).top - 15, "the tiles end above the window's bottom");
  assert.ok(notice.bottom <= handle.top + 0.5, `the notice ends at ${notice.bottom}, over the composer's handle at ${handle.top}`);
  await app.page.screenshot(join(SHOTS, "tiles-notice-window.png"));
  await app.page.viewport(...WIDE);
});

// Last, since Chromium counts no more than 50 entries of history, which the journeys above count.
// Which of the two windows, in order, says that its key was pressed, and how often.
const marked = (): Promise<string> =>
  app.page.evaluate<string>(`[...document.querySelectorAll("#view > .prosopon-tile")].map((t) => t.textContent.match(/Marked (\\d+)/)?.[1] ?? "-").join(" ")`);
const reads = (said: string): Promise<void> =>
  app.page.waitFor(`[...document.querySelectorAll("#view > .prosopon-tile")].map((t) => t.textContent.match(/Marked (\\d+)/)?.[1] ?? "-").join(" ") === ${JSON.stringify(said)}`);

app.scene("a key is heard by the page in focus, which a press or Tab gives, also after a reload", async () => {
  await app.page.viewport(1440, 900);
  await open("/note/1");
  await press("The letter it came from");
  await shows(NOTE, LETTER);
  await app.page.navigate("about:blank");
  await app.page.navigate(`${BASE}#${encodeURIComponent("/mail/1")}`, DRAWN);
  await shows(NOTE, LETTER);
  assert.equal(await app.page.evaluate(focused), "Letter 1");
  await app.page.press("m");
  await reads("- 1");
  assert.equal(await marked(), "- 1");
  await app.page.screenshot(join(SHOTS, "tiles-keys-1440.png"));
  await app.page.clickText("p", "Paragraph 2 of note 1: Ada writes a line about the example.test project.");
  await app.page.press("m");
  await reads("1 1");
  // Tab walks on into the letter, which is then in focus.
  for (let i = 0; i < 40 && !(await app.page.evaluate<boolean>(`document.activeElement.closest(".prosopon-tile")?.textContent.includes("Dear Ada") ?? false`)); i += 1)
    await app.page.press("Tab");
  await app.page.press("m");
  await reads("1 2");
  // A press on a field gives its page the focus too; the field keeps the letter.
  await app.page.click(SCRATCH);
  await app.page.waitFor(`${focused} === "Note 1"`);
  await app.page.viewport(...WIDE);
});
