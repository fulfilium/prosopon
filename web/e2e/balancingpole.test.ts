/** The balancing toy (`web/run.sh balancingpole`): a pole that a finger pushes, at a phone's width and at a desk's. */

import assert from "node:assert/strict";
import { join } from "node:path";
import { PHONE, SHOTS, suite } from "../harness/harness";
import { serve } from "./apps";
import { countsDraws, draws, framesAsked, settles } from "./draws";

const phone = await suite("balancingpole", PHONE);
const BASE = await serve("balancingpole");
const says = `document.getElementById("says").textContent`;
const chosen = `document.querySelector("[role=option][aria-selected=true]")?.textContent`;

const wait = (ms: number): Promise<void> => new Promise(done => setTimeout(done, ms));
const shot = (name: string): Promise<void> => phone.page.screenshot(join(SHOTS, `balancingpole-${name}.png`));

/** A finger that pushes the pole to the right, from left of it to `to` of the picture's width, and is still down. */
const push = async (to: number): Promise<readonly [number, number]> => {
  const { x, y, w, h } = await phone.page.evaluate<{ x: number; y: number; w: number; h: number }>(
    `(() => { const { x, y, width: w, height: h } = document.querySelector(".pole").getBoundingClientRect(); return { x, y, w, h }; })()`,
  );
  const at = (across: number): readonly [number, number] => [x + across * w, y + 0.35 * h];
  await phone.page.pointer("Down", at(0.42), "Finger");
  for (let step = 1; step <= 12; step++) {
    await phone.page.pointer("Move", at(0.42 + ((to - 0.42) * step) / 12), "Finger");
    await wait(12);
  }
  return at(to);
};

/** Whether something is drawn on the rail in the middle, where the cart stood before the push. */
const middle = `(() => {
  const canvas = document.querySelector(".pole canvas");
  const { width, height } = canvas;
  return canvas.getContext("2d").getImageData(width / 2, Math.round(height * 0.79), 1, 1).data[3] > 0;
})()`;

phone.scene("a pushed pole gets its balance back", async () => {
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelector(".pole canvas") !== null && ${chosen} === "0.1 s"`);
  await wait(300);
  await shot("before");
  await phone.page.clickText("[role=option]", "0.8 s");
  await phone.page.waitFor(`${chosen} === "0.8 s"`);
  await wait(900);
  const at = await push(0.53);
  await shot("touched");
  await phone.page.pointer("Up", at, "Finger");
  await wait(150);
  // The cart is away from the middle, and the last picture still shows it there.
  assert.equal(await phone.page.evaluate<boolean>(middle), true);
  await shot("on-its-way");
  // A pole that fell would say so for two seconds.
  for (let half = 0; half < 16; half++) {
    await wait(500);
    assert.equal(await phone.page.evaluate<string>(says), "");
  }
  await shot("done");
});

phone.scene("a pole that is pushed over falls, says so, and stands again", async () => {
  const at = await push(0.98);
  await phone.page.waitFor(`${says} === "It fell. It will stand again in a moment."`);
  await phone.page.pointer("Up", at, "Finger");
  await shot("fell");
  await phone.page.waitFor(`${says} === ""`);
  await wait(300);
  await shot("again");
  await phone.page.viewport(1280, 800);
  await shot("desk");
});

phone.scene("a pole off the screen is not drawn, and the reading moves for a person who asked for less motion", async () => {
  await countsDraws(phone.page);
  await phone.page.viewport(...PHONE);
  await phone.page.readerMedia("light", "reduce");
  await phone.page.navigate(BASE);
  const pole = draws(".pole canvas");
  await phone.page.waitFor(`${pole} > 10`);
  await phone.page.evaluate(`document.querySelector(".pole").style.transform = "translateY(300vh)"; true`);
  await settles();
  const [drawn, frames] = [await phone.page.evaluate<number>(pole), await phone.page.evaluate<number>(framesAsked)];
  await settles();
  assert.equal(await phone.page.evaluate(pole), drawn);
  assert.equal(await phone.page.evaluate(framesAsked), frames);
  await phone.page.evaluate(`document.querySelector(".pole").style.transform = ""; true`);
  await phone.page.waitFor(`${pole} > ${drawn}`);
});
