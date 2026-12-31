/**
 * The gallery's page of live sheets (`web/run.sh gallery`, at `?sheets`): each sheet of the catalogue, opened over a page
 * to write on. A sheet at the head of the window keeps every law of one at the foot, and leaves the bar and what stands
 * at the foot free. The page's bar (`Topline`) opens one of them, and takes each thing that it can hold.
 */

import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { PHONE, suite } from "../harness/harness";
import { serve } from "./apps";
import { stands } from "./stands";

const NARROW: readonly [number, number] = [360, 740];
const DESK: readonly [number, number] = [1280, 800];
const PICTURES = join("web", "e2e", "gallery");
const BASE = `${await serve("gallery")}?sheets`;
mkdirSync(PICTURES, { recursive: true });

const phone = await suite("sheets", PHONE);
const page = phone.page;

const LAYER = `document.querySelector("[data-layer]")`;
const BAR = `document.querySelector("[data-head] [aria-controls]")`;
const SEND = `[...document.querySelectorAll("[data-foot] button")].find((b) => b.textContent === "Send" && b.closest("[data-layer]") === null)`;
const layers = (): Promise<string[]> => page.evaluate(`[...document.querySelectorAll("[data-layer]")].map((e) => e.dataset.layer)`);
const focused = (): Promise<string> => page.evaluate(`document.activeElement.textContent`);
const inside = (): Promise<boolean> => page.evaluate(`${LAYER}.contains(document.activeElement)`);
const gone = async (): Promise<void> => {
  await page.waitFor(`document.querySelector(".prosopon-sheet-layer") === null`);
};
const open = async (size: readonly [number, number] = PHONE, text = 16): Promise<void> => {
  await page.textSize(text);
  await page.viewport(size[0], size[1]);
  await page.navigate(BASE);
  await page.waitFor(`document.querySelectorAll("#root button").length > 2`);
  await stands();
};
/** A press on the bar at once. `clickNode` waits until a node holds still, and presses again where the page dropped a press. */
const pressBar = async (): Promise<void> => {
  const at = await page.evaluate<readonly [number, number]>(`(() => { const { x, y, width, height } = ${BAR}.getBoundingClientRect(); return [x + width / 2, y + height / 2]; })()`);
  await page.drag([at], "Mouse");
};
/** A press on the scrim, at the first place down the window where nothing covers it. */
const pressScrim = async (): Promise<void> => {
  await stands();
  const at = await page.evaluate<readonly [number, number]>(`(() => {
    for (let y = 1; y < innerHeight; y += 4) if (document.elementFromPoint(innerWidth / 2, y)?.matches("[data-layer] > .prosopon-scrim")) return [innerWidth / 2, y + 2];
    return null;
  })()`);
  await page.drag([at], "Mouse");
};

phone.scene("a scroll moves nothing under the finger, so both presses that follow it at once count", async () => {
  await open();
  await page.wheel(200);
  await page.scrollSettled();
  assert.ok(await page.evaluate<boolean>(`document.scrollingElement.scrollTop > 0`), "the page is scrolled");
  await pressBar();
  await page.waitFor(`${LAYER} !== null`);
  await pressBar();
  await gone();
});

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

phone.scene("two presses on the middle give back the page with its scroll and its focus, in a field too", async () => {
  await open();
  await page.wheel(500);
  await page.scrollSettled();
  const at = `[scrollY, document.activeElement.tagName]`;
  for (const field of [false, true]) {
    if (field) await page.clickNode(`document.querySelector("textarea")`);
    const before = await page.evaluate<readonly [number, string]>(at);
    assert.ok(before[0] > 0 && before[1] === (field ? "TEXTAREA" : "BODY"), before.join());
    for (let times = 0; times < 2; times += 1) {
      await pressBar();
      await page.waitFor(`${LAYER} !== null`);
      await page.still();
      assert.equal(await page.evaluate(`scrollY`), before[0], "the page stands still under the panel");
      assert.equal(await page.evaluate(`${BAR}.getAttribute("aria-expanded")`), "true");
      assert.equal(await page.evaluate(`document.activeElement.matches(":focus-visible")`), false, "a press of the hand draws no ring");
      assert.ok(await inside());
      await pressBar();
      await gone();
      assert.deepEqual(await page.evaluate(at), before);
      assert.equal(await page.evaluate(`${BAR}.getAttribute("aria-expanded")`), "false");
    }
  }
});

