/**
 * The deck, built and served with no deployment behind it (`web/run.sh slides`), in a browser: it opens on the first
 * slide, drawn as the SVG of the Typst deck's first page; `p` shows the presenter's view with the slide's notes, the
 * next page and the count; next shows the page the presenter showed as next; a tap on the right half goes forward and the
 * left arrow back; and the address holds the slide through a reload.
 */

import assert from "node:assert/strict";

import { serve, suite } from "./harness";

const app = await suite("slides", [1280, 720]);
const BASE = await serve("slides");

// The page a pane shows, by the content id the renderer gives each page; empty until the page is drawn.
const page = (pane: string): string => `(document.querySelector("${pane} .slide svg .typst-page")?.getAttribute("data-tid") ?? "")`;
const text = (at: string): string => `document.querySelector("${at}")?.textContent`;
const hash = `location.hash`;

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

  // A reload opens the slide the address names, in the audience's view.
  await app.page.reload();
  await app.page.waitFor(`${page(".audience")} === ${JSON.stringify(second)}`);
});
