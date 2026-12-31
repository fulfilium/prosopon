/**
 * The deck, built and served with no deployment behind it (`web/run.sh slides`), in a browser: it opens on the first
 * slide, drawn as the SVG of the Typst deck's first page; `p` shows the presenter's view with the slide's notes, the
 * next page and the count; next shows the page the presenter showed as next; a tap on the right half goes forward and the
 * left arrow back; `?` lists what can be done, and a key that can do nothing says why; and the address holds the slide
 * through a reload. A deck the address names has its place in the server: a second device, in the remote's view, follows a
 * press on the first and moves it in turn, and a page that opens later opens at the server's place, not the address's.
 */

import assert from "node:assert/strict";

import { suite } from "../harness/harness";
import { serve } from "./apps";

const app = await suite("slides", [1280, 720]);
const BASE = await serve("slides");

// The page a pane shows, by the content id the renderer gives each page; empty until the page is drawn.
const page = (pane: string): string => `(document.querySelector("${pane} .slide svg .prosopon-typst-page")?.getAttribute("data-tid") ?? "")`;
const text = (at: string): string => `document.querySelector("${at}")?.textContent`;
const hash = `location.hash`;
// The words of each action in the sheet of keys.
const sheet = `[...document.querySelectorAll(".prosopon-keys-words")].map(row => row.textContent).join(", ")`;

app.scene("the deck draws its Typst pages, goes next and back, keeps its place in the address, and shows the presenter its notes", async () => {
  // The page writes the first slide's number into the address, so the address it settles at is the one asked for.
  await app.page.navigate(`${BASE}#1`);
  await app.page.waitFor(`${page(".audience")} !== "" && ${hash} === "#1"`);
  const first = await app.page.evaluate(page(".audience"));

  await app.page.press("p");
  await app.page.waitFor(`${page(".presenter .now")} === ${JSON.stringify(first)} && ${page(".presenter .upcoming")} !== ""`);
  const second = await app.page.evaluate(page(".presenter .upcoming"));
  assert.notEqual(second, first);
  assert.equal(await app.page.evaluate(`${text(".presenter .notes .words")}?.startsWith("This deck is a Prosopon page")`), true);
  assert.equal(await app.page.evaluate(text(".presenter .count")), "1 of 8");

  await app.page.press("ArrowRight");
  await app.page.waitFor(`${page(".presenter .now")} === ${JSON.stringify(second)} && ${hash} === "#2"`);
  assert.equal(await app.page.evaluate(`${text(".presenter .notes .words")}?.startsWith("Three things")`), true);
  assert.equal(await app.page.evaluate(text(".presenter .count")), "2 of 8");

  await app.page.press("p");
  await app.page.click(".audience .next");
  await app.page.waitFor(`${hash} === "#3" && ![${JSON.stringify(first)}, ${JSON.stringify(second)}, ""].includes(${page(".audience")})`);
  await app.page.press("ArrowLeft");
  await app.page.waitFor(`${page(".audience")} === ${JSON.stringify(second)} && ${hash} === "#2"`);

  // `?` lists what can be done here, and `p` stands in the list for what it does in this view.
  await app.page.press("?");
  await app.page.waitFor(`${sheet} === "Next slide, Previous slide, Notes and next slide, Keys"`);
  await app.page.press("Escape");
  await app.page.waitFor(`document.querySelector(".prosopon-keys-row") === null`);

  // At the first slide the key for the one before moves nothing and says why.
  await app.page.press("ArrowLeft");
  await app.page.waitFor(`${hash} === "#1"`);
  await app.page.press("ArrowLeft");
  await app.page.waitFor(`document.querySelector(".prosopon-keys-said")?.textContent === "Previous slide: This is the first slide"`);
  assert.equal(await app.page.evaluate(hash), "#1");
  await app.page.press(" ");
  await app.page.waitFor(`${hash} === "#2"`);

  // A reload opens the slide the address names, in the audience's view.
  await app.page.reload();
  await app.page.waitFor(`${page(".audience")} === ${JSON.stringify(second)}`);
});

// How long from a press on one page to the other showing the move, in ms, as each page's own clock says it (one machine).
const median = (times: readonly number[]): number => {
  const sorted = [...times].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? (sorted[middle] ?? NaN) : ((sorted[middle - 1] ?? NaN) + (sorted[middle] ?? NaN)) / 2;
};

app.scene("a second device on the same deck name follows the place and moves it", async () => {
  const deck = "remote-scene";
  const count = text(".remote .count");

  // A tab of its own: the deck is named when a page opens, not when its address changes.
  const first = await app.tab();
  await first.navigate(`${BASE}#${deck}/1`);
  await first.waitFor(`${page(".audience")} !== "" && ${hash} === "#${deck}/1"`);
  const remote = await app.tab();
  await remote.navigate(`${BASE}?view=remote#${deck}/1`);
  await remote.waitFor(`${count} === "1 of 8"`);

  // The remote's page stamps the moment it shows the count it waits for; the first page stamps each key it is pressed.
  await first.evaluate(`(window.__pressed = 0, addEventListener("keydown", () => (window.__pressed = Date.now()), true), true)`);
  await remote.evaluate(`(window.__want = "", window.__moved = 0, new MutationObserver(() => {
    if (window.__moved === 0 && ${count} === window.__want) window.__moved = Date.now();
  }).observe(document.body, { subtree: true, childList: true, characterData: true }), true)`);

  const times: number[] = [];
  for (let round = 0; round < 10; round++) {
    const [key, shows, address] = round % 2 === 0 ? ["ArrowRight", "2 of 8", 2] : ["ArrowLeft", "1 of 8", 1];
    await remote.evaluate(`(window.__want = ${JSON.stringify(shows)}, window.__moved = 0, true)`);
    await first.press(key as string);
    await remote.waitFor(`window.__moved !== 0`);
    // The first page moved by the server's word too, and the address followed it.
    await first.waitFor(`${hash} === "#${deck}/${address}"`);
    times.push((await remote.evaluate<number>(`window.__moved`)) - (await first.evaluate<number>(`window.__pressed`)));
  }
  console.log(`press to move, ms: ${times.join(" ")}; median ${median(times)}`);

  // The remote's big Next moves the first page.
  await remote.click(".remote .bar > :last-child");
  await first.waitFor(`${hash} === "#${deck}/2"`);
  await remote.waitFor(`${count} === "2 of 8"`);
  assert.equal(await remote.evaluate(`${text(".remote .notes .words")}?.startsWith("Three things")`), true);

  // A page that opens at another number is moved to the server's place.
  const late = await app.tab();
  await late.navigate(`${BASE}#${deck}/5`, `${hash} === "#${deck}/2"`);
  await late.waitFor(`${page(".audience")} !== ""`);
});