/** Presses the button with these words, which the page draws to change its bar. */
const turn = (words: string): Promise<void> =>
  page.evaluate(`new Promise((done) => { [...document.querySelectorAll("#root button")].find((b) => b.textContent === ${JSON.stringify(words)}).click(); requestAnimationFrame(() => requestAnimationFrame(() => done())); })`);

phone.scene("a control that stays takes a second press at once, wherever in it the press lands and whatever in it is new", async () => {
  for (const along of [0.5, 0.02]) {
    await open();
    // From the mark of nothing to say to a sentence, so the words under the finger are made as they come.
    for (const _ of ["the other sentence", "nothing to say"]) await turn("Change what is said");
    await stands();
    const at = await page.evaluate<readonly [number, number]>(`(() => { const { x, y, width, height } = ${BAR}.getBoundingClientRect(); return [x + width * ${along}, y + height / 2]; })()`);
    const under = (): Promise<string> => page.evaluate(`(() => { const e = document.elementFromPoint(${at.join()}); window.was = window.is; window.is = e; return e === ${BAR} ? "the control" : e.closest("button") === ${BAR} ? "in it" : "another"; })()`);
    await under();
    await page.drag([at], "Mouse");
    await page.waitFor(`${LAYER} !== null`);
    await turn("Change what is said");
    assert.equal(await under(), along === 0.5 ? "in it" : "the control");
    if (along === 0.5) assert.equal(await page.evaluate(`window.is !== window.was`), true, "what is under the finger is new");
    await page.drag([at], "Mouse");
    await gone();
  }
});

/** The form of the middle that is drawn, by its place in the list, and whether its words are cut. */
const says = (): Promise<{ readonly words: string; readonly cut: boolean } | null> =>
  page.evaluate(`(() => {
    const line = ${BAR}.getBoundingClientRect();
    const shown = [...${BAR}.querySelectorAll(".prosopon-news-words")].filter((words) => {
      const at = words.getBoundingClientRect();
      return at.width > 2 && at.top >= line.top - 1 && at.bottom <= line.bottom + 1;
    });
    if (shown.length > 1) throw new Error("two forms are drawn: " + shown.map((e) => e.textContent).join());
    return shown.length === 0 ? null : { words: shown[0].textContent, cut: shown[0].scrollWidth > shown[0].clientWidth };
  })()`);

phone.scene("what one part of the bar holds moves no other part", async () => {
  const sizes: readonly (readonly [size: typeof NARROW, text: number])[] = [[NARROW, 16], [NARROW, 32], [PHONE, 16], [DESK, 16]];
  for (const [size, text] of sizes) {
    await open(size, text);
    const stands = new Map<string, Set<number>>();
    for (let news = 0; news < 3; news += 1) {
      for (let way = 0; way < 3; way += 1) {
        for (let act = 0; act < 2; act += 1) {
          for (let tabs = 0; tabs < 2; tabs += 1) {
            const now = await page.evaluate<Record<string, number>>(`(() => {
              const of = (part) => document.querySelector("[data-head] " + part)?.getBoundingClientRect();
              const [way, news, act] = [of(".prosopon-topline-way > *"), of("[aria-controls]"), of(".prosopon-topline-act > *")];
              const touch = (a, b) => a !== undefined && a.right > b.left && a.left < b.right && a.bottom > b.top && a.top < b.bottom;
              if (touch(way, news) || touch(act, news)) throw new Error("an end touches the middle");
              return { ...(way && { "the way back": way.left }), "the middle's left": news.left, "the middle's right": news.right, "the middle's top": news.top, ...(act && { "the act": act.right }) };
            })()`);
            for (const [part, at] of Object.entries(now)) stands.set(part, (stands.get(part) ?? new Set()).add(at));
            await turn("Change the tabs");
          }
          await turn("Change the act");
        }
        await turn("Change the way back");
      }
      await turn("Change what is said");
    }
    assert.equal(stands.size, 5);
    for (const [part, places] of stands) assert.equal(places.size, 1, `${part} at ${size[0]}, text ${text}: ${[...places].join()}`);
  }
});

