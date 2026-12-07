/**
 * The deck, built and served with no deployment behind it (`web/run.sh slides`), in a browser: it opens on the first
 * slide, the right arrow and a tap on the right half go forward, the left arrow goes back, the address holds the slide
 * through a reload, and `p` shows the presenter's view with the right notes, the next slide and the count.
 */

import assert from "node:assert/strict";

import { serve, suite } from "./harness";

const app = await suite("slides", [1280, 720]);
const BASE = await serve("slides");

const heading = `document.querySelector(".slide .heading, .slide .title")?.textContent`;
const hash = `location.hash`;

app.scene("the deck opens, goes next and back, keeps its place in the address, and shows the presenter its notes", async () => {
  // The page writes the first slide's number into the address, so the address it settles at is the one asked for.
  await app.page.navigate(`${BASE}#1`);
  await app.page.waitFor(`${heading} === "Prosopon"`);

  await app.page.press("ArrowRight");
  await app.page.waitFor(`${heading} === "What a page is"`);
  await app.page.click(".audience .next");
  await app.page.waitFor(`${heading} === "The model" && ${hash} === "#3"`);
  await app.page.press("ArrowLeft");
  await app.page.waitFor(`${heading} === "What a page is" && ${hash} === "#2"`);

  await app.page.press("p");
  await app.page.waitFor(`document.querySelector(".presenter .now .heading")?.textContent === "What a page is"`);
  assert.equal(await app.page.evaluate(`document.querySelector(".presenter .notes .words")?.textContent?.startsWith("Three things")`), true);
  assert.equal(await app.page.evaluate(`document.querySelector(".presenter .upcoming .heading")?.textContent`), "The model");
  assert.equal(await app.page.evaluate(`document.querySelector(".presenter .count")?.textContent`), "2 of 8");

  // A reload opens the slide the address names, in the audience's view.
  await app.page.reload();
  await app.page.waitFor(`${heading} === "What a page is"`);
});
