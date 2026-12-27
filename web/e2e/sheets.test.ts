/**
 * The gallery's page of live sheets (`web/run.sh gallery`, at `?sheets`): each sheet of the catalogue, opened over a page
 * to write on. A sheet at the head of the window keeps every law of one at the foot, and leaves the bar and what stands
 * at the foot free.
 */

import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { PHONE, suite } from "../harness/harness";
import { serve } from "./apps";

const NARROW: readonly [number, number] = [360, 740];
const DESK: readonly [number, number] = [1280, 800];
const PICTURES = join("web", "e2e", "gallery");
const BASE = `${await serve("gallery")}?sheets`;
mkdirSync(PICTURES, { recursive: true });

const phone = await suite("sheets", PHONE);
const page = phone.page;

const LAYER = `document.querySelector("[data-layer]")`;
const BAR = `document.querySelector("[data-head] button")`;
const SEND = `[...document.querySelectorAll("[data-foot] button")].find((b) => b.textContent === "Send" && b.closest("[data-layer]") === null)`;
const layers = (): Promise<string[]> => page.evaluate(`[...document.querySelectorAll("[data-layer]")].map((e) => e.dataset.layer)`);
const focused = (): Promise<string> => page.evaluate(`document.activeElement.textContent`);
const inside = (): Promise<boolean> => page.evaluate(`${LAYER}.contains(document.activeElement)`);
const gone = async (): Promise<void> => {
  await page.waitFor(`document.querySelector(".prosopon-sheet-layer") === null`);
};
const open = async (size: readonly [number, number] = PHONE): Promise<void> => {
  await page.viewport(size[0], size[1]);
  await page.navigate(BASE);
  await page.waitFor(`document.querySelectorAll("#root button").length > 2`);
};
/** A press on the bar where it is. `clickNode` scrolls the page to a node first. */
const pressBar = async (): Promise<void> => {
  const at = await page.evaluate<readonly [number, number]>(`(() => { const { x, y, width, height } = ${BAR}.getBoundingClientRect(); return [x + width / 2, y + height / 2]; })()`);
  await page.drag([at], "Mouse");
};
/** A press on the scrim, at the first place down the window where nothing covers it. */
const pressScrim = async (): Promise<void> => {
  const at = await page.evaluate<readonly [number, number]>(`(() => {
    for (let y = 1; y < innerHeight; y += 4) if (document.elementFromPoint(innerWidth / 2, y)?.matches("[data-layer] > .prosopon-scrim")) return [innerWidth / 2, y + 2];
    return null;
  })()`);
  await page.drag([at], "Mouse");
};

phone.scene("each sheet of the catalogue, at the foot and at the head, takes the focus, shuts by Escape and by its scrim, leaves as it came and gives the focus back", async () => {
  await open();
  const names = await page.evaluate<string[]>(`[...document.querySelectorAll("#root button")].map((b) => b.textContent).filter((name) => name.includes(": "))`);
  // Every layer that leaves, with the edge it leaves by and whether it moves.
  await page.evaluate(`(() => {
    window.left = [];
    new MutationObserver((all) => all.forEach(({ target }) => {
      if (target.classList.contains("prosopon-leaving")) window.left.push([target.dataset.edge ?? "foot", target.getAnimations({ subtree: true }).length > 0]);
    })).observe(document.body, { subtree: true, attributes: true, attributeFilter: ["class"] });
  })()`);
  const ways: readonly (() => Promise<void>)[] = [() => page.press("Escape"), pressScrim];
  const edges = new Set<string>();
  for (const name of names) {
    for (const way of ways) {
      await page.clickText("#root button", name);
      await page.waitFor(`${LAYER} !== null`);
      await page.still();
      assert.ok(await inside(), `${name}: the focus goes in`);
      const edge = await page.evaluate<string>(`${LAYER}.dataset.edge ?? "foot"`);
      assert.equal(edge === "head", name.includes("at the head"), name);
      edges.add(edge);
      await way();
      await gone();
      assert.equal(await focused(), name, "the focus comes back");
      assert.deepEqual(await page.evaluate(`window.left.splice(0)`), [[edge, true]], `${name}: the way it leaves`);
    }
  }
  assert.deepEqual([...edges].sort(), ["foot", "head"]);
});

phone.scene("two presses on the bar give back the page with its scroll and its focus", async () => {
  await open();
  await page.wheel(500);
  await page.scrollSettled();
  const scroll = await page.evaluate<number>(`scrollY`);
  assert.ok(scroll > 0);
  for (let times = 0; times < 2; times += 1) {
    await pressBar();
    await page.waitFor(`${LAYER} !== null`);
    await page.still();
    assert.equal(await page.evaluate(`scrollY`), scroll, "the page stands still under the panel");
    await pressBar();
    await gone();
    assert.equal(await page.evaluate(`scrollY`), scroll);
    assert.equal(await focused(), "Panel");
  }
});

