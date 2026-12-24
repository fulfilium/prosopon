/**
 * The gallery (`web/run.sh gallery`): every piece in every state it has, photographed at a phone's width and at a desk's,
 * in both themes.
 * The pictures are checked in under `web/e2e/gallery/`; the scene writes them there, so a change to a piece shows as a
 * change to a picture. `zbarimg` reads the codes back from the pictures, as a camera would.
 */

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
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
  await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
  // What enters has come to rest; what turns while it waits goes on for ever.
  await phone.page.waitFor(`document.getAnimations().every((a) => a.effect.getComputedTiming().iterations === Infinity)`);
  const height = await phone.page.evaluate<number>(`document.documentElement.scrollHeight`);
  await phone.page.viewport(size[0], Math.max(size[1], height));
  await phone.page.screenshot(join(PICTURES, `${name}.png`));
};

phone.scene("every entry is headed by its piece and its state", async () => {
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
  const heads = await phone.page.evaluate<string[]>(`[...document.querySelectorAll(".example > h2")].map(h => h.textContent)`);
  assert.equal(new Set(heads).size, heads.length, "each piece and state is listed once");
  assert.ok(heads.every((head) => head.includes(": ")));
});

phone.scene("the gallery at a phone's width and at a desk's, in both themes", async () => {
  await photograph("phone", PHONE, "light");
  await photograph("phone-dark", PHONE, "dark");
  await photograph("desk", DESK, "light");
  await photograph("desk-dark", DESK, "dark");
});

// The texts of the gallery's codes, as `components::code` states them.
const CODES = ["https://example.test/#join", `https://example.test/#join.${"0123456789abcdef".repeat(8)}`];

phone.scene("a camera reads each code from the drawn picture, in both themes", async () => {
  for (const name of ["phone", "phone-dark"]) {
    const read = execFileSync("zbarimg", ["--raw", "-q", join(PICTURES, `${name}.png`)], { encoding: "utf8" });
    assert.deepEqual(read.trim().split("\n").sort(), [...CODES].sort(), name);
  }
});
