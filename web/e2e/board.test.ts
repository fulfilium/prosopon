/** The board (`web/run.sh board`): what one copy writes, the other shows after the join, and a second join changes nothing. */

import assert from "node:assert/strict";
import { join } from "node:path";
import { PHONE, SHOTS, suite } from "../harness/harness";
import { serve } from "./apps";

const phone = await suite("board", PHONE);
const BASE = await serve("board");
const copy = (nth: number) => `document.querySelectorAll("#root section section")[${nth}]?.textContent`;
const WORDS = "Meet at the gate";

phone.scene("a write in one copy reaches the other by the join", async () => {
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`${copy(1)}?.includes("Nothing written yet.")`);
  await phone.page.screenshot(join(SHOTS, "board-opened.png"));
  await phone.page.type("#ada", WORDS);
  await phone.page.clickText("button", "Write");
  await phone.page.waitFor(`${copy(0)}.includes("${WORDS}")`);
  assert.ok(await phone.page.evaluate(`${copy(1)}.includes("Nothing written yet.")`));
  // The browser writes the instant of the press; its words are the reader's own, so only their presence is checked.
  const written = (nth: number) => `document.querySelectorAll("#root section section")[${nth}]?.querySelector("time")?.textContent`;
  await phone.page.waitFor(`${written(0)}`);
  await phone.page.screenshot(join(SHOTS, "board-written.png"));
  await phone.page.clickText("button", "Join the two copies");
  await phone.page.waitFor(`${copy(1)}.includes("${WORDS}")`);
  await phone.page.waitFor(`${written(1)} === ${written(0)}`);
  await phone.page.screenshot(join(SHOTS, "board-joined.png"));
  const joined = await phone.page.evaluate(`document.querySelector("#root").innerHTML`);
  await phone.page.clickText("button", "Join the two copies");
  assert.equal(await phone.page.evaluate(`document.querySelector("#root").innerHTML`), joined);
  await phone.page.viewport(1280, 800);
  await phone.page.screenshot(join(SHOTS, "board-desk.png"));
});
