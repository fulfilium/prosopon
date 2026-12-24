/**
 * The gallery (`web/run.sh gallery`): every piece in every state it has, photographed at a phone's width, in both themes,
 * and at a desk's.
 * The pictures are checked in under `web/e2e/gallery/`; the scene writes them there, so a change to a piece shows as a
 * change to a picture.
 */

import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { PHONE, suite } from "../harness/harness";
import { serve } from "./apps";

const DESK: readonly [number, number] = [1280, 800];
const PICTURES = join("web", "e2e", "gallery");
const BASE = await serve("gallery");
mkdirSync(PICTURES, { recursive: true });

/** The page's whole height at `size`'s width, photographed in one picture. */
const phone = await suite("gallery", PHONE);

const photograph = async (name: string, size: readonly [number, number], scheme: "light" | "dark"): Promise<void> => {
  await phone.page.colorScheme(scheme);
  await phone.page.viewport(size[0], size[1]);
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".entry").length > 0`);
  const height = await phone.page.evaluate<number>(`document.documentElement.scrollHeight`);
  await phone.page.viewport(size[0], Math.max(size[1], height));
  await phone.page.screenshot(join(PICTURES, `${name}.png`));
};

phone.scene("every entry is headed by its piece and its state", async () => {
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".entry").length > 0`);
  const heads = await phone.page.evaluate<string[]>(`[...document.querySelectorAll(".entry h2")].map(h => h.textContent)`);
  assert.equal(new Set(heads).size, heads.length, "each piece and state is listed once");
  assert.ok(heads.every((head) => head.includes(": ")));
});

phone.scene("the gallery at a phone's width, in both themes, and at a desk's", async () => {
  await photograph("phone", PHONE, "light");
  await photograph("phone-dark", PHONE, "dark");
  await photograph("desk", DESK, "light");
});
