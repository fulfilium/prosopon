/**
 * The Prosopon example application, built and served with no deployment behind it (`web/run.sh`), in a
 * browser: the counter counts and its block is filled by the page's port, a new row takes the focus, and each row keeps
 * its words when the rows are moved.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { PHONE, SHOTS, suite } from "../harness/harness";
import type { Page } from "../harness/cdp";
import { serve } from "./apps";
import { stands } from "./stands";
import { countsDraws, draws, framesAsked, settles } from "./draws";

const app = await suite("example", PHONE);
const BASE = await serve("example");

/** The next page opens on a device that keeps nothing yet. */
async function forgets(): Promise<void> {
  await app.page.navigate("about:blank");
  await app.page.forget(new URL(BASE).origin);
}

const fields = `[...document.querySelectorAll("[data-field]")].map((n) => [n.dataset.field, n.value])`;

app.scene("the example counts, fills its block, and keeps each row's words when the rows move", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`document.querySelector(".count")?.textContent === "Count: 0"`);
  await app.page.waitFor(`document.querySelector(".typeset .block")?.textContent === "0 squared is 0"`);

  // A button is busy until its count is typeset, so the next press waits for that answer.
  await app.page.click(".increment");
  await app.page.waitFor(`document.querySelector(".typeset .block")?.textContent === "1 squared is 1"`);
  await app.page.click(".increment");
  await app.page.waitFor(`document.querySelector(".count")?.textContent === "Count: 2"`);
  await app.page.waitFor(`document.querySelector(".typeset .block")?.textContent === "2 squared is 4"`);

  await app.page.click(".add");
  await app.page.waitFor(`document.activeElement?.dataset.field === "row-0"`);
  await app.page.click(".add");
  await app.page.waitFor(`document.activeElement?.dataset.field === "row-1"`);

  await app.page.type(`[data-field="row-0"]`, "first words");
  await app.page.type(`[data-field="row-1"]`, "second words");
  assert.deepEqual(await app.page.evaluate(fields), [["row-0", "first words"], ["row-1", "second words"]]);

  await app.page.clickNode(`document.querySelectorAll(".row button")[1]`);
  await app.page.waitFor(`document.querySelector("[data-field]")?.dataset.field === "row-1"`);
  assert.deepEqual(await app.page.evaluate(fields), [["row-1", "second words"], ["row-0", "first words"]], "each row kept its words and moved with its field");
});

// The pictures a reviewer reads (the CI run uploads them): the counter's button before a press, just after it, once the
// wait has passed 300 ms, and after the answer; and the page after a refused one.
const spinner = `getComputedStyle(document.querySelector(".increment"), "::after").opacity`;
const busy = `document.querySelector(".increment")?.getAttribute("aria-busy")`;

app.scene("the counter's button is busy from its press until its answer, and shows a spinner past 300 ms", async () => {
  await app.page.navigate(`${BASE}?answer=slow`);
  // The clock's tick comes first: the program hears it, and the page waits behind "1 new".
  await app.page.waitFor(`document.querySelector(".prosopon-standing") !== null`);
  await app.page.screenshot(join(SHOTS, "busy-1-before.png"));

  // The press and the freezing of the page's animations happen in one task, so the clock of the 300 ms delay stands at
  // zero however long the browser takes to answer; the waiting picture moves that clock to 400 ms, past the delay.
  await app.page.evaluate(`(() => {
    document.querySelector(".increment").click();
    document.getAnimations().forEach((a) => a.pause());
  })()`);
  assert.equal(await app.page.evaluate(busy), "true");
  assert.equal(await app.page.evaluate(spinner), "0", "no spinner yet");
  await app.page.screenshot(join(SHOTS, "busy-2-just-tapped.png"));

  await app.page.evaluate(`document.getAnimations().forEach((a) => { a.currentTime = 400; })`);
  assert.equal(await app.page.evaluate(spinner), "1", "the spinner shows once the delay has passed");
  await app.page.screenshot(join(SHOTS, "busy-3-waiting.png"));

  await app.page.waitFor(`${busy} === null`);
  await app.page.waitFor(`document.querySelector(".typeset .block")?.textContent === "1 squared is 1"`);
  // The answer shows at once, and the lines the clock added wait still.
  assert.equal(await app.page.evaluate(lines), 12);
  await app.page.screenshot(join(SHOTS, "busy-4-done.png"));
});

app.scene("a refused answer clears the mark and the program says why", async () => {
  await app.page.navigate(`${BASE}?answer=refused`);
  await app.page.click(".increment");
  await app.page.waitFor(`document.querySelector(".prosopon-toast") !== null`);
  await app.page.waitFor(`${busy} === null`);
  await app.page.screenshot(join(SHOTS, "busy-5-refused.png"));
});

// A reading inside the window waits: nothing on the page moves until the person asks for it.
const tops = `[...document.querySelectorAll(".line")].slice(0, 2).map((n) => n.getBoundingClientRect().top)`;
const lines = `document.querySelectorAll(".line").length`;

app.scene("the page waits while the program hears on, and Show draws it as it is now with the first row where it was", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`${lines} === 12`);
  const before = await app.page.evaluate(tops);
  await app.page.screenshot(join(SHOTS, "still-1-before.png"));

  await app.page.waitFor(`document.querySelector(".prosopon-standing span")?.textContent === "1 new"`);
  assert.equal(await app.page.evaluate(lines), 12, "the reading has not reached the page");
  assert.deepEqual(await app.page.evaluate(tops), before, "nothing moved");
  await app.page.screenshot(join(SHOTS, "still-2-waiting.png"));
  // The clock asks for its next second only when one is heard, so a count that grows is a program that still answers.
  await app.page.waitFor(`document.querySelector(".prosopon-standing span")?.textContent === "2 new"`);
  assert.equal(await app.page.evaluate(lines), 12, "the page waits still");
  assert.deepEqual(await app.page.evaluate(tops), before, "nothing moved");
  await app.page.screenshot(join(SHOTS, "still-2b-hearing.png"));

  // A press asks the port for a block. The press and its answer show, and the lines wait still.
  await app.page.click(".increment");
  await app.page.waitFor(`document.querySelector(".typeset")?.textContent?.includes("1 squared") === true`);
  assert.equal(await app.page.evaluate(lines), 12, "an answer lets in nothing else");
  assert.deepEqual(await app.page.evaluate(tops), before, "nothing moved");
  await app.page.screenshot(join(SHOTS, "still-2c-pressed.png"));

  // Two frames, so no second is heard between the press and the look at the page.
  const shown = `new Promise((done) => {
    document.querySelector(".prosopon-standing button").click()
    requestAnimationFrame(() => requestAnimationFrame(() => done(document.querySelector(".prosopon-standing") === null)))
  })`;
  assert.equal(await app.page.evaluate(shown), true, "the line goes with the news, which is in view");
  assert.ok((await app.page.evaluate(lines)) as number >= 14, "both lines came at once");
  assert.deepEqual(await app.page.evaluate(tops), before, "the first row kept its top");
  await app.page.screenshot(join(SHOTS, "still-3-after.png"));
});

// The page goes out of the document and comes back with its scroll position, as a tile does (`tiles.ts`). Its box is the
// document, or `#root` with `?box=own`.
const leave = `(() => {
  const root = document.getElementById("root")
  const box = root.classList.contains("own") ? root : document.scrollingElement
  window.away = { root, box, parent: root.parentNode, next: root.nextSibling, y: box.scrollTop, at: performance.now() }
  root.dataset.aside = ""
  dispatchEvent(new Event("aside"))
  root.remove()
  return true
})()`;
const comeBack = `new Promise((done) => {
  const { root, box, parent, next, y } = window.away
  parent.insertBefore(root, next)
  box.scrollTop = y
  delete root.dataset.aside
  dispatchEvent(new Event("aside"))
  requestAnimationFrame(() => requestAnimationFrame(() => done(true)))
})`;
// Two ticks of the feed since the page left, each of which brings it lines.
const ticked = `performance.getEntriesByName("painter:step").filter((e) => e.startTime > window.away.at && e.detail.step.endsWith(" Tick")).length >= 2`;

// The scroll and the leaving are one task, so no frame, and no look at the page, lies between them.
app.scene("a page left in the task of a scroll comes back where it was scrolled to, in the window and in a box of its own", async () => {
  for (const query of ["", "?box=own"]) {
    await app.page.viewport(PHONE[0], 400);
    await app.page.navigate(`${BASE}${query}`);
    await app.page.waitFor(`${lines} === 12`);
    const top = `window.row.getBoundingClientRect().top`;
    const left = await app.page.evaluate<number>(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => {
      window.row = document.querySelectorAll(".line")[6]
      const own = document.querySelector("#root.own")
      ;(own ?? window).scrollBy(0, window.row.getBoundingClientRect().top - 8)
      const left = ${top};
      ${leave}
      done(left)
    })))`);
    await app.page.waitFor(ticked);
    await app.page.evaluate(comeBack);
    assert.equal(await app.page.evaluate(top), left, `the reader's row is where it was (${query || "window"})`);
  }
  await app.page.viewport(...PHONE);
});

// The reader's row is the first whole one on the screen. The feed takes lines at its top and two below, so with the
// reader in the middle all of them come above, and with the reader at the second line some come below.
for (const [name, at, text] of [["middle", 6, "100%"], ["middle-large", 6, "150%"], ["second", 1, "100%"], ["second-large", 1, "150%"]] as const) {
  app.scene(`a page that comes back keeps the reader's row where it was, and counts what came (${name})`, async () => {
    await app.page.viewport(PHONE[0], 400);
    await app.page.navigate(BASE);
    await app.page.waitFor(`${lines} === 12`);
    await app.page.evaluate(`(() => {
      document.documentElement.style.fontSize = "${text}"
      window.row = document.querySelectorAll(".line")[${at}]
      scrollBy(0, window.row.getBoundingClientRect().top - 8)
      return true
    })()`);
    await app.page.scrollSettled();
    const top = `window.row.getBoundingClientRect().top`;
    const before = await app.page.evaluate<number>(top);
    await app.page.screenshot(join(SHOTS, `return-${name}-1-before.png`));
    await app.page.evaluate(`(window.read = [...document.querySelectorAll(".line")].map((l) => l.textContent), true)`);
    await app.page.evaluate(leave);
    await app.page.waitFor(ticked);
    await app.page.evaluate(comeBack);
    await app.page.screenshot(join(SHOTS, `return-${name}-2-back.png`));
    assert.equal(await app.page.evaluate(top), before, "the reader's row is where it was");
    // What came and is not on the screen is what the line counts.
    const unread = `[...document.querySelectorAll(".line")].filter((l) => !window.read.includes(l.textContent)
      && (l.getBoundingClientRect().bottom <= document.querySelector("body > header").getBoundingClientRect().bottom
        || l.getBoundingClientRect().top >= innerHeight)).length`;
    await app.page.waitFor(`${standing} === ${unread} + " new"`);
    await app.page.click(".prosopon-standing button");
    await app.page.waitFor(`${top} !== ${before}`);
    await app.page.screenshot(join(SHOTS, `return-${name}-3-pressed.png`));
    await app.page.viewport(...PHONE);
  });
}