phone.scene("the bar and the foot are free under a panel: a press, a key, Tab, and a sheet over it", async () => {
  for (const size of [PHONE, DESK]) {
    await open(size);
    await page.clickNode(BAR);
    await page.waitFor(`${LAYER} !== null`);
    await page.still();
    const [head, top, bottom, foot, modal] = await page.evaluate<readonly [number, number, number, number, string | null]>(`(() => {
      const scrim = document.querySelector("[data-layer] > .prosopon-scrim").getBoundingClientRect();
      const stands = [...document.querySelectorAll("[data-foot]")].filter((e) => e.closest("[data-layer]") === null);
      return [document.querySelector("[data-head]").getBoundingClientRect().bottom, scrim.top, scrim.bottom, Math.min(...stands.map((e) => e.getBoundingClientRect().top)), ${LAYER}.querySelector("[role=dialog]").getAttribute("aria-modal")];
    })()`);
    assert.ok(Math.abs(head - top) <= 1, `the scrim starts under the bar: ${head}, ${top}`);
    assert.ok(Math.abs(foot - bottom) <= 1, `the scrim ends over the foot: ${foot}, ${bottom}`);
    assert.equal(modal, null);

    // Tab goes round the bar, the panel and the foot, forwards and backwards, and meets nothing of the page between them.
    const where = `(() => {
      const at = document.activeElement;
      return at.closest("[data-layer]") !== null ? "panel" : at.closest("[data-head]") !== null ? "bar" : at.closest("[data-foot]") !== null ? "foot" : "page";
    })()`;
    for (const shift of [false, true]) {
      const met: string[] = [];
      for (let n = 0; n < 24; n += 1) {
        await page.press("Tab", { shift });
        const now = await page.evaluate<string>(where);
        if (met.at(-1) !== now) met.push(now);
      }
      const round = shift ? ["panel", "bar", "foot"] : ["panel", "foot", "bar"];
      const from = round.indexOf(met[0] ?? "");
      assert.ok(met.length > 3, `Tab goes round: ${met.join()}`);
      assert.deepEqual(met, met.map((_, n) => round[(from + n) % round.length]));

      await page.evaluate(`document.activeElement.blur()`);
      await page.press("Tab", { shift });
      assert.equal(await page.evaluate(where), "panel", "from plain words Tab goes into the panel");
    }

    await page.clickNode(`document.querySelector("textarea, [contenteditable]")`);
    await page.type("textarea, [contenteditable]", "Lunch?");
    assert.deepEqual(await layers(), ["panel"]);
    await page.clickNode(SEND);
    await page.waitFor(`document.querySelectorAll("[data-layer]").length === 2`);
    await page.still();
    await page.press("Escape");
    await page.waitFor(`document.querySelectorAll(".prosopon-sheet-layer").length === 1`);
    assert.deepEqual(await layers(), ["panel"], "Escape shuts the sheet on top alone");

    await page.evaluate(`(${BAR}.setAttribute("aria-keyshortcuts", "p"), document.activeElement.blur())`);
    await page.press("p");
    await gone();
  }
});

phone.scene("in a low window the panel takes the room between the bar and the foot", async () => {
  await open([740, 260]);
  await pressBar();
  await page.waitFor(`${LAYER} !== null`);
  await page.still();
  const [room, panel, scrolled] = await page.evaluate<readonly [number, number, number]>(`(() => {
    const panel = ${LAYER}.querySelector("[role=dialog]");
    return [${LAYER}.clientHeight, panel.offsetHeight, panel.scrollTop];
  })()`);
  assert.ok(room < 176 && panel === room, `${panel} of ${room}`);
  assert.equal(scrolled, 0, "it opens at its title");
  await page.screenshot(join(PICTURES, "panel-low.png"));
});

phone.scene("a panel under the bar at a phone's width and at a desk's, in both themes, and with text twice as large", async () => {
  const shoot = async (name: string, size: readonly [number, number], scheme: "light" | "dark"): Promise<void> => {
    await page.colorScheme(scheme);
    await open(size);
    await page.clickNode(BAR);
    await page.waitFor(`${LAYER} !== null`);
    await page.still();
    await page.screenshot(join(PICTURES, `panel-${name}.png`));
  };
  for (const scheme of ["light", "dark"] as const) {
    const suffix = scheme === "dark" ? "-dark" : "";
    await shoot(`narrow${suffix}`, NARROW, scheme);
    await shoot(`phone${suffix}`, PHONE, scheme);
    await shoot(`desk${suffix}`, DESK, scheme);
  }
  await page.textSize(32);
  await shoot("narrow-large", NARROW, "light");
  await page.textSize(16);
});
