/**
 * The browser hosts of layers, settled marks, stay and toast, on their own page (`web/run.sh hosts`), at a phone's width
 * and at a desk's: what the person sees in each state, and the laws of the hosts: Escape shuts the head layer and the
 * focus goes back to what opened it, a mark's share settles and ends, and a press aimed at a row that moved is no press.
 */

import assert from "node:assert/strict";
import { join } from "node:path";
import { PHONE, SHOTS, suite } from "../harness/harness";
import { serve } from "./apps";
import { stands } from "./stands";

const phone = await suite("hosts", PHONE);
const BASE = await serve("hosts");
const rows = `document.querySelectorAll(".rows li").length`;
const centre = (finder: string): Promise<readonly [number, number]> =>
  phone.page.evaluate(`(({ x, y, width, height }) => [x + width / 2, y + height / 2])((${finder}).getBoundingClientRect())`);
const shot = (name: string): Promise<void> => phone.page.screenshot(join(SHOTS, `hosts-${name}.png`));

phone.scene("a sheet opens over the page and Escape shuts it, giving the focus back to its opener", async () => {
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".rows li").length === 3`);
  await phone.page.clickText("button", "Add a row");
  await phone.page.waitFor(`document.querySelector('[data-layer="sheet"]') !== null`);
  await phone.page.waitFor(`document.querySelector('[data-layer="sheet"]').contains(document.activeElement)`);
  await shot("sheet-open");
  await phone.page.press("Escape");
  await phone.page.waitFor(`document.querySelector('[data-layer="sheet"]') === null`);
  await phone.page.waitFor(`document.activeElement?.dataset.field === "note"`);
  await shot("sheet-closed");
});

phone.scene("a page of details lies over the page, and Back shuts it", async () => {
  await phone.page.navigate(BASE);
  await phone.page.clickText("button", "Details");
  await phone.page.waitFor(`document.querySelector('[data-layer="detail"]') !== null`);
  await shot("detail-open");
  await phone.page.clickText("button", "Back");
  await phone.page.waitFor(`document.querySelector('[data-layer="detail"]') === null`);
  await shot("detail-closed");
});

phone.scene("a row marked done settles, offers Undo, and the notice goes after its time", async () => {
  await phone.page.navigate(BASE);
  await phone.page.click('[data-intent="toggle"]');
  await phone.page.waitFor(`document.querySelector(".mark").style.getPropertyValue("--share") === "1"`);
  await phone.page.waitFor(`!document.querySelector(".prosopon-toast").hidden && document.querySelector(".prosopon-toastact") !== null`);
  await shot("marked-done");
  await phone.page.click(".prosopon-toastact");
  await phone.page.waitFor(`document.querySelector(".mark").style.getPropertyValue("--share") === "0"`);
  await phone.page.waitFor(`document.querySelector(".prosopon-toast").hidden`);
  await phone.page.click('[data-intent="toggle"]');
  await phone.page.waitFor(`!document.querySelector(".prosopon-toast").hidden`);
  await phone.page.waitFor(`document.querySelector(".prosopon-toast").hidden`, { timeout: 9000 });
  await shot("toast-gone");
});

phone.scene("the page does not move under the finger: a press at the place a row left is no press", async () => {
  await phone.page.navigate(BASE);
  await stands();
  const at = await centre(`document.querySelector('li:nth-child(1) [data-intent="remove"]')`);
  await phone.page.drag([at], "Mouse");
  await phone.page.drag([at], "Mouse");
  assert.equal(await phone.page.evaluate(rows), 2, "the second press at the same place removed nothing");
  await phone.page.waitFor(`!document.querySelector(".prosopon-toast").hidden && document.querySelector(".prosopon-toastact") !== null`);
  await shot("toast-undo");
  await shot("stayed");
  await phone.page.click(".prosopon-toastact");
  await phone.page.waitFor(`${rows} === 3`);
});

phone.scene("what came under the finger takes no press at first, and always one of the keyboard", async () => {
  const sheet = `document.querySelector('[data-layer="sheet"]')`;
  await phone.page.navigate(BASE);
  await stands();
  const at = await centre(`[...document.querySelectorAll("button")].find((b) => b.textContent === "Add a row")`);
  await phone.page.drag([at], "Mouse");
  await phone.page.drag([at], "Mouse");
  assert.equal(await phone.page.evaluate(`document.querySelectorAll('[data-layer="sheet"]').length`), 1, "a second press at once met the scrim that came there");
  await phone.page.evaluate(`document.querySelector('[data-dismisses="sheet"]').focus()`);
  await phone.page.press("Enter");
  await phone.page.waitFor(`${sheet} === null`);
  await phone.page.drag([at], "Mouse");
  await stands();
  await phone.page.drag([at], "Mouse");
  await phone.page.waitFor(`${sheet} === null`);
});

const wide = await suite("hosts-wide", [1280, 800]);
wide.scene("the sheet and the rows at a desk's width", async () => {
  await wide.page.navigate(BASE);
  await wide.page.clickText("button", "Add a row");
  await wide.page.waitFor(`document.querySelector('[data-layer="sheet"]') !== null`);
  await wide.page.screenshot(join(SHOTS, "hosts-wide-sheet.png"));
});