// A press on a task takes at once and never waits on the network: the store's source sends the write, and the row speaks
// only for a refusal, for a write kept on the device, and for one that is still trying after ten seconds.
const states = `[...document.querySelectorAll(".prosopon-item > .prosopon-facts")].map((n) => n.textContent)`;
const presses = `[...document.querySelectorAll(".prosopon-item-press")].map((n) => n.textContent)`;
const heights = `[...document.querySelectorAll(".prosopon-item")].map((n) => n.getBoundingClientRect().height)`;
const pressBusy = `document.querySelectorAll(".prosopon-item-press")[0].getAttribute("aria-busy")`;
const task = (n: number): string => `document.querySelectorAll(".prosopon-item")[${n}]`;

app.scene("a tapped task shows its new standing at once, and undoing it opens it again", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`${states}.length === 2`);
  assert.deepEqual(await app.page.evaluate(states), ["Open", "Open"], "the tasks of the store");
  assert.deepEqual(await app.page.evaluate(presses), ["Done", "Done"]);
  const before = await app.page.evaluate(heights);
  await app.page.screenshot(join(SHOTS, "tasks-1-before.png"));

  await app.page.clickNode(`document.querySelectorAll(".prosopon-item-press")[0]`);
  await app.page.waitFor(`${states}[0] === "Done"`);
  assert.deepEqual(await app.page.evaluate(presses), ["Undo", "Done"], "the press turned over at once");
  assert.deepEqual(await app.page.evaluate(heights), before, "no row changed its height");
  await app.page.screenshot(join(SHOTS, "tasks-2-just-tapped.png"));

  // The store takes it a moment later, and the row says nothing more.
  await new Promise((resume) => setTimeout(resume, 800));
  assert.deepEqual(await app.page.evaluate(states), ["Done", "Open"], "the store's word left the row as it was");
  await app.page.screenshot(join(SHOTS, "tasks-6-done.png"));

  await app.page.clickNode(`document.querySelectorAll(".prosopon-item-press")[0]`);
  await app.page.waitFor(`${states}[0] === "Open"`);
  assert.deepEqual(await app.page.evaluate(heights), before, "no row changed its height");
  await app.page.screenshot(join(SHOTS, "tasks-7-undone.png"));
});

app.scene("a write the store refuses strikes its row, shows the store's words, and keeps its press's label", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`${states}.length === 2`);
  const before = await app.page.evaluate(heights);

  await app.page.clickNode(`document.querySelectorAll(".prosopon-item-press")[1]`);
  await app.page.waitFor(`${task(1)}.querySelector(".prosopon-facts").classList.contains("prosopon-refused")`);
  assert.equal(await app.page.evaluate(`${states}[1]`), "Needs a second person", "the store's own words");
  assert.deepEqual(await app.page.evaluate(presses), ["Done", "Done"]);
  assert.deepEqual(await app.page.evaluate(heights), before, "the refusal fits the row");
  assert.equal(await app.page.evaluate(`getComputedStyle(${task(1)}.querySelector(".prosopon-item-title")).textDecorationLine`), "none", "the title is not struck: a strike reads as done");
  assert.equal(await app.page.evaluate(`getComputedStyle(${task(1)}.querySelector(".prosopon-facts")).color`), "rgb(167, 8, 15)", "the words are in the error colour");
  await app.page.screenshot(join(SHOTS, "tasks-5-refused.png"));
});

app.scene("a write that neither the device nor the store has in ten seconds says it is still trying, inside the row", async () => {
  const undo = await app.page.beforeEveryDocument(`indexedDB.open = () => { throw new DOMException("not here", "SecurityError"); };`);
  await forgets();
  await app.page.navigate(`${BASE}?answer=stuck`);
  await app.page.waitFor(`${states}.length === 2`);
  const before = await app.page.evaluate(heights);
  await app.page.clickNode(`document.querySelectorAll(".prosopon-item-press")[0]`);
  await app.page.waitFor(`${states}[0] === "Done"`);
  assert.equal(await app.page.evaluate(`document.querySelector(".prosopon-pinned")?.textContent ?? ""`), "Not kept: this browser does not let the page keep anything.");
  // About two seconds in, the store still holding its answer: the row is quiet, and the press keeps its word and its taps.
  await new Promise(resume => setTimeout(resume, 2000));
  assert.equal(await app.page.evaluate(`${states}[0]`), "Done", "the row is quiet while the write goes");
  assert.equal(await app.page.evaluate(`document.querySelectorAll(".prosopon-item-press")[0].textContent`), "Undo", "the press keeps its label");
  assert.equal(await app.page.evaluate(pressBusy), null, "the press is not busy while the write goes");
  await app.page.screenshot(join(SHOTS, "tasks-2b-going.png"));
  // The program hears each second. One that would change a row in view waits behind the line that offers it, and the
  // person lets the news in until the row says so.
  const said = `${states}[0] === "Not saved yet. Still trying."`;
  for (let at = Date.now(); Date.now() - at < 60000 && (await app.page.evaluate(said)) !== true; ) {
    if ((await app.page.evaluate(`document.querySelector(".prosopon-standing button") !== null`)) === true) await app.page.click(".prosopon-standing button");
    await new Promise(resume => setTimeout(resume, 250));
  }
  await app.page.waitFor(`${states}[0] === "Not saved yet. Still trying."`);
  assert.deepEqual(await app.page.evaluate(heights), before, "the words fit the row");
  assert.equal(await app.page.evaluate(`document.querySelectorAll(".prosopon-item-press")[0].textContent`), "Undo", "the press keeps its label beside the words");
  assert.equal(await app.page.evaluate(pressBusy), null, "the press is not busy while the write is still trying");
  await app.page.screenshot(join(SHOTS, "tasks-3-still-trying.png"));
  await undo();
});

app.scene("a write that waits for the connection is one line for the page, which says that this device keeps it", async () => {
  await forgets();
  await app.page.navigate(`${BASE}?answer=offline`);
  await app.page.waitFor(`${states}.length === 2`);
  const before = await app.page.evaluate(heights);
  await app.page.clickNode(`document.querySelectorAll(".prosopon-item-press")[0]`);
  await app.page.waitFor(`${states}[0] === "Done"`);
  await app.page.waitFor(`document.querySelector(".prosopon-pinned")?.textContent?.startsWith("Offline. Your changes are kept on this device and go when the connection is back.") === true`);
  assert.deepEqual(await app.page.evaluate(heights), before, "no row changed its height");
  await app.page.screenshot(join(SHOTS, "tasks-4-offline.png"));
});

// The feed takes its new lines at its top or two below it, so with its first line behind the offline line each of them
// lands out of view, moves nothing in view, and is drawn at once.
app.scene("a new line that lands whole behind what stands at the foot is told, since nobody has seen it", async () => {
  await app.page.viewport(PHONE[0], 400);
  await app.page.navigate(`${BASE}?answer=offline`);
  await app.page.waitFor(`${states}.length === 2`);
  await app.page.clickNode(`document.querySelectorAll(".prosopon-item-press")[0]`);
  await app.page.waitFor(`document.querySelector(".prosopon-pinned")?.textContent?.startsWith("Offline.") === true`);
  const edges = `[document.querySelector(".line").getBoundingClientRect(), document.querySelector(".prosopon-pinned > *").getBoundingClientRect()]`;
  await app.page.evaluate(`(() => { const [line, foot] = ${edges}; window.scrollBy(0, line.top - foot.top - 1); return true; })()`);
  const first = `document.querySelector(".line").textContent`;
  const was = await app.page.evaluate(first);
  await app.page.waitFor(`${first} !== ${JSON.stringify(was)}`);
  assert.equal(
    await app.page.evaluate(`(() => { const [line, foot] = ${edges}; return line.top >= foot.top && line.bottom <= innerHeight; })()`),
    true,
    "the new line is in the window, whole behind the offline line",
  );
  // The feed began with 12 lines, and none of those that came was ever in view.
  await app.page.waitFor(`document.querySelector(".prosopon-standing span")?.textContent === \`\${${lines} - 12} new\``);
  await app.page.screenshot(join(SHOTS, "still-4-behind-foot.png"));
  await app.page.viewport(...PHONE);
});

// The count of tasks added is the server's: the page shows its newest answer, plus one for each of the person's own adds
// it does not cover yet, so a tap counts at once, and a tap with the server out of reach counts too.
const added = `document.querySelector(".added")?.textContent`;

app.scene("a task added counts at once, and the server's next answer agrees", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`${added} === "Tasks added: 2"`);
  await app.page.screenshot(join(SHOTS, "added-1-before.png"));

  await app.page.click(".addtask");
  assert.equal(await app.page.evaluate(added), "Tasks added: 3", "the tap counts in the same frame");
  assert.equal(await app.page.evaluate(`${states}.length`), 3, "the new task is a row at once");
  await app.page.screenshot(join(SHOTS, "added-2-just-tapped.png"));

  await new Promise((resume) => setTimeout(resume, 800));
  assert.equal(await app.page.evaluate(added), "Tasks added: 3", "the server's answer covers the add and agrees");
  await app.page.screenshot(join(SHOTS, "added-4-done.png"));
});

