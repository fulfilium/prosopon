/** The counter (`web/run.sh counter`), the README's first page: what it shows and what a tap does, at a phone's width and at a desk's. */

import { join } from "node:path";
import { PHONE, SHOTS, suite } from "../harness/harness";
import { serve } from "./apps";

const phone = await suite("counter", PHONE);
const BASE = await serve("counter");
const count = `document.querySelector("#root > div > :first-child")?.textContent`;

phone.scene("a tap adds one", async () => {
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`${count} === "0"`);
  await phone.page.screenshot(join(SHOTS, "counter-opened.png"));
  await phone.page.clickText("button", "Add one");
  await phone.page.waitFor(`${count} === "1"`);
  await phone.page.screenshot(join(SHOTS, "counter-tapped.png"));
  await phone.page.viewport(1280, 800);
  await phone.page.screenshot(join(SHOTS, "counter-desk.png"));
});