phone.scene("a wider bar never says less, and cuts no form but the shortest", async () => {
  // How many presses bring each sentence, its forms, the shortest first, and the one that the widest bar says at least:
  // the longest of the second is wider than the middle ever is in DejaVu Sans, and fits in a narrower typeface.
  const sentences: readonly (readonly [presses: number, forms: readonly string[], widest: number])[] = [
    [0, ["3", "3 not sent", "3 letters were not sent"], 2],
    [1, ["1 not sent", "1 letter was not sent", "The letter to Grace was not sent"], 1],
  ];
  for (const text of [16, 32]) {
    for (const [presses, forms, widest] of sentences) {
      await open(NARROW, text);
      for (let press = 0; press < presses; press += 1) await turn("Change what is said");
      let least = 0;
      for (let width = 200; width <= 1400 * (text / 16); width += 10) {
        await page.viewport(width, 740);
        const now = await says();
        const at = forms.indexOf(now?.words ?? "");
        assert.ok(at >= least && (at === 0 || now?.cut === false), `${width}: ${JSON.stringify(now)} after ${forms[least]}`);
        least = at;
      }
      assert.ok(least >= widest, `text ${text}: the widest bar says ${forms[least]}`);
    }
  }
});

phone.scene("a row of the panel opens another page, and the panel leaves from where it hung", async () => {
  await open();
  await turn("Change the way back");
  await pressBar();
  await page.waitFor(`${LAYER} !== null`);
  await page.still();
  const hung = await page.evaluate<number>(`${LAYER}.getBoundingClientRect().top`);
  await page.evaluate(`(() => {
    window.tops = [];
    const look = () => {
      const layer = document.querySelector(".prosopon-leaving");
      if (layer !== null) window.tops.push(layer.getBoundingClientRect().top);
      requestAnimationFrame(look);
    };
    look();
  })()`);
  await page.clickText("[data-layer] button", "Open Grace");
  await gone();
  const tops = await page.evaluate<number[]>(`window.tops`);
  assert.ok(tops.length > 1 && tops.every((top) => top === hung), `${hung}: ${tops.join()}`);
  assert.equal(await page.evaluate(`document.querySelector("h1").textContent`), "Grace");
  assert.ok(await page.evaluate<boolean>(`document.querySelector("[data-head]").getBoundingClientRect().bottom < ${hung}`), "the new page's bar is lower than the old one's");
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
    assert.deepEqual(await layers(), ["news"]);
    await page.clickNode(SEND);
    await page.waitFor(`document.querySelectorAll("[data-layer]").length === 2`);
    await page.still();
    await page.press("Escape");
    await page.waitFor(`document.querySelectorAll(".prosopon-sheet-layer").length === 1`);
    assert.deepEqual(await layers(), ["news"], "Escape shuts the sheet on top alone");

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
  const shoot = async (name: string, size: readonly [number, number], scheme: "light" | "dark", text = 16): Promise<void> => {
    await page.colorScheme(scheme);
    await open(size, text);
    await turn("Change what is said");
    await page.screenshot(join(PICTURES, `bar-${name}.png`));
    await turn("Change the tabs");
    await page.screenshot(join(PICTURES, `tabs-${name}.png`));
    await turn("Change the tabs");
    // The middle has moved with the tabs, so a press on it waits.
    await stands();
    await pressBar();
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
  await shoot("narrow-large", NARROW, "light", 32);
});