app.scene("a task added while the server is out of reach counts at once and goes on counting", async () => {
  await forgets();
  await app.page.navigate(`${BASE}?answer=drops`);
  await app.page.waitFor(`${added} === "Tasks added: 2"`);
  await app.page.click(".addtask");
  assert.equal(await app.page.evaluate(added), "Tasks added: 3", "the tap counts in the same frame");
  await app.page.waitFor(`document.querySelector(".prosopon-pinned")?.textContent?.startsWith("Offline.") === true`);
  assert.equal(await app.page.evaluate(added), "Tasks added: 3", "the count keeps the add while it waits");
  await app.page.screenshot(join(SHOTS, "added-3-offline.png"));
  await app.page.evaluate(`window.scrollTo(0, document.documentElement.scrollHeight)`);
  assert.equal(
    await app.page.evaluate(
      `document.querySelector(".add").getBoundingClientRect().bottom <= document.querySelector(".prosopon-pinned > *").getBoundingClientRect().top`,
    ),
    true,
    "at the page's end the offline line is under the last row and covers nothing",
  );
  await app.page.screenshot(join(SHOTS, "added-3b-offline-end.png"));
});

// The About page only reads: two answers of the office, and no store of its own. Its three standings are photographed at
// phone width and at a desktop's.
const ABOUT = `${BASE}?page=about`;
const aboutWords = `[...document.querySelectorAll(".prosopon-shell .prosopon-title, .about p")].map((n) => n.textContent)`;
const aboutTitle = `document.querySelector(".prosopon-shell .prosopon-title")?.textContent`;
const WIDE: readonly [number, number] = [1280, 800];

app.scene("the About page shows both answers once both have come", async () => {
  await app.page.navigate(ABOUT);
  await app.page.waitFor(`document.querySelector(".added") !== null`);
  assert.deepEqual(await app.page.evaluate(aboutWords), [
    "About this office",
    "2 tasks were ever added.",
    "The office holds 3 things in all.",
  ]);
  await app.page.screenshot(join(SHOTS, "about-1-shown.png"));
  await app.page.viewport(...WIDE);
  await app.page.screenshot(join(SHOTS, "about-1-shown-wide.png"));
  await app.page.viewport(...PHONE);
});

app.scene("the About page says Loading while the office has not answered", async () => {
  await app.page.navigate(`${ABOUT}&answer=stuck`);
  await app.page.waitFor(`document.querySelector(".loading")?.textContent === "Loading…"`);
  await new Promise((resume) => setTimeout(resume, 500));
  assert.equal(await app.page.evaluate(`document.querySelector(".about")`), null, "nothing of the page is drawn from half its answers");
  assert.equal(await app.page.evaluate(aboutTitle), "About this office", "the head is drawn while loading");
  await app.page.screenshot(join(SHOTS, "about-2-loading.png"));
  await app.page.viewport(...WIDE);
  await app.page.screenshot(join(SHOTS, "about-2-loading-wide.png"));
  await app.page.viewport(...PHONE);
});

app.scene("the About page says why it is refused, and Try again asks again", async () => {
  await app.page.navigate(`${ABOUT}&answer=offline`);
  await app.page.waitFor(`document.querySelector(".refused") !== null`);
  assert.equal(await app.page.evaluate(aboutTitle), "About this office", "the head is drawn when refused");
  await app.page.screenshot(join(SHOTS, "about-3-refused.png"));
  await app.page.viewport(...WIDE);
  await app.page.screenshot(join(SHOTS, "about-3-refused-wide.png"));
  await app.page.viewport(...PHONE);
  await app.page.click(".refused button");
  await app.page.waitFor(`document.querySelector(".refused") !== null`);
});

