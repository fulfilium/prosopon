/**
 * The recipe box (`web/run.sh recipes`): each page and each state a person reaches by a tap, photographed at a phone's
 * width, and the list at a desk's. The pictures are checked in under `web/e2e/recipes/`.
 */

import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { PHONE, suite } from "../harness/harness";
import { serve } from "./apps";

const PICTURES = join("web", "e2e", "recipes");
const BASE = await serve("recipes");
mkdirSync(PICTURES, { recursive: true });

const phone = await suite("recipes", PHONE);
const page = phone.page;

const says = (words: string): Promise<void> => page.waitFor(`document.body.innerText.includes(${JSON.stringify(words)})`);
/** A sheet slides in, so it is photographed once it has stopped. */
const still = (): Promise<void> =>
  page.waitFor(`[...document.querySelectorAll(".sheet-layer")].every((l) => l.dataset["propShown"] === "1.000")`);
const shot = async (name: string): Promise<void> => {
  await still();
  await page.screenshot(join(PICTURES, `${name}.png`));
};
const tap = (text: string): Promise<void> => page.clickText("button", text);
const open = async (query = ""): Promise<void> => {
  await page.navigate(`${BASE}${query}`);
  await says("Pear porridge");
};
const gone = (timeout?: number): Promise<void> => page.waitFor(`document.querySelector(".toast").hidden`, timeout === undefined ? {} : { timeout });
const width = (text: string): Promise<number> =>
  page.evaluate(`[...document.querySelectorAll("button")].find((b) => b.textContent === ${JSON.stringify(text)}).getBoundingClientRect().width`);
const openPorridge = async (): Promise<void> => {
  await page.clickNode(`document.querySelectorAll(".item-open")[1]`);
  await says("80 g oats");
};
const remove = async (): Promise<void> => {
  await tap("More");
  await still();
  await tap("Delete");
  await says("It goes for everyone");
  await still();
  await page.clickNode(`[...document.querySelectorAll("[role=menuitem]")].pop()`);
  await says("Removed.");
};

phone.scene("the list, searched, and narrowed to nothing", async () => {
  await open();
  await shot("list");
  await page.viewport(1280, 800);
  await shot("list-desk");
  await page.viewport(PHONE[0], PHONE[1]);
  const unlit = await width("Breakfast");
  await tap("Breakfast");
  await page.waitFor(`document.querySelector("[aria-pressed=true]") !== null`);
  assert.equal(await width("Breakfast"), unlit, "a lit chip moves the chips after it");
  await tap("Dinner");
  await says("Nothing matches Breakfast and Dinner");
  await shot("list-nothing-matches");
  await tap("Clear");
  await says("Rhubarb fool");
});

phone.scene("a recipe, ticked, its menu, and shared", async () => {
  await open();
  await openPorridge();
  await shot("recipe");
  await tap("80 g oats");
  await page.waitFor(`document.querySelector("[role=checkbox]").getAttribute("aria-checked") === "true"`);
  await shot("recipe-ticked");
  await tap("More");
  await shot("menu");
  await tap("Share");
  await page.waitFor(`document.querySelector(".sheet-layer") === null`);
  await shot("shared");
});

phone.scene("deleted, undone, and the box emptied", async () => {
  await open();
  await openPorridge();
  await tap("More");
  await still();
  await tap("Delete");
  await says("It goes for everyone");
  await shot("delete-asked");
  await page.clickNode(`[...document.querySelectorAll("[role=menuitem]")].pop()`);
  await says("Removed.");
  await shot("deleted");
  await tap("Undo");
  await says("Pear porridge");
  await gone();
  await shot("undone");
  for (let left = 3; left > 0; left -= 1) {
    await page.clickNode(`document.querySelector(".item-open")`);
    await says("More");
    await remove();
  }
  await says("No recipes yet");
  await shot("list-empty");
  // The notice leaves by itself, and the open sheet under it must not move.
  await tap("Add");
  await says("Add ingredient");
  await still();
  const at = `[...document.querySelectorAll(".sheet button")].find((b) => b.textContent === "Add ingredient").getBoundingClientRect().top`;
  const top = await page.evaluate(at);
  await gone();
  assert.equal(await page.evaluate(at), top, "a notice that leaves moves the sheet");
});

const REFUSED = "Only the owner of the box can remove a recipe.";

phone.scene("removed and on its way: the notice is said once, and leaves by itself", async () => {
  await open("?answer=held");
  await page.evaluate(`(() => {
    window.said = [];
    new MutationObserver((all) => all.forEach(({ target, addedNodes }) => {
      if (target.closest?.("[role=status]")) addedNodes.forEach((node) => window.said.push(node.textContent));
    })).observe(document.body, { childList: true, subtree: true });
  })()`);
  await openPorridge();
  await remove();
  await gone();
  assert.deepEqual(await page.evaluate(`window.said`), ["Removed."]);
  assert.equal(await page.evaluate(`document.body.innerText.includes("Pear porridge")`), false);
});

phone.scene("removed and refused: the recipe is back with the store's words, and the notice is gone", async () => {
  await open("?answer=refused");
  await openPorridge();
  await remove();
  await says(REFUSED);
  // Well before its five seconds are over.
  await gone(1000);
  await says("Pear porridge");
  await shot("removed-refused");
  await page.viewport(1280, 800);
  await shot("removed-refused-desk");
  await page.viewport(PHONE[0], PHONE[1]);
});

phone.scene("removed with the box out of reach, then undone", async () => {
  await open("?answer=offline");
  await openPorridge();
  await remove();
  await says("Offline.");
  await shot("removed-offline");
  await page.viewport(1280, 800);
  await shot("removed-offline-desk");
  await page.viewport(PHONE[0], PHONE[1]);
  await tap("Undo");
  await says("Pear porridge");
  await gone();
  await shot("undone-offline");
});

phone.scene("added: unavailable without a title, then with a time that is no number", async () => {
  await open();
  await tap("Add");
  await says("Ingredient");
  await shot("add-blank");
  await page.type("#title", "Ada's flatbread");
  await page.type("#time", "soon");
  await says("Time is a whole number of minutes");
  await shot("add-time-unfit");
});

phone.scene("added with the box out of reach, then edited", async () => {
  await open("?answer=offline");
  await tap("Add");
  await says("Ingredient");
  await page.type("#title", "Ada's flatbread");
  await page.type("#time", "20");
  await page.clickText(".sheet button", "Dinner");
  await page.type("#ingredient-0", "200 g flour");
  await shot("add-filled");
  await page.clickText(".sheet button", "Save");
  await page.waitFor(`document.querySelector(".sheet-layer") === null`);
  await says("Ada's flatbread");
  await shot("added-offline");
  await page.clickNode(`[...document.querySelectorAll(".item-open")].find((b) => b.textContent.includes("flatbread"))`);
  await says("200 g flour");
  await tap("More");
  await still();
  await tap("Edit");
  await says("Add ingredient");
  await shot("edit");
  await page.type("#time", "5");
  await page.clickText(".sheet button", "Save");
  await says("205 min");
});
