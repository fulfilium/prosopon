/**
 * The Prosopon example application, built and served with no deployment behind it (`web/run.sh`), in a
 * browser: the counter counts and its block is filled by the page's port, a new row takes the focus, and each row keeps
 * its words when the rows are moved.
 */

import assert from "node:assert/strict";
import { join } from "node:path";
import { PHONE, SHOTS, serve, suite } from "./harness";

const app = await suite("example", PHONE);
const BASE = await serve("example");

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

  await app.page.clickNode(`document.querySelectorAll(".row .down")[0]`);
  await app.page.waitFor(`document.querySelector("[data-field]")?.dataset.field === "row-1"`);
  assert.deepEqual(await app.page.evaluate(fields), [["row-1", "second words"], ["row-0", "first words"]], "each row kept its words and moved with its field");
});

// The pictures a reviewer reads (the CI run uploads them): the counter's button before a press, just after it, once the
// wait has passed 300 ms, and after the answer; and the page after a refused one.
const spinner = `getComputedStyle(document.querySelector(".increment"), "::after").opacity`;
const busy = `document.querySelector(".increment")?.getAttribute("aria-busy")`;

app.scene("the counter's button is busy from its press until its answer, and shows a spinner past 300 ms", async () => {
  await app.page.navigate(`${BASE}?answer=slow`);
  // The clock's tick comes first and waits behind "1 update", and the first answer behind it.
  await app.page.waitFor(`document.querySelector(".standing") !== null`);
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
  // The answer to the person's own press took the waiting readings with it, in order, and the line went.
  assert.equal(await app.page.evaluate(`document.querySelector(".standing")`), null);
  await app.page.screenshot(join(SHOTS, "busy-4-done.png"));
});

app.scene("a refused answer clears the mark and the program says why", async () => {
  await app.page.navigate(`${BASE}?answer=refused`);
  await app.page.click(".increment");
  await app.page.waitFor(`document.querySelector(".toast") !== null`);
  await app.page.waitFor(`${busy} === null`);
  await app.page.screenshot(join(SHOTS, "busy-5-refused.png"));
});

// A reading inside the window waits: nothing on the page moves until the person asks for it.
const tops = `[...document.querySelectorAll(".line")].slice(0, 2).map((n) => n.getBoundingClientRect().top)`;
const lines = `document.querySelectorAll(".line").length`;

app.scene("a reading inside the window waits behind one update, and Show applies it with the first row where it was", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`${lines} === 12`);
  const before = await app.page.evaluate(tops);
  await app.page.screenshot(join(SHOTS, "still-1-before.png"));

  await app.page.waitFor(`document.querySelector(".standing span")?.textContent === "1 update"`);
  assert.equal(await app.page.evaluate(lines), 12, "the reading has not reached the page");
  assert.deepEqual(await app.page.evaluate(tops), before, "nothing moved");
  await app.page.screenshot(join(SHOTS, "still-2-waiting.png"));

  await app.page.click(".standing button");
  await app.page.waitFor(`${lines} === 13`);
  assert.equal(await app.page.evaluate(`document.querySelector(".standing")`), null, "the line goes with the reading");
  assert.deepEqual(await app.page.evaluate(tops), before, "the first row kept its top");
  await app.page.screenshot(join(SHOTS, "still-3-after.png"));
});

// The person's own answers apply at once: the box refuses the second task after a moment, and the refusal shows with no
// "update" line, while the timer's reading that follows still waits behind one.
const states = `[...document.querySelectorAll(".task .state")].map((n) => n.textContent)`;

app.scene("a refused act shows at once, with no update line, while a timer reading still waits", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`${states}.length === 2`);
  assert.deepEqual(await app.page.evaluate(states), ["Open", "Open"], "the first frame of the tasks applied at once");
  await app.page.screenshot(join(SHOTS, "refused-1-before.png"));

  await app.page.clickNode(`document.querySelectorAll(".task .press")[1]`);
  await app.page.waitFor(`${states}[1] === "Sending…"`);
  await app.page.screenshot(join(SHOTS, "refused-2-sending.png"));
  await app.page.waitFor(`${states}[1] === "Refused: Needs a second person"`);
  assert.equal(await app.page.evaluate(`document.querySelector(".standing")`), null, "the refusal came with no update line");
  await app.page.screenshot(join(SHOTS, "refused-3-refused.png"));

  await app.page.waitFor(`document.querySelector(".standing span")?.textContent === "1 update"`);
  assert.deepEqual(await app.page.evaluate(states), ["Open", "Refused: Needs a second person"], "the refusal stays while the timer's reading waits");
  await app.page.screenshot(join(SHOTS, "refused-4-timer-waits.png"));
});