app.scene("the About page keeps its head and says since when it is behind, once the office stops answering", async () => {
  await app.page.navigate(`${ABOUT}&answer=gone`);
  await app.page.waitFor(`document.querySelector(".behind") !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate(aboutTitle), "About this office", "the head is drawn when behind");
  assert.match(String(await app.page.evaluate(`document.querySelector(".since")?.textContent`)), /what it said at \d\d:\d\d\./);
  assert.notEqual(await app.page.evaluate(`document.querySelector(".behind .about")`), null, "the held answers stay shown");
  await app.page.screenshot(join(SHOTS, "about-4-behind.png"));
  await app.page.viewport(...WIDE);
  await app.page.screenshot(join(SHOTS, "about-4-behind-wide.png"));
  await app.page.viewport(...PHONE);
});

app.scene("the About page says in the server's own words that it said no", async () => {
  await app.page.navigate(`${ABOUT}&answer=closed`);
  await app.page.waitFor(`document.querySelector(".refused .words") !== null`);
  assert.equal(await app.page.evaluate(aboutTitle), "About this office", "the head is drawn when the server said no");
  assert.equal(await app.page.evaluate(`document.querySelector(".refused .words")?.textContent`), "The office is closed to readers today.");
  await app.page.screenshot(join(SHOTS, "about-5-said-no.png"));
  await app.page.viewport(...WIDE);
  await app.page.screenshot(join(SHOTS, "about-5-said-no-wide.png"));
  await app.page.viewport(...PHONE);
});

app.scene("the About page shows the other answer beside a refused one, and stays so", async () => {
  await app.page.navigate(`${ABOUT}&answer=held-closed`);
  await app.page.waitFor(`document.querySelector(".about")?.textContent.includes("closed to readers")`);
  assert.deepEqual(await app.page.evaluate(aboutWords), [
    "About this office",
    "2 tasks were ever added.",
    "The count of things held is closed to readers today.",
  ]);
  const picture = join(SHOTS, "about-6-one-refused.png");
  await app.page.screenshot(picture);
  await new Promise((resume) => setTimeout(resume, 6000));
  const later = join(SHOTS, "about-6-one-refused-later.png");
  await app.page.screenshot(later);
  assert.deepEqual(readFileSync(later), readFileSync(picture), "the page is the same picture 6 s later");
  await app.page.viewport(...WIDE);
  await app.page.screenshot(join(SHOTS, "about-6-one-refused-wide.png"));
  await app.page.viewport(...PHONE);
});

const LINES = `${BASE}?page=lines`;
// The title, when it is in view.
const heading = `[...document.querySelectorAll(".prosopon-shell .prosopon-title")].filter((n) => n.getBoundingClientRect().top >= 0).map((n) => n.textContent)[0]`;
const standing = `document.querySelector(".prosopon-standing span")?.textContent ?? null`;
const rowKeys = `[...document.querySelectorAll(".lines .prosopon-item-title")].map((n) => n.textContent)`;
const lineTop = `[...document.querySelectorAll(".lines .prosopon-item-title")].find((n) => n.textContent === "Line 7").getBoundingClientRect().top`;
// Does `act` and answers what the page says two frames after the move has ended, so a page that waits for anything else fails.
const moves = (act: string): string => `(async () => {
  const ended = new Promise((done) => navigation.addEventListener("navigatesuccess", done, { once: true }));
  ${act};
  await ended;
  await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  return { heading: ${heading}, standing: ${standing}, hash: location.hash };
})()`;

app.scene("a press on a link to another address of the page shows that place at once, and so does the way back", async () => {
  await app.page.navigate(LINES);
  await app.page.waitFor(`document.querySelectorAll(".lines .prosopon-item").length === 16`);
  assert.equal(await app.page.evaluate(`document.scrollingElement.scrollHeight > innerHeight`), true, "the list is taller than the screen");

  // The clock is a reading from outside: it sends the last line to the front. The page stands at its start, so
  // that would move the rows in view, and it waits.
  await app.page.waitFor(`document.querySelector(".prosopon-standing") !== null`);
  assert.equal(await app.page.evaluate(`${rowKeys}[0]`), "Line 1", "the first line is where it was");
  await app.page.screenshot(join(SHOTS, "lines-1-list.png"));

  assert.deepEqual(await app.page.evaluate(moves(`document.querySelector(".lines a[href='#line-3']").click()`)), {
    heading: "Line 3",
    standing: null,
    hash: "#line-3",
  });
  await app.page.screenshot(join(SHOTS, "lines-2-line.png"));

  assert.deepEqual(await app.page.evaluate(moves(`history.back()`)), { heading: "Lines", standing: null, hash: "" });
  await app.page.screenshot(join(SHOTS, "lines-3-back.png"));
  assert.notEqual(await app.page.evaluate(`${rowKeys}[0]`), "Line 1", "what waited is in the list the person came back to");

  // Scrolled past the title, the clock's next turn comes in at once over what is in view, and moves none of it. The
  // screen is low, because a turn waits when the last line, which it takes away, is in view.
  await app.page.viewport(PHONE[0], 600);
  await app.page.evaluate(`scrollTo(0, 200)`);
  await app.page.waitFor(`${lineTop} < 600`);
  const [first, place] = [await app.page.evaluate(`${rowKeys}[0]`), await app.page.evaluate(lineTop)];
  await app.page.waitFor(`${rowKeys}[0] !== ${JSON.stringify(first)}`);
  const by = Math.abs(((await app.page.evaluate(lineTop)) as number) - (place as number));
  assert.ok(by < 1, `the lines in view moved by ${by} pixels, more than a scroll in whole pixels rounds away`);
  await app.page.screenshot(join(SHOTS, "lines-5-scrolled.png"));

  // Back at the start of the page the clock's next turn waits as before, and a typed address is the person's too.
  await app.page.viewport(...PHONE);
  await app.page.evaluate(`scrollTo(0, 0)`);
  const top = await app.page.evaluate(`${rowKeys}[0]`);
  await app.page.waitFor(`document.querySelector(".prosopon-standing") !== null`);
  assert.equal(await app.page.evaluate(`${rowKeys}[0]`), top, "the list is still");
  assert.deepEqual(await app.page.evaluate(moves(`location.hash = "#line-2"`)), { heading: "Line 2", standing: null, hash: "#line-2" });

  await app.page.evaluate(moves(`history.back()`));
  await app.page.viewport(...WIDE);
  await app.page.screenshot(join(SHOTS, "lines-4-wide.png"));
  await app.page.viewport(...PHONE);
});

app.scene("a new place stands at its top, and each way back stands where the person left the list", async () => {
  const scrolled = `document.scrollingElement.scrollTop`;
  const room = `document.scrollingElement.scrollHeight - innerHeight`;
  // A low screen, so that a line's page scrolls too, though less far than the list.
  await app.page.viewport(PHONE[0], 120);
  await app.page.navigate(LINES);
  await app.page.waitFor(`document.querySelectorAll(".lines .prosopon-item").length === 16`);
  await app.page.evaluate(`scrollTo(0, ${room})`);
  await app.page.scrollSettled();
  const left = await app.page.evaluate<number>(scrolled);

  await app.page.evaluate(moves(`document.querySelector(".lines a[href='#line-9']").click()`));
  assert.equal(await app.page.evaluate(scrolled), 0, "the line's page stands at its top");
  const less = await app.page.evaluate<number>(room);
  assert.ok(less > 0 && less < left, `the line's page scrolls ${less}, less far than the list was, ${left}`);

  await app.page.evaluate(moves(`history.back()`));
  assert.equal(await app.page.evaluate(scrolled), left, "the list stands where it was left");

  // From the end of the list, which is further than the line's page scrolls, back to that page.
  await app.page.evaluate(moves(`location.hash = "#line-9"`));
  await app.page.evaluate(`scrollTo(0, 10)`);
  await app.page.scrollSettled();
  await app.page.evaluate(moves(`location.hash = "#all"`));
  await app.page.evaluate(`scrollTo(0, ${room})`);
  await app.page.scrollSettled();
  await app.page.evaluate(moves(`history.back()`));
  assert.deepEqual(await app.page.evaluate(`[location.hash, ${scrolled}]`), ["#line-9", 10], "the line's page stands where it was left");
  await app.page.evaluate(moves(`history.back()`));

  // The page's own way back is the way back too, and the history does not grow by it. A second press goes no further.
  await app.page.evaluate(`scrollTo(0, 300)`);
  await app.page.scrollSettled();
  await app.page.evaluate(moves(`document.querySelector(".lines a[href='#line-9']").click()`));
  const steps = await app.page.evaluate<number>(`history.length`);
  await app.page.evaluate(moves(`document.querySelector(".prosopon-shell a[href='#']").click(), document.querySelector(".prosopon-shell a[href='#']").click()`));
  assert.deepEqual(await app.page.evaluate(`[location.hash, ${scrolled}, history.length]`), ["", 300, steps], "the list stands where it was left");

  // A notice of the application's own, above the page, comes and goes while the person is away: each way back stands at
  // the line that was read, and a list left at its top stands at its top, with the notice in view.
  const line = `document.querySelectorAll(".lines .prosopon-item")[8].getBoundingClientRect().top`;
  const notice = (shown: boolean): Promise<unknown> =>
    app.page.evaluate(shown
      ? `document.body.prepend(Object.assign(document.createElement("div"), { id: "gone", textContent: "The connection is gone.", style: "height: 120px" })); true`
      : `document.getElementById("gone").remove(); true`);
  const away = async (meanwhile: () => Promise<unknown>): Promise<void> => {
    await app.page.evaluate(moves(`location.hash = "#line-9"`));
    await meanwhile();
    await app.page.evaluate(moves(`history.back()`));
  };
  for (const shown of [true, false]) {
    const at = await app.page.evaluate<number>(line);
    await away(() => notice(shown));
    assert.ok(Math.abs((await app.page.evaluate<number>(line)) - at) < 1, `the line moved as the notice ${shown ? "came" : "went"}`);
  }
  await app.page.evaluate(`scrollTo(0, 0); true`);
  await app.page.scrollSettled();
  await away(() => notice(true));
  assert.equal(await app.page.evaluate(scrolled), 0, "the list read at the top is at the top, under the notice");
  await notice(false);
  await app.page.viewport(...PHONE);
});

// What one of the page's canvases shows now, as one number for each picture that differs.
const picture = (of: 0 | 1) => `(() => {
  const box = document.querySelectorAll(".dial canvas")[${of}];
  const bytes = box.getContext("2d").getImageData(0, 0, box.width, box.height).data;
  return bytes.reduce((sum, byte) => (sum * 31 + byte) % 4294967291, 0);
})()`;
// The dial that turns for show, and the clock, which the page says is a reading.
const [show, clock] = [picture(0), picture(1)];
// The pictures have been drawn, and two more frames have passed.
const frames = `new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(() => done(true)))))`;

const addMark = async (): Promise<void> => {
  await app.page.evaluate(`document.querySelector(".prosopon-slide").focus()`);
  await app.page.press("ArrowRight");
};

app.scene("for a person who asked for less motion the dial for show stands until a mark is added, and the clock goes on", async () => {
  await app.page.navigate(`${BASE}?page=dial`);
  await app.page.waitFor(`[...document.querySelectorAll(".dial canvas")].filter(box => box.width > 0).length === 3`);
  await app.page.evaluate(frames);
  const first = await app.page.evaluate(show);
  await app.page.waitFor(`${show} !== ${first}`);
  await app.page.screenshot(join(SHOTS, "dial-1-phone.png"));

  await app.page.readerMedia("light", "reduce");
  await app.page.evaluate(frames);
  const [still, then] = [await app.page.evaluate(show), await app.page.evaluate(clock)];
  await app.page.waitFor(`${clock} !== ${then}`);
  await new Promise(done => setTimeout(done, 300));
  assert.equal(await app.page.evaluate(show), still, "the hand for show stands");
  await addMark();
  await app.page.waitFor(`document.querySelector(".prosopon-slider > :nth-child(2)").textContent === "4"`);
  await app.page.evaluate(frames);
  const four = await app.page.evaluate(show);
  assert.notEqual(four, still, "the new mark is drawn");
  await app.page.screenshot(join(SHOTS, "dial-2-reduced.png"));

  // A new colour of the look is drawn too, though nothing else has changed.
  await app.page.readerMedia("dark", "reduce");
  await app.page.evaluate(frames);
  assert.notEqual(await app.page.evaluate(show), four, "the dial takes the dark colours");
  await app.page.screenshot(join(SHOTS, "dial-3-dark.png"));
  await app.page.readerMedia("light", "no-preference");
  await app.page.viewport(...WIDE);
  await app.page.evaluate(frames);
  await app.page.screenshot(join(SHOTS, "dial-4-wide.png"));
  await app.page.viewport(...PHONE);
});

// The one at rest is the third canvas of the page. A change of it is one more draw.
const rest = draws(".dial canvas", 2);

app.scene("a picture at rest is drawn again only when what it is made from changes", async () => {
  const uncounted = await countsDraws(app.page);
  try {
    await app.page.navigate(`${BASE}?page=dial`);
    await app.page.waitFor(`[...document.querySelectorAll(".dial canvas")].filter(box => box.width > 0).length === 3`);
    await settles();
    let drawn = await app.page.evaluate<number>(rest);
    const moved = await app.page.evaluate<number>(draws(".dial canvas", 0));
    await settles();
    assert.equal(await app.page.evaluate(rest), drawn, "it stands");
    assert.ok((await app.page.evaluate<number>(draws(".dial canvas", 0))) > moved, "one that reads the time goes on");

    const drawnAgain = async (what: string, change: () => Promise<unknown>): Promise<void> => {
      await change();
      await app.page.waitFor(`${rest} > ${drawn}`);
      await settles();
      drawn = await app.page.evaluate<number>(rest);
      await settles();
      assert.equal(await app.page.evaluate(rest), drawn, `it stands after ${what}`);
    };
    await drawnAgain("new props", addMark);
    await drawnAgain("a new size", () => app.page.viewport(...WIDE));
    await app.page.viewport(...PHONE);
    await settles();
    drawn = await app.page.evaluate<number>(rest);
    // A theme that nothing but the stylesheet says.
    await drawnAgain("a new theme", () => app.page.evaluate(`document.documentElement.dataset.theme = "dark"; true`));
    await app.page.screenshot(join(SHOTS, "dial-5-theme.png"));
    await drawnAgain("the theme going", () => app.page.evaluate(`delete document.documentElement.dataset.theme; true`));
    await drawnAgain("its cell set", () => app.page.evaluate(`window.hand.set(6); true`));

    // Off the screen, none is asked, and no frame.
    await app.page.evaluate(`document.querySelector(".dial").parentElement.parentElement.style.transform = "translateY(300vh)"; true`);
    await settles();
    const [frames, dial] = [await app.page.evaluate<number>(framesAsked), await app.page.evaluate<number>(draws(".dial canvas", 0))];
    await settles();
    assert.equal(await app.page.evaluate(draws(".dial canvas", 0)), dial);
    assert.equal(await app.page.evaluate(framesAsked), frames, "a page where nothing moves has no frame loop");
    await app.page.evaluate(`document.querySelector(".dial").parentElement.parentElement.style.transform = ""; true`);
    await app.page.waitFor(`${draws(".dial canvas", 0)} > ${dial}`);
  } finally {
    await uncounted();
  }
});

app.scene("a page's way back returns to the visit nearest to it, and any other link is a new visit", async () => {
  const at = `[location.hash, document.scrollingElement.scrollTop, history.length]`;
  const back = `document.querySelector(".prosopon-shell .prosopon-button.prosopon-back").click()`;
  const scrollTo = async (top: number): Promise<void> => {
    await app.page.evaluate(`scrollTo(0, ${top})`);
    await app.page.scrollSettled();
  };
  await app.page.viewport(PHONE[0], 120);

  // The page opens at a line, so the list has no visit and the way back is a new one.
  await app.page.navigate("about:blank");
  await app.page.navigate(`${LINES}#line-9`);
  await app.page.waitFor(`${heading} === "Line 9"`);
  const opened = await app.page.evaluate<number>(`history.length`);
  await app.page.evaluate(moves(back));
  assert.deepEqual(await app.page.evaluate(at), ["", 0, opened + 1], "a list not visited before stands at its top");

  // The link to the line is a new visit, though the line is the place just before the list.
  await scrollTo(300);
  await app.page.evaluate(moves(`document.querySelector(".lines a[href='#line-9']").click()`));
  assert.deepEqual(await app.page.evaluate(at), ["#line-9", 0, opened + 2], "the line's page stands at its top");
  await app.page.evaluate(moves(back));
  assert.deepEqual(await app.page.evaluate(at), ["", 300, opened + 2], "the list stands where it was left");

  // Two lines lie between, and a second press before the first is done goes no further.
  await app.page.evaluate(moves(`document.querySelector(".lines a[href='#line-9']").click()`));
  await app.page.evaluate(moves(`location.hash = "#line-2"`));
  await app.page.evaluate(moves(`location.hash = "#line-3"`));
  await app.page.evaluate(moves(`${back}, ${back}`));
  assert.deepEqual(await app.page.evaluate(at), ["", 300, opened + 4], "the list stands where it was left");

  // From the line the page opened at, the only visit of the list is after this one.
  await app.page.evaluate(moves(`history.back()`));
  assert.equal(await app.page.evaluate(`location.hash`), "#line-9");
  await app.page.evaluate(moves(back));
  assert.deepEqual(await app.page.evaluate(at), ["", 300, opened + 4], "the list stands where it was left");
  await app.page.viewport(...PHONE);
});

const FILMS = `${BASE}?page=films`;
const videos = `[...document.querySelectorAll("video")]`;
const times = `${videos}.map((v) => v.currentTime)`;
const boxes = `[...document.querySelectorAll(".prosopon-film")].map((n) => { const { top, width, height } = n.getBoundingClientRect(); return [top, width, height]; })`;
const loaded = `${videos}.length === 2 && ${videos}.every((v) => v.readyState === 4)`;
// Goes back and answers what the first film is at once, before the browser draws a frame. The corner of its picture is
// red, green, blue and how solid it is, all 0 where there is no picture.
const backAtOnce = `(async () => {
  const ended = new Promise((done) => navigation.addEventListener("navigatesuccess", done, { once: true }));
  history.back();
  await ended;
  const video = document.querySelector("video");
  const brush = new OffscreenCanvas(1, 1).getContext("2d");
  brush.drawImage(video, 0, 0, 8, 8, 0, 0, 1, 1);
  return { time: video.currentTime, solid: brush.getImageData(0, 0, 1, 1).data[3], paused: video.paused };
})()`;
const openFilms = async (motion: "reduce" | "no-preference"): Promise<void> => {
  await app.page.readerMedia("light", motion);
  await app.page.navigate("about:blank");
  await app.page.navigate(FILMS);
};

app.scene("a film goes on from where it was when the person comes back to its page", async () => {
  await openFilms("no-preference");
  await app.page.waitFor(`${loaded} && ${times}.every((time) => time > 1.5)`);
  await app.page.screenshot(join(SHOTS, "film-2-playing.png"));

  const left = await app.page.evaluate<number>(`(window.kept = document.querySelector("video")).currentTime`);
  await app.page.evaluate(moves(`document.querySelector("a[href='#tide']").click()`));
  await app.page.waitFor(`kept.paused`);
  const out = await app.page.evaluate<number>(`kept.currentTime`);
  await app.page.waitFor(`${videos}.length === 1 && ${times}[0] > 0.4`);
  assert.equal(await app.page.evaluate(`kept.currentTime`), out, "a film out of the page stands still");

  const back = await app.page.evaluate<{ time: number; solid: number; paused: boolean }>(backAtOnce);
  assert.equal(await app.page.evaluate(`kept === document.querySelector("video")`), true, "it is the same film");
  assert.ok(back.time >= left && back.time < out + 0.5, `left at ${left}, stopped at ${out}, came back at ${back.time}`);
  assert.equal(back.solid, 255, "its first frame is not empty");
  assert.equal(back.paused, false, "it goes on");
  await app.page.screenshot(join(SHOTS, "film-7-back.png"));
  await app.page.waitFor(`${times}[0] > ${back.time}`);
});

app.scene("a place that can no longer be gone back to holds no film", async () => {
  await openFilms("no-preference");
  await app.page.waitFor(loaded);
  await app.page.evaluate(moves(`document.querySelector("a[href='#tide']").click()`));
  await app.page.waitFor(`${videos}[0]?.readyState === 4`);
  await app.page.evaluate(`void (window.kept = document.querySelector("video"))`);
  await app.page.evaluate(moves(`history.back()`));
  assert.equal(await app.page.evaluate(`kept.hasAttribute("src")`), true, "the page after this one can be gone to again");
  // Another link after going back: the browser forgets the page it cuts off.
  await app.page.evaluate(moves(`document.querySelector("a[href='#lantern']").click()`));
  assert.deepEqual(await app.page.evaluate(`[kept.hasAttribute("src"), kept.networkState]`), [false, 0], "it holds nothing");
});

// What the first film is: whether it stands, its time in hundredths, what its first press says, and its knob's.
const first = `(() => {
  const film = document.querySelector("prosopon-film");
  const [video, slider] = [film.querySelector("video"), film.querySelector("input")];
  const hundredths = (time) => Math.round(time * 100);
  return { stands: video.paused, at: hundredths(video.currentTime), press: film.querySelector("button").ariaLabel, knob: hundredths(slider.valueAsNumber) };
})()`;
// The number of the picture on the screen, of 30 a second, once nothing is on its way.
const pictures = `(async () => {
  const video = document.querySelector("video");
  const frame = () => new Promise(requestAnimationFrame);
  let last = -1, same = 0;
  while (same < 12) { await frame(); same = !video.seeking && video.currentTime === last ? same + 1 : 0; last = video.currentTime; }
  return Math.floor(last * 30 + 0.01);
})()`;
type First = { stands: boolean; at: number; press: string; knob: number };
const filmIs = (): Promise<First> => app.page.evaluate<First>(first);
const middle = (selector: string): Promise<[number, number]> =>
  app.page.evaluate(`(({ x, y, width, height }) => [x + width / 2, y + height / 2])(document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect())`);

const tapPicture = async (): Promise<void> => app.page.drag([await middle("video")], "Finger");

app.scene("a tap on the picture stops a film and another lets it go on, and it opens nothing", async () => {
  await openFilms("no-preference");
  await app.page.waitFor(`${loaded} && ${times}[0] > 0.3`);
  const place = await app.page.evaluate(boxes);
  await tapPicture();
  const stood = await filmIs();
  assert.equal(stood.stands, true);
  assert.equal(stood.press, "Play");
  await app.page.evaluate(`new Promise((done) => setTimeout(done, 400))`);
  assert.deepEqual(await filmIs(), stood, "a stopped film shows one picture");
  assert.equal(await app.page.evaluate(`${videos}[1].paused`), false, "the other goes on");
  await app.page.screenshot(join(SHOTS, "film-4-stopped.png"));
  await tapPicture();
  await app.page.waitFor(`${times}[0] > ${stood.at / 100 + 0.2}`);
  assert.equal((await filmIs()).press, "Stop");
  assert.deepEqual([await app.page.evaluate(`location.hash`), await app.page.evaluate(boxes)], ["", place], "nothing moved");
});

app.scene("a finger on the line moves through a film, and the film stays where it let go", async () => {
  await openFilms("no-preference");
  await app.page.waitFor(`${loaded} && ${times}[0] > 0.3`);
  const line = ".prosopon-film .prosopon-slide";
  const [x, y] = await middle(line);
  const knob = await app.page.evaluate<number>(`(({ x, width }) => x + 22 + (width - 44) * document.querySelector("video").currentTime / 8)(document.querySelector("${line}").getBoundingClientRect())`);
  await app.page.pointer("Down", [knob, y], "Finger");
  await app.page.pointer("Move", [(knob + x) / 2, y], "Finger");
  await app.page.pointer("Move", [x, y], "Finger");
  await app.page.waitFor(`document.querySelector("video").currentTime > 3.3`);
  const held = await filmIs();
  assert.equal(held.stands, true, "it stands under the finger");
  await app.page.pointer("Up", [x, y], "Finger");
  const after = await app.page.evaluate<number>(pictures);
  const left = await filmIs();
  assert.equal(left.stands, true);
  assert.equal(left.at, left.knob, "the knob is where the film is");
  assert.ok(Math.abs(left.at - 400) < 40, `the middle of the line is the middle of the film, not ${left.at}`);
  await app.page.evaluate(`new Promise((done) => setTimeout(done, 300))`);
  assert.equal(await app.page.evaluate(pictures), after, "it stays");
  await app.page.screenshot(join(SHOTS, "film-6-moved.png"));

  // A finger that lands on the line to scroll the page moves nothing, and a film that went goes on.
  await tapPicture();
  await app.page.waitFor(`!document.querySelector("video").paused`);
  await app.page.touch("Start", [[1, x + 60, y]]);
  for (let n = 1; n < 8; n++) await app.page.touch("Move", [[1, x + 60, y - 8 * n]]);
  await app.page.touch("End", []);
  await app.page.waitFor(`scrollY > 0 && !document.querySelector("video").paused`);
  const on = await filmIs();
  assert.ok(on.at < 560, `it is not at the finger, but at ${on.at}`);

  // Past both ends.
  for (const [to, end] of [[2000, 800], [-2000, 0]] as const) {
    await app.page.evaluate(`((e) => { e.value = ${to}; e.dispatchEvent(new Event("input", { bubbles: true })) })(document.querySelector("${line}"))`);
    await app.page.evaluate(pictures);
    assert.ok(Math.abs((await filmIs()).at - end) < 2, `it stands at the end, ${end}`);
  }
});

app.scene("a film goes one picture on and one back, by its presses and by the arrows they show", async () => {
  await app.page.viewport(...WIDE);
  await openFilms("no-preference");
  await app.page.waitFor(`${loaded} && ${times}[0] > 1`);
  const press = (says: string): Promise<void> => app.page.click(`[aria-label="${says}"]`);
  await press("One picture forward");
  const at = await app.page.evaluate<number>(pictures);
  assert.equal((await filmIs()).stands, true, "a step stops it");
  const ways: readonly [() => Promise<void>, number][] = [
    [() => press("One picture forward"), 1],
    [() => press("One picture back"), 0],
    [() => press("One picture back"), -1],
    [() => app.page.press("ArrowRight"), 0],
    [() => app.page.press("ArrowLeft"), -1],
    [async () => { for (let n = 0; n < 5; n++) await app.page.press("ArrowRight"); }, 4],
  ];
  for (const [move, by] of ways) {
    await move();
    assert.equal(await app.page.evaluate(pictures), at + by);
  }
  // The line's own keys are the same.
  await app.page.evaluate(`document.querySelector(".prosopon-film .prosopon-slide").focus()`);
  await app.page.press("ArrowRight");
  assert.equal(await app.page.evaluate(pictures), at + 5);
  await app.page.press(" ");
  await app.page.waitFor(`!document.querySelector("video").paused`);
  await app.page.press(" ");
  assert.equal((await filmIs()).stands, true, "Space stops it and lets it go");
  // Out of the film the keys are the page's.
  const stood = await filmIs();
  await app.page.evaluate(`document.activeElement.blur()`);
  await app.page.press("ArrowRight");
  await app.page.evaluate(pictures);
  assert.deepEqual(await filmIs(), stood);
  await app.page.viewport(...PHONE);
});

app.scene("a film fills the screen, where it can go slowly, and is stopped and slow when the person comes back to it", async () => {
  await openFilms("no-preference");
  await app.page.waitFor(`${loaded} && ${times}[0] > 0.5`);
  const shows = `getComputedStyle(document.querySelector("[aria-label='Slow']")).display !== "none"`;
  assert.equal(await app.page.evaluate(shows), false, "in a list on a phone the line has the room");
  await app.page.click(`[aria-label="Whole screen"]`);
  await app.page.waitFor(`document.fullscreenElement !== null && document.querySelector("[aria-label='Leave the whole screen']") !== null`);
  await app.page.click(`[aria-label="Slow"]`);
  assert.equal(await app.page.evaluate(`document.querySelector("video").playbackRate`), 0.25);
  await app.page.screenshot(join(SHOTS, "film-9-whole.png"));
  await tapPicture();
  await app.page.click(`[aria-label="Leave the whole screen"]`);
  await app.page.waitFor(`document.fullscreenElement === null`);
  assert.equal(await app.page.evaluate(shows), true, "a slow film says so");
  const left = await filmIs();
  assert.equal(left.stands, true);

  await app.page.evaluate(moves(`document.querySelector("a[href='#tide']").click()`));
  await app.page.waitFor(`${videos}.length === 1`);
  await app.page.evaluate(moves(`history.back()`));
  await app.page.evaluate(pictures);
  assert.deepEqual(await filmIs(), left, "it stands where it stood");
  assert.equal(await app.page.evaluate(`document.querySelector("video").playbackRate`), 0.25);
});

app.scene("where the browser gives no part of a page the screen, a film fills the window", async () => {
  await openFilms("no-preference");
  await app.page.waitFor(loaded);
  const place = await app.page.evaluate(boxes);
  await app.page.evaluate(`Object.defineProperty(document, "fullscreenEnabled", { value: false }) && 0`);
  const room = `(({ x, y, width, height }) => [x, y, width, height])(document.querySelector("prosopon-film").getBoundingClientRect())`;
  const [inPage, window] = [await app.page.evaluate(room), await app.page.evaluate(`[0, 0, innerWidth, innerHeight]`)];
  for (const leave of [() => app.page.click(`[aria-label="Leave the whole screen"]`), () => app.page.press("Escape")]) {
    await app.page.click(`[aria-label="Whole screen"]`);
    assert.deepEqual(await app.page.evaluate(room), window);
    await leave();
    await app.page.waitFor(`!document.querySelector("prosopon-film").hasAttribute("popover")`);
    assert.deepEqual([await app.page.evaluate(room), await app.page.evaluate(boxes)], [inPage, place], "it is in its place again");
  }
});

app.scene("for a person who asked for less motion a film stands at its first picture until they let it go", async () => {
  await openFilms("reduce");
  await app.page.waitFor(loaded);
  const [before, place] = [await app.page.evaluate(times), await app.page.evaluate(boxes)];
  await app.page.evaluate(`new Promise((done) => setTimeout(done, 400))`);
  assert.deepEqual(await app.page.evaluate(times), before, "both stand");
  await app.page.screenshot(join(SHOTS, "film-3-less-motion.png"));

  await app.page.click(`[aria-label="Play"]`);
  await app.page.waitFor(`${times}[0] > 0.6`);
  assert.equal(await app.page.evaluate(`${videos}[1].paused`), true, "the other one stands still");
  assert.deepEqual(await app.page.evaluate(boxes), place);
});

app.scene("a film has its shape before it loads, and one that is refused says so there", async () => {
  await app.page.holdRequests([".mp4"]);
  await openFilms("no-preference");
  await app.page.untilHeld(1);
  await app.page.waitFor(`${videos}.length === 2`);
  const shape = await app.page.evaluate<[number, number, number][]>(boxes);
  const shown = await app.page.evaluate<number[]>(`[...document.querySelectorAll(".prosopon-film-picture")].map((n) => Math.round(100 * n.clientWidth / n.clientHeight))`);
  assert.deepEqual(shown, [178, 80]);
  assert.equal(await app.page.evaluate(`document.querySelector(".prosopon-film .prosopon-slide").disabled`), true, "there is nothing to move through yet");
  await app.page.screenshot(join(SHOTS, "film-1-before.png"));

  await app.page.failRequests([".mp4"]);
  await openFilms("no-preference");
  await app.page.waitFor(`document.querySelectorAll(".prosopon-film-refused").length === 2`);
  assert.equal(await app.page.evaluate(`document.querySelector(".prosopon-film-refused").textContent`), "This film did not load: The tide comes in");
  assert.deepEqual(await app.page.evaluate(boxes), shape, "nothing moved");
  await app.page.screenshot(join(SHOTS, "film-5-refused.png"));
  await app.page.resumeRequests();

  // Coming back to a refused film asks for it again.
  await app.page.evaluate(moves(`document.querySelector("a[href='#tide']").click()`));
  await app.page.evaluate(moves(`history.back()`));
  await app.page.waitFor(loaded);
  assert.deepEqual(await app.page.evaluate(boxes), shape, "nor when it came");
});

app.scene("a film that is left while it loads stops loading, and loads when the person comes back", async () => {
  const release = await app.page.holdRequests([".mp4"]);
  await openFilms("no-preference");
  await app.page.untilHeld(1);
  await app.page.waitFor(`${videos}.length === 2`);
  await app.page.evaluate(`void (window.kept = document.querySelector("video"))`);
  await app.page.evaluate(moves(`document.querySelector("a[href='#tide']").click()`));
  assert.deepEqual(await app.page.evaluate(`[kept.hasAttribute("src"), kept.networkState]`), [false, 0], "it asks for nothing");
  await app.page.evaluate(moves(`history.back()`));
  await release();
  await app.page.waitFor(`${loaded} && ${times}.every((time) => time > 0.4)`);
  assert.equal(await app.page.evaluate(`kept === document.querySelector("video")`), true, "it is the same film");
  await app.page.viewport(...WIDE);
  await app.page.evaluate(frames);
  await app.page.screenshot(join(SHOTS, "film-8-wide.png"));
  await app.page.viewport(...PHONE);
});

// The Talk page keeps a message on the device and posts it in one step. `?answer=held` answers no post until the scene
// does, so these scenes hold a post for as long as they look.
const TALK = `${BASE}?page=talk&answer=held`
const send = `document.querySelector(".prosopon-write button")`;
const bubbles = `[...document.querySelectorAll(".prosopon-message")].map((m) => m.innerText.replace(/\\s+/g, " ").trim().replace(/^.*?You /, ""))`;
const posted = `window.posts.map((p) => p.body)`;
const free = `${send}.getAttribute("aria-busy") === null`;

// A write of another tab that has not ended, which every write of the page waits behind, as a slow disk would make it.
const holdDevice = `new Promise((held) => {
  const opening = indexedDB.open("kept example-talk-ada");
  opening.onsuccess = () => {
    const tx = opening.result.transaction(["things", "mark"], "readwrite");
    let going = true;
    const spin = () => { if (going) tx.objectStore("mark").count().onsuccess = spin; };
    spin();
    window.release = () => { going = false; opening.result.close(); };
    held();
  };
})`;

async function say(words: string): Promise<void> {
  await app.page.type(`[data-field="write"]`, words);
  // Twice in one task, as a double tap is.
  await app.page.evaluate(`(() => { const b = ${send}; b.click(); b.click(); })()`);
}

app.scene("two messages are sent while the first post is held, each once, and answered in the other order", async () => {
  await app.page.navigate(TALK);
  await app.page.waitFor(`${send} !== null`);
  await app.page.screenshot(join(SHOTS, "talk-1-before.png"));

  await app.page.evaluate(holdDevice);
  await say("First message");
  assert.equal(await app.page.evaluate(`${send}.getAttribute("aria-busy")`), "true", "the press waits for the keep");
  await app.page.screenshot(join(SHOTS, "talk-2-just-tapped.png"));

  await app.page.evaluate(`window.release()`);
  await app.page.waitFor(free);
  await app.page.waitFor(`${bubbles}[0].includes("Sending…")`);
  await app.page.screenshot(join(SHOTS, "talk-3-kept-post-held.png"));

  await say("Second message");
  await app.page.waitFor(free);
  assert.deepEqual(await app.page.evaluate(posted), ["First message", "Second message"], "each message is posted once, and the second while the first is held");
  await app.page.screenshot(join(SHOTS, "talk-4-second-sent.png"));

  await app.page.evaluate(`window.posts[1].answer("done")`);
  await app.page.evaluate(`window.posts[0].answer("refused")`);
  await app.page.waitFor(`${bubbles}[0].includes("Not sent.")`);
  assert.deepEqual(await app.page.evaluate(bubbles), ["First message Not sent. Try again", "Second message"]);
  await app.page.screenshot(join(SHOTS, "talk-5-refused.png"));

  await app.page.clickNode(`[...document.querySelectorAll(".prosopon-message button")][0]`);
  await app.page.waitFor(`window.posts.length === 3`);
  await app.page.evaluate(`window.posts[2].answer("done")`);
  await app.page.waitFor(`${bubbles}[0] === "First message"`);
  await app.page.screenshot(join(SHOTS, "talk-6-done.png"));
});

app.scene("a message the device does not keep says so while it is being sent, and one the network loses says it was not", async () => {
  await app.page.navigate(TALK);
  await app.page.waitFor(`${send} !== null`);
  await app.page.evaluate(`IDBObjectStore.prototype.put = () => { throw new DOMException("full", "QuotaExceededError") }`);
  await say("Kept nowhere");
  await app.page.waitFor(`${bubbles}[0].includes("Not kept on this device.")`);
  await app.page.waitFor(free);
  await app.page.screenshot(join(SHOTS, "talk-7-not-kept.png"));
  await app.page.evaluate(`window.posts[0].answer("unreached")`);
  await app.page.waitFor(`${bubbles}[0].includes("Not sent.")`);
  await app.page.screenshot(join(SHOTS, "talk-8-unreached.png"));
});

// The Answers page is a talk whose messages hold steps, a table, a picture, a question and an answer that is being
// written. `?answer=held` answers no post and writes no word until the scene does.
const ANSWERS = `${BASE}?page=answers&answer=held`;
const message = (n: number): string => `document.querySelectorAll(".prosopon-message")[${n}]`;
const pressIn = (n: number, label: string): string => `[...${message(n)}.querySelectorAll("button")].find((b) => b.textContent.includes("${label}"))`;
const bubble = `${message(5)}.querySelector(".prosopon-bubble")`;
const writes = (piece: string): string => `window.writers[0].says(${piece})`;
const ended = `document.documentElement.scrollHeight - innerHeight - scrollY < 2`;

const openAnswers = async (): Promise<void> => {
  await app.page.navigate(ANSWERS);
  await app.page.waitFor(`document.querySelectorAll(".prosopon-message").length === 5 && document.querySelector("img").complete`);
  // The page opens at the end of the talk. It goes there in the frame after the picture has its height.
  await app.page.waitFor(ended);
};

app.scene("a question in a talk takes one of its two acts, also after a refusal, and the messages beside it are left alone", async () => {
  await openAnswers();
  await app.page.screenshot(join(SHOTS, "answers-1-before.png"));
  await app.page.evaluate(`void (window.others = [0, 1, 2, 4].map((n) => document.querySelectorAll(".prosopon-message")[n].outerHTML))`);

  await app.page.clickNode(pressIn(3, "Change it"));
  await app.page.waitFor(`${pressIn(3, "Change it")}.getAttribute("aria-busy") === "true"`);
  assert.equal(await app.page.evaluate(`${message(3)}.querySelectorAll("button").length`), 1, "the other act cannot be taken while one is on its way");
  await app.page.screenshot(join(SHOTS, "answers-2-choice-on-its-way.png"));
  await app.page.evaluate(`window.posts[0].answer("refused")`);
  await app.page.waitFor(`${message(3)}.innerText.includes("Not sent. Choose again.")`);
  await app.page.screenshot(join(SHOTS, "answers-3-choice-refused.png"));

  await app.page.clickNode(pressIn(3, "Leave it"));
  await app.page.waitFor(`window.posts.length === 2`);
  await app.page.evaluate(`window.posts[1].answer("unreached")`);
  await app.page.waitFor(`${message(3)}.innerText.includes("The answer did not come.")`);
  assert.equal(await app.page.evaluate(`${message(3)}.querySelectorAll("button").length`), 1, "the choice that may have been taken is the only one to send again");
  await app.page.screenshot(join(SHOTS, "answers-3-choice-unheard.png"));

  await app.page.clickNode(pressIn(3, "Leave it"));
  await app.page.waitFor(`window.posts.length === 3`);
  await app.page.evaluate(`window.posts[2].answer("done")`);
  await app.page.waitFor(`${message(3)}.innerText.includes("You left it as it was.")`);
  assert.deepEqual(await app.page.evaluate(posted), ["change", "leave", "leave"]);
  assert.equal(await app.page.evaluate(`others.every((was, i) => was === document.querySelectorAll(".prosopon-message")[[0, 1, 2, 4][i]].outerHTML)`), true, "no other message was drawn otherwise");
  await app.page.screenshot(join(SHOTS, "answers-4-choice-done.png"));
});

app.scene("steps open where they stand, and a wide table scrolls alone in its bubble", async () => {
  await openAnswers();
  await app.page.evaluate(`scrollTo(0, 0)`);
  const top = `${pressIn(1, "2 steps")}.getBoundingClientRect().top`;
  const before = await app.page.evaluate(top);
  await app.page.clickNode(pressIn(1, "2 steps"));
  await app.page.waitFor(`${message(1)}.innerText.includes("Halved each amount")`);
  assert.equal(await app.page.evaluate(top), before);
  await app.page.screenshot(join(SHOTS, "answers-5-steps-open.png"));
  const table = `document.querySelector(".amounts")`;
  const sideways = `(() => { const b = ${message(1)}.querySelector(".prosopon-bubble"); return [document.documentElement.scrollWidth === innerWidth, b.scrollWidth === b.clientWidth] })()`;
  assert.deepEqual(await app.page.evaluate(sideways), [true, true]);
  assert.equal(await app.page.evaluate(`(${table}.scrollLeft = 1000, ${table}.scrollLeft > 0)`), true);
  await app.page.screenshot(join(SHOTS, "answers-6-table-scrolled.png"));
});

app.scene("an answer is written with its end in view, and what the person asks next stops it", async () => {
  await openAnswers();
  await app.page.clickNode(pressIn(4, "Try again"));
  await app.page.waitFor(`window.posts.length === 1`);
  await app.page.screenshot(join(SHOTS, "answers-7-asked.png"));
  await app.page.evaluate(`window.posts[0].answer("done")`);
  await app.page.waitFor(`${message(5)} !== undefined && window.writers.length === 1`);
  await app.page.screenshot(join(SHOTS, "answers-8-writing.png"));
  await app.page.type(`[data-field="write"]`, "And honey?");
  for (const words of ["Yes. Take 250 ml of it, ", "and warm it slowly, because oat milk catches sooner than cow’s milk does. ", "Stir until the oats are soft."]) {
    await app.page.evaluate(writes(`{ type: "More", words: "${words}" }`));
    await app.page.waitFor(`${bubble}.innerText.includes("${words.trim()}")`);
    assert.equal(await app.page.evaluate(ended), true, "the end of the talk stays in view");
  }
  assert.equal(await app.page.evaluate(`${bubble}.getAttribute("aria-busy")`), "true");
  assert.equal(await app.page.evaluate(`document.querySelector(".prosopon-toast.standing")`), null, "nothing waits behind a notice");
  await app.page.screenshot(join(SHOTS, "answers-9-more-written.png"));
  await app.page.evaluate(writes(`{ type: "End" }`));
  await app.page.waitFor(`${bubble}.getAttribute("aria-busy") === null`);
  await app.page.screenshot(join(SHOTS, "answers-10-written.png"));
  await app.page.evaluate(`${send}.click()`);
  await app.page.waitFor(`window.posts.length === 2`);
  assert.deepEqual(await app.page.evaluate(posted), ["Can I take oat milk?", "And honey?"]);

  await app.page.evaluate(`window.posts[1].answer("done")`);
  await app.page.waitFor(`window.writers.length === 2`);
  await app.page.evaluate(`window.writers[1].says({ type: "More", words: "A spoon of it" })`);
  await app.page.waitFor(`${message(7)}.innerText.includes("A spoon of it")`);
  await app.page.type(`[data-field="write"]`, "And salt?");
  await app.page.evaluate(`${send}.click()`);
  await app.page.waitFor(`window.posts.length === 3 && ${message(7)}.innerText.includes("The answer stopped here.")`);
  await app.page.evaluate(`window.writers[1].says({ type: "More", words: " and no more" })`);
  await app.page.evaluate(`window.posts[2].answer("done")`);
  await app.page.waitFor(`window.writers.length === 3`);
  assert.equal(await app.page.evaluate(`${message(7)}.innerText.includes("no more")`), false, "a stopped answer takes no late piece");
  assert.equal(await app.page.evaluate(`document.querySelectorAll('.prosopon-bubble[aria-busy="true"]').length`), 1, "one answer is written at a time");
});

app.scene("an answer that stops before its end says so and keeps what was written", async () => {
  await openAnswers();
  await app.page.clickNode(pressIn(4, "Try again"));
  await app.page.waitFor(`window.posts.length === 1`);
  await app.page.evaluate(`window.posts[0].answer("done")`);
  await app.page.waitFor(`window.writers.length === 1`);
  await app.page.evaluate(writes(`{ type: "More", words: "Yes. Take 250 ml" }`));
  await app.page.evaluate(`window.writers[0].lost()`);
  await app.page.waitFor(`${bubble}.innerText.includes("The answer stopped here.")`);
  assert.equal(await app.page.evaluate(`${bubble}.innerText.includes("Yes. Take 250 ml") && ${bubble}.getAttribute("aria-busy") === null`), true);
  await app.page.screenshot(join(SHOTS, "answers-11-stopped.png"));
  await app.page.viewport(...WIDE);
  await app.page.evaluate(frames);
  await app.page.screenshot(join(SHOTS, "answers-12-wide.png"));
  await app.page.viewport(...PHONE);
});

// The tally over the tasks: two programs in one tab, whose store one worker holds (`?page=tally`).
const TALLY = `${BASE}?page=tally`;
const tallied = (n: number): string => `document.querySelector(".tally")?.textContent === "Tasks added: ${n}" && document.querySelector(".added")?.textContent === "Tasks added: ${n}"`;
const titled = (title: string): string => `[...document.querySelectorAll(".tasks li")].filter((row) => row.innerText.includes(${JSON.stringify(title)})).length`;
const atOffice = (n: number): string => `JSON.parse(window.office.get("/office/added")) === ${n}`;
const ends = `void window.worker.dispatchEvent(new ErrorEvent("error"))`;

async function atTheTally(answer = ""): Promise<void> {
  await forgets();
  await app.page.navigate(`${TALLY}${answer}`);
}

app.scene("two pages over one worker count and list what one of them writes", async () => {
  await atTheTally();
  await app.page.waitFor(tallied(2));
  await app.page.screenshot(join(SHOTS, "tally-1-opened.png"));
  await app.page.click(".addtask");
  assert.equal(await app.page.evaluate(titled("Task 3")), 1, "it shows at once");
  await app.page.waitFor(tallied(3));
  await app.page.waitFor(atOffice(3));
  await app.page.waitFor(`document.getAnimations().length === 0`);
  await app.page.screenshot(join(SHOTS, "tally-2-added.png"));
});

app.scene("a worker that ends in the middle of a tap is started again, and the write is there once", async () => {
  await atTheTally();
  await app.page.waitFor(tallied(2));
  await app.page.evaluate(`(() => { window.before = window.worker; document.querySelector(".addtask").click(); })()`);
  await app.page.evaluate(ends);
  assert.equal(await app.page.evaluate(titled("Task 3")), 1, "the page has it while there is no worker");
  await app.page.screenshot(join(SHOTS, "tally-3-ended.png"));
  await app.page.waitFor(`window.worker !== window.before`);
  await app.page.waitFor(atOffice(3));
  await app.page.waitFor(tallied(3));
  assert.equal(await app.page.evaluate(titled("Task 3")), 1, "and once after another began");
  await app.page.screenshot(join(SHOTS, "tally-4-began-again.png"));
});

app.scene("a write that the store refuses shows the store's words in a page over a worker", async () => {
  await atTheTally();
  await app.page.waitFor(tallied(2));
  await app.page.clickNode(`document.querySelectorAll(".prosopon-item-press")[1]`);
  await app.page.waitFor(`${states}[1] === "Needs a second person"`);
  await app.page.screenshot(join(SHOTS, "tally-6-refused.png"));
});

app.scene("both pages open without a network with what they showed last", async () => {
  await atTheTally();
  await app.page.waitFor(tallied(2));
  await app.page.click(".addtask");
  await app.page.waitFor(tallied(3));
  await app.page.waitFor(atOffice(3));
  await app.page.evaluate(`new Promise((done) => setTimeout(done, 300))`);
  await app.page.navigate(`${TALLY}&answer=offline`);
  await app.page.waitFor(`${titled("Task 3")} === 1`);
  await app.page.waitFor(tallied(3));
  await app.page.screenshot(join(SHOTS, "tally-5-no-network.png"));
});

app.scene("a page over a worker that knows nothing yet does not say that there are no tasks", async () => {
  await atTheTally("&answer=offline");
  await app.page.waitFor(words("Loading…"));
  await app.page.evaluate(`new Promise((done) => setTimeout(done, 1500))`);
  assert.equal(await app.page.evaluate(words("Loading…")), true);
  assert.equal(await app.page.evaluate(`document.querySelector(".addtask")`), null, "a new task is named by how many there are");
  await app.page.screenshot(join(SHOTS, "tally-7-nothing-known.png"));
});

// The Desk page. Its desk starts again at each load and has only what it asks for, so each load is also a desk that came
// back without the answers; the device has them.
const DESK = `${BASE}?page=desk`;
const RENT = "Rent for May";
const words = (text: string): string => `document.querySelector("#root").innerText.includes(${JSON.stringify(text)})`;
const yes = `[...document.querySelectorAll("#root button")].find((b) => b.textContent.trim() === "Yes")`;
const rentAt = (amount: number): Promise<unknown> => app.page.evaluate(`void window.desk.asks(${JSON.stringify(RENT)}, ${amount}, Date.now())`);

/** The Desk page as a phone that never opened it has it, and with the desk answering as `answer` says. */
async function atTheDesk(answer = ""): Promise<void> {
  await forgets();
  await app.page.navigate(`${DESK}${answer}`);
}

const shows = (name: string): Promise<void> => app.page.screenshot(join(SHOTS, `desk-${name}.png`));

app.scene("an answer shows at once, and a new load of the page has it", async () => {
  await atTheDesk();
  await app.page.waitFor(words(RENT));
  await shows("1-asked");
  await app.page.clickNode(yes);
  assert.equal(await app.page.evaluate(words("You said yes")), true, "it shows at once");
  await shows("2-just-answered");
  await app.page.reload();
  await app.page.waitFor(words("You said yes"));
  await shows("3-loaded-again");
});

app.scene("an answer over an old amount is refused in words, and a new one is taken", async () => {
  await atTheDesk();
  await app.page.waitFor(words(RENT));
  await rentAt(1500);
  await app.page.clickNode(yes);
  await app.page.waitFor(words("The amount is 1500 now."));
  await shows("4-refused");
  await app.page.clickNode(yes);
  await app.page.waitFor(words("You said yes"));
  await shows("5-answered-again");
});

app.scene("a page that opens without a network shows what it showed last, with the answers over it", async () => {
  await atTheDesk();
  await app.page.waitFor(words(RENT));
  await app.page.clickNode(yes);
  await app.page.waitFor(words("You said yes"));
  // The answer shows some milliseconds before the device has it.
  await app.page.evaluate(`new Promise((done) => setTimeout(done, 300))`);
  await app.page.navigate(`${DESK}&answer=offline`);
  await app.page.waitFor(words("You said yes"));
  await app.page.clickNode(yes);
  await app.page.waitFor(words("Offline. Your changes are kept on this device and go when the connection is back."));
  assert.equal(await app.page.evaluate(`${yes} === undefined`), true, "both are answered");
  await shows("6-no-network");
});

app.scene("a device that nobody admitted reads the desk's words", async () => {
  await atTheDesk();
  await app.page.waitFor(words(RENT));
  await app.page.navigate(`${DESK}&answer=unknown`);
  await app.page.waitFor(words(RENT));
  await app.page.clickNode(yes);
  await app.page.waitFor(words("The desk does not know this device yet."));
  assert.equal(await app.page.evaluate(words("You said yes")), true, "the answer still shows");
  await shows("7-not-admitted");
});

const NO_KEY = `crypto.subtle.generateKey = () => Promise.reject(new DOMException("no Ed25519", "NotSupportedError"))`;

app.scene("a browser that can make no key says so before the person answers anything", async () => {
  const without = await app.page.beforeEveryDocument(NO_KEY);
  await atTheDesk();
  await app.page.waitFor(words("This browser cannot sign what you write."));
  assert.equal(await app.page.evaluate(`document.querySelector("#root button")`), null);
  await shows("10-no-key");
  await without();
});

app.scene("a device that has no room for its key says so before the person answers anything", async () => {
  const full = await app.page.beforeEveryDocument(`{
    const put = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = function (value, key) {
      if (value.secret instanceof CryptoKey) throw new DOMException("full", "QuotaExceededError");
      return put.call(this, value, key);
    };
  }`);
  await atTheDesk();
  await app.page.waitFor(words("This device has no room for the key that signs what you write."));
  assert.equal(await app.page.evaluate(`document.querySelector("#root button")`), null);
  await shows("11-no-room-for-the-key");
  await full();
});

app.scene("a device that cannot keep an answer says so", async () => {
  await atTheDesk("&answer=drops");
  await app.page.waitFor(words(RENT));
  await app.page.evaluate(`IDBObjectStore.prototype.put = () => { throw new DOMException("full", "QuotaExceededError") }`);
  await app.page.clickNode(yes);
  await app.page.waitFor(words("Not kept: this device has no room left."));
  await shows("8-not-kept");
});

/** Has the desk of `tab` write down what is posted to it. */
const listens = (tab: Page): Promise<unknown> => tab.evaluate(`{
  const send = desk.send.bind(desk);
  window.posted = [];
  desk.send = (phone, letter) => (posted.push(letter), send(phone, letter));
}`);
const answersAt = (tab: Page): Promise<number> => tab.evaluate(`posted.filter((letter) => letter.includes("Answers(")).length`);
const undo = `[...document.querySelectorAll("button")].find((b) => b.checkVisibility() && b.textContent.trim() === "Undo")`;
/** An answer waits for ten seconds. */
const waits = (ms = 11_000): Promise<void> => new Promise((done) => setTimeout(done, ms));

app.scene("an answer that is taken back in time never reaches the desk", async () => {
  await atTheDesk();
  await app.page.waitFor(words(RENT));
  await listens(app.page);
  await app.page.clickNode(yes);
  await app.page.waitFor(undo);
  await app.page.clickNode(undo);
  await app.page.waitFor(`!${words("You said yes")}`);
  await app.page.waitFor(`${undo} === undefined`);
  await shows("9-taken-back");
  await waits();
  assert.equal(await answersAt(app.page), 0);
  await app.page.reload();
  await app.page.waitFor(words(RENT));
  assert.equal(await app.page.evaluate(words("You said yes")), false, "the device has it no more");
});

app.scene("two answers in a row can both be taken back, the later one first", async () => {
  const answered = `document.querySelector("#root").innerText.split("You said yes").length - 1`;
  await atTheDesk();
  await app.page.waitFor(words(RENT));
  await listens(app.page);
  await app.page.clickNode(yes);
  await app.page.waitFor(`${answered} === 1`);
  await app.page.clickNode(yes);
  await app.page.waitFor(`${answered} === 2`);
  await shows("13-two-answers");
  await app.page.clickNode(undo);
  await app.page.waitFor(`${answered} === 1`);
  await app.page.waitFor(undo);
  await shows("14-the-first-can-still-be-taken-back");
  await app.page.clickNode(undo);
  await app.page.waitFor(`${answered} === 0`);
  await waits();
  assert.equal(await answersAt(app.page), 0);
});

app.scene("a double tap on Undo takes back the later of two answers and not the other", async () => {
  const answered = `document.querySelector("#root").innerText.split("You said yes").length - 1`;
  await atTheDesk();
  await app.page.waitFor(words(RENT));
  await listens(app.page);
  await app.page.clickNode(yes);
  await app.page.waitFor(`${answered} === 1`);
  await app.page.clickNode(yes);
  await app.page.waitFor(`${answered} === 2`);
  await app.page.waitFor(undo);
  await stands();
  const at = await app.page.evaluate<[number, number]>(`(() => { const r = (${undo}).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  for (const step of ["Down", "Up", "Down", "Up"] as const) await app.page.pointer(step, at, "Finger");
  await app.page.waitFor("posted.some((letter) => letter.includes('Answers('))");
  assert.equal(await app.page.evaluate(answered), 1);
});

app.scene("an answer goes to the desk when its wait is over, and then nobody offers to take it back", async () => {
  await atTheDesk();
  await app.page.waitFor(words(RENT));
  await listens(app.page);
  await app.page.clickNode(yes);
  await app.page.waitFor(undo);
  assert.equal(await answersAt(app.page), 0);
  await app.page.waitFor("posted.some((letter) => letter.includes('Answers('))");
  await app.page.waitFor(`${undo} === undefined`);
  assert.equal(await app.page.evaluate(words("You said yes")), true);
  await shows("12-gone-out");
});

app.scene("an answer can be taken back in another tab of the device", async () => {
  await atTheDesk();
  await app.page.waitFor(words(RENT));
  const other = await app.tab();
  await other.navigate(DESK);
  await other.waitFor(words(RENT));
  await listens(app.page);
  await listens(other);
  await app.page.clickNode(yes);
  await other.waitFor(words("You said yes"));
  await other.waitFor(undo);
  await other.clickNode(undo);
  await app.page.waitFor(`!${words("You said yes")}`);
  await app.page.waitFor(`${undo} === undefined`);
  await waits();
  assert.deepEqual([await answersAt(app.page), await answersAt(other)], [0, 0]);
  await other.close();
});
