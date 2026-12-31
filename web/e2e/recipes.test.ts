/**
 * The recipe box (`web/run.sh recipes`): each page and each state a person reaches by a tap, photographed at a phone's
 * width, and the list, a recipe and its form also in the dark and at a desk's width. The pictures are checked in under `web/e2e/recipes/`.
 */

import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "../harness/cdp";
import { PHONE, suite } from "../harness/harness";
import { serve } from "./apps";
import { stands } from "./stands";

const PICTURES = join("web", "e2e", "recipes");
const BASE = await serve("recipes");
mkdirSync(PICTURES, { recursive: true });

const phone = await suite("recipes", PHONE);
const page = phone.page;

const says = (words: string, tab: Page = page): Promise<void> => tab.waitFor(`document.body.innerText.includes(${JSON.stringify(words)})`);
/** What moves is photographed once it has stopped. */
const still = (tab: Page = page): Promise<void> => tab.waitFor(`document.getAnimations().length === 0`);
const shot = async (name: string): Promise<void> => {
  await still();
  await page.screenshot(join(PICTURES, `${name}.png`));
};
/** What stands on the page now, as a phone in the dark and as a desk show it too. */
const everywhere = async (name: string): Promise<void> => {
  await shot(name);
  await page.colorScheme("dark");
  await shot(`${name}-dark`);
  await page.colorScheme("light");
  await page.viewport(1280, 800);
  await shot(`${name}-desk`);
  await page.viewport(PHONE[0], PHONE[1]);
};
/** `everywhere`, and on the narrowest phone, there also in the dark and with text at twice its size. */
const everyWidth = async (name: string): Promise<void> => {
  await everywhere(name);
  await page.viewport(360, 740);
  await shot(`${name}-narrow`);
  await page.colorScheme("dark");
  await shot(`${name}-narrow-dark`);
  await page.colorScheme("light");
  await page.textSize(32);
  await shot(`${name}-narrow-large`);
  await page.textSize(16);
  await page.viewport(PHONE[0], PHONE[1]);
};
const MIDDLE = `document.querySelector(".prosopon-news")`;
/** The middle of the bar says `words` to a screen reader. */
const middle = (words: string): Promise<void> => page.waitFor(`${MIDDLE}?.getAttribute("aria-label") === ${JSON.stringify(words)}`);
const pressMiddle = async (): Promise<void> => {
  await page.clickNode(MIDDLE);
  await still();
};
const QUIET = "Nothing needs you";
const shut = (tab: Page = page): Promise<void> => tab.waitFor(`document.querySelector(".prosopon-sheet-layer") === null`);
const tap = (text: string, tab: Page = page): Promise<void> => tab.clickText("button", text);
const visit = async (tab: Page, query = ""): Promise<void> => {
  await tab.navigate("about:blank");
  await tab.navigate(`${BASE}${query}`);
  await says("Pear porridge", tab);
};
const { origin } = new URL(BASE);
/** Opens the box on a device that keeps nothing yet. */
const open = async (query = ""): Promise<void> => {
  await page.navigate("about:blank");
  await page.forget(origin);
  await visit(page, query);
};
const gone = (timeout?: number): Promise<void> => page.waitFor(`document.querySelector(".prosopon-toast").hidden`, timeout === undefined ? {} : { timeout });
const width = (text: string): Promise<number> =>
  page.evaluate(`[...document.querySelectorAll("button")].find((b) => b.textContent === ${JSON.stringify(text)}).getBoundingClientRect().width`);
const openPorridge = async (tab: Page = page): Promise<void> => {
  await tab.clickNode(`[...document.querySelectorAll(".prosopon-item-open")].find((b) => b.textContent.includes("Pear porridge"))`);
  await says("80 g oats", tab);
};
/** Opens the form of the recipe that `tab` shows. */
const edit = async (tab: Page = page): Promise<void> => {
  await tap("More", tab);
  await still(tab);
  await tap("Edit", tab);
  await says("Add ingredient", tab);
};
const MENU_ACT = `document.querySelector("[role=menuitem].prosopon-destructive")`;
const remove = async (tab: Page = page): Promise<void> => {
  await tap("More", tab);
  await still(tab);
  await tap("Delete", tab);
  await says("It goes for everyone", tab);
  await still(tab);
  await tab.clickNode(MENU_ACT);
  await says("Removed.", tab);
};

phone.scene("the list, searched, and narrowed to nothing", async () => {
  await open();
  await middle(QUIET);
  await everyWidth("list");
  await pressMiddle();
  await says("A change that is not kept is listed here.");
  await everywhere("panel-quiet");
  await pressMiddle();
  await shut();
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
  await everywhere("recipe-ticked");
  await tap("More");
  await shot("menu");
  await tap("Share");
  await page.waitFor(`document.querySelector(".prosopon-sheet-layer") === null`);
  await shot("shared");
});

phone.scene("a sheet follows a pull on its grabber, comes back from a short one and goes at a long one", async () => {
  await open();
  await openPorridge();
  await tap("More");
  await page.waitFor(`document.querySelector(".prosopon-sheet") !== null`);
  await still();
  await stands();
  const grabber = await page.evaluate<readonly [number, number]>(`(({ x, y, width, height }) => [x + width / 2, y + height / 2])(document.querySelector(".prosopon-grabber").getBoundingClientRect())`);
  const [x, y] = grabber;
  const top = (): Promise<number> => page.evaluate(`document.querySelector(".prosopon-sheet").getBoundingClientRect().top`);
  const rest = await top();
  await page.pointer("Down", grabber, "Finger");
  await page.pointer("Move", [x, y + 20], "Finger");
  await page.pointer("Move", [x, y + 40], "Finger");
  // The browser gives a finger's moves to the page once a frame.
  await page.waitFor(`Math.round(document.querySelector(".prosopon-sheet").getBoundingClientRect().top) === ${Math.round(rest + 40)}`);
  await shot("menu-pulled");
  // A finger that stops before it lets go flicks nothing.
  await page.evaluate(`new Promise((done) => setTimeout(done, 120))`);
  await page.pointer("Up", [x, y + 40], "Finger");
  await still();
  assert.equal(await top(), rest, "a short pull gives the sheet back");
  await page.pointer("Down", grabber, "Finger");
  for (let by = 40; by <= 240; by += 40) await page.pointer("Move", [x, y + by], "Finger");
  await page.pointer("Up", [x, y + 240], "Finger");
  await page.waitFor(`document.querySelector(".prosopon-sheet-layer") === null`);
  await says("80 g oats");
  await tap("More");
  await page.waitFor(`document.querySelector(".prosopon-sheet") !== null`);
  await still();
  await stands();
  await page.pointer("Down", grabber, "Finger");
  await page.pointer("Up", grabber, "Finger");
  await page.waitFor(`document.querySelector(".prosopon-sheet-layer") === null`);
});

phone.scene("the focus goes back over two sheets, a pull ends with its sheet, and Undo is done once", async () => {
  await open();
  await openPorridge();
  const holds = (words: string): Promise<void> => page.waitFor(`document.activeElement.textContent === ${JSON.stringify(words)}`);
  await tap("More");
  await still();
  await tap("Edit");
  await page.waitFor(`document.querySelector(".prosopon-field-input") !== null`);
  await still();
  await page.press("Escape");
  await still();
  await holds("More");
  await tap("More");
  await page.waitFor(`document.querySelector(".prosopon-sheet") !== null`);
  await still();
  await stands();
  const [x, y] = await page.evaluate<readonly [number, number]>(`(({ x, y, width, height }) => [x + width / 2, y + height / 2])(document.querySelector(".prosopon-grabber").getBoundingClientRect())`);
  await page.pointer("Down", [x, y], "Finger");
  await page.pointer("Move", [x, y + 40], "Finger");
  await page.press("Escape");
  await still();
  await page.press("Enter");
  await still();
  await page.pointer("Move", [x, y + 200], "Finger");
  await page.pointer("Up", [x, y + 200], "Finger");
  await still();
  assert.equal(await page.evaluate(`document.querySelectorAll(".prosopon-sheet").length`), 1, "the pull on the sheet that went shuts no other");
  await tap("Delete");
  await says("It goes for everyone");
  await page.clickNode(MENU_ACT);
  await says("Removed.");
  await page.evaluate(`document.querySelector(".prosopon-toastact").focus()`);
  await page.press("Enter");
  await page.press("Enter");
  await says("Pear porridge");
  await still();
  assert.equal(await page.evaluate(`[...document.querySelectorAll(".prosopon-item-open")].filter((row) => row.textContent.includes("Pear porridge")).length`), 1);
});

phone.scene("deleted, undone, and the box emptied", async () => {
  await open();
  await openPorridge();
  await tap("More");
  await still();
  // The press that asks, made again at the same place, meets the answer that changes nothing.
  const asking = await page.evaluate<number>(`(({ top, height }) => top + height / 2)(${MENU_ACT}.getBoundingClientRect())`);
  await tap("Delete");
  await says("It goes for everyone");
  await shot("delete-asked");
  assert.equal(await page.evaluate(`document.elementFromPoint(40, ${asking}).closest("button").textContent`), "Keep it");
  await page.clickNode(MENU_ACT);
  await says("Removed.");
  await shot("deleted");
  await tap("Undo");
  await says("Pear porridge");
  await gone();
  await shot("undone");
  for (let left = 3; left > 0; left -= 1) {
    await page.clickNode(`document.querySelector(".prosopon-item-open")`);
    await page.waitFor(`document.querySelector("[role=checkbox]") !== null`);
    await remove();
  }
  await says("No recipes yet");
  await shot("list-empty");
  // The notice leaves by itself, and the open sheet under it must not move.
  await tap("Add");
  await says("Add ingredient");
  await still();
  const at = `[...document.querySelectorAll(".prosopon-sheet button")].find((b) => b.textContent === "Add ingredient").getBoundingClientRect().top`;
  const top = await page.evaluate(at);
  await gone();
  assert.equal(await page.evaluate(at), top, "a notice that leaves moves the sheet");
});

const barred = (): Promise<() => Promise<void>> =>
  page.beforeEveryDocument(`indexedDB.open = () => { throw new DOMException("not here", "SecurityError"); };`);

phone.scene("added, and neither the device nor the box has it: the page says that it still tries", async () => {
  const undo = await barred();
  await open("?answer=held");
  await add(page, "Ada's flatbread");
  // News that would change a row in view waits behind the line that offers it.
  await page.waitFor(`document.body.innerText.includes("1 update")`, { timeout: 15000 });
  await tap("Show");
  await says("Not saved yet. Still trying.");
  await shot("still-trying");
  await undo();
});

const REFUSED = "Only the owner of the box can change it.";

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
  await middle("1 change was not kept");
  await shot("removed-refused");
  await page.viewport(1280, 800);
  await shot("removed-refused-desk");
  await page.viewport(PHONE[0], PHONE[1]);
  await pressMiddle();
  await shot("removed-refused-panel");
  await openUnkept("Pear porridge");
  await says("Delete this recipe?");
  await still();
  assert.equal(await page.evaluate(`document.querySelectorAll(".prosopon-sheet").length`), 1, "the question takes the panel's place");
  await shot("removed-refused-asked");
  // Refused once more, and asked again.
  await page.clickNode(MENU_ACT);
  await middle("1 change was not kept");
  await gone(1000);
  await pressMiddle();
  await openUnkept("Pear porridge");
  await says("Delete this recipe?");
  await still();
  await tap("Keep it");
  await middle(QUIET);
  await shut();
  await says("Pear porridge");
});

phone.scene("removed, undone and then refused: the recipe is there, and Keep it ends what the bar says", async () => {
  await open("?answer=refused");
  await openPorridge();
  await remove();
  await tap("Undo");
  await middle("1 change was not kept");
  await shut();
  await pressMiddle();
  await openUnkept("Pear porridge");
  await says("Delete this recipe?");
  await still();
  await tap("Keep it");
  await middle(QUIET);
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
  const under = (seen: "visible" | "hidden"): Promise<void> => page.waitFor(`getComputedStyle(document.querySelector("#time ~ .prosopon-once-left")).visibility === "${seen}"`);
  await under("hidden"); // while it is typed only Save says why
  await says("Time is a whole number of minutes");
  await page.evaluate(`document.querySelector("#title").focus()`);
  await under("visible");
  await shot("add-time-unfit");
});

phone.scene("added with the box out of reach, then edited", async () => {
  await open("?answer=offline");
  await tap("Add");
  await says("Ingredient");
  await page.type("#title", "Ada's flatbread");
  await page.type("#time", "20");
  await page.clickText(".prosopon-sheet button", "Dinner");
  await page.type("#ingredient-0", "200 g flour");
  await shot("add-filled");
  await page.clickText(".prosopon-sheet button", "Save");
  await page.waitFor(`document.querySelector(".prosopon-sheet-layer") === null`);
  await says("Ada's flatbread");
  await shot("added-offline");
  await page.clickNode(`[...document.querySelectorAll(".prosopon-item-open")].find((b) => b.textContent.includes("flatbread"))`);
  await says("200 g flour");
  await edit();
  await everywhere("edit");
  await page.type("#time", "5");
  await page.clickText(".prosopon-sheet button", "Save");
  await says("205 min");
});

/** Fills in the form of a new recipe, and leaves the press on Save. */
const fill = async (tab: Page, title: string): Promise<void> => {
  await tab.clickText("button", "Add");
  await says("Ingredient", tab);
  await tab.type("#title", title);
  await tab.type("#ingredient-0", "200 g flour");
};
const save = (tab: Page): Promise<void> => tab.clickText(".prosopon-sheet button", "Save");
/** Presses the row of the open panel that names `title`. */
const openUnkept = (title: string): Promise<void> =>
  page.clickNode(`[...document.querySelectorAll(".prosopon-sheet .prosopon-item-open")].find((b) => b.textContent.includes(${JSON.stringify(title)}))`);
const add = async (tab: Page, title: string): Promise<void> => {
  await fill(tab, title);
  await save(tab);
  await says(title, tab);
};

phone.scene("added, and there after a reload, after the tab is closed at once, and after it is killed", async () => {
  await open();
  await add(page, "Ada's flatbread");
  await page.reload();
  await says("Ada's flatbread");
  await shot("kept-reloaded");

  const closed = await phone.tab();
  await visit(closed);
  await fill(closed, "Closed at once");
  await save(closed);
  await closed.close();
  await visit(page);
  await says("Closed at once");

  const killed = await phone.tab();
  await visit(killed);
  await add(killed, "Killed soup");
  // The other tab shows it, so it is kept.
  await says("Killed soup");
  await killed.kill();
  await killed.close();
  await visit(page);
  await says("Killed soup");
});

phone.scene("added with the box out of reach: there after a reload and in a second tab, and the line goes when the box is back", async () => {
  await open("?answer=offline");
  await add(page, "Ada's flatbread");
  const other = await phone.tab();
  await visit(other, "?answer=offline");
  await says("Ada's flatbread", other);
  await add(page, "Bean soup");
  await says("Bean soup", other);
  await page.reload();
  await says("Bean soup");
  await says("Your changes are kept on this device");
  await shot("reloaded-offline");
  await other.close();
  await visit(page);
  await says("Bean soup");
  await page.waitFor(`!document.body.innerText.includes("Offline.")`);
});

phone.scene("a second tab shows an add, an edit and a removal without a press, and both write", async () => {
  await open();
  const other = await phone.tab();
  await visit(other);
  await add(page, "Ada's flatbread");
  await says("Ada's flatbread", other);
  await still(other);
  await other.screenshot(join(PICTURES, "second-tab.png"));
  await add(other, "Bread soup");
  await says("Bread soup");
  await openPorridge();
  await edit();
  await page.type("#title", "Plum porridge");
  await save(page);
  await says("Plum porridge", other);
  await page.waitFor(`document.querySelector(".prosopon-sheet-layer") === null`);
  await remove();
  await other.waitFor(`!document.body.innerText.includes("Plum porridge")`);
  await other.close();
});

phone.scene("a recipe deleted elsewhere while its form is open: the form stays, and Save puts the recipe back", async () => {
  await open();
  const other = await phone.tab();
  await visit(other);
  await openPorridge();
  await edit();
  await page.type("#time", "5");
  await openPorridge(other);
  await remove(other);
  await page.waitFor(`document.querySelector("h1").textContent === "Recipes"`);
  assert.equal(await page.evaluate(`document.activeElement.id`), "time", "the person goes on typing");
  await still();
  await shot("deleted-elsewhere");
  await save(page);
  await says("Pear porridge", other);
  await other.close();
});

phone.scene("no room: the page says that nothing is kept, and keeps the recipe by itself once there is room", async () => {
  await page.navigate("about:blank");
  await page.forget(origin);
  // Set before the first write, because the browser remembers for a while how much room it counted.
  await page.quota(origin, 2000000);
  await visit(page);
  // Something else of this origin takes all the room.
  await page.evaluate(`new Promise((full) => {
    const open = indexedDB.open("other");
    open.onupgradeneeded = () => open.result.createObjectStore("all", { autoIncrement: true });
    open.onsuccess = () => {
      const fill = (size) => {
        if (size < 100) return full(null);
        const adding = open.result.transaction("all", "readwrite");
        adding.objectStore("all").add(crypto.getRandomValues(new Uint8Array(size)));
        adding.oncomplete = () => fill(size);
        adding.onabort = () => fill(size / 2);
      };
      fill(60000);
    };
  })`);
  await add(page, "Ada's flatbread");
  await says("Not kept: this device has no room left.");
  await shot("no-room");
  await page.quota(origin, null);
  await page.waitFor(`!document.body.innerText.includes("Not kept")`);
  await says("Ada's flatbread");
  await page.reload();
  await says("Ada's flatbread");
});

phone.scene("added and edited and refused: every page says so, and a row of the panel opens what was written", async () => {
  await open("?answer=refused");
  await fill(page, "Ada's flatbread");
  await save(page);
  await middle("1 change was not kept");
  await shut();
  await shot("added-refused");
  await pressMiddle();
  await says(REFUSED);
  await openUnkept("flatbread");
  await says("Add ingredient");
  await still();
  assert.equal(await page.evaluate(`document.querySelector("#ingredient-0").value`), "200 g flour");
  await shot("added-refused-again");
  await page.press("Escape");
  await shut();
  await openPorridge();
  await edit();
  await page.evaluate(`document.querySelector("#title").select()`);
  await page.type("#title", "Plum porridge");
  await save(page);
  await shut();
  await middle("2 changes were not kept");
  await shot("edited-refused");
  await tap("Recipes");
  await page.clickNode(`[...document.querySelectorAll(".prosopon-item-open")].find((b) => b.textContent.includes("Rhubarb fool"))`);
  await page.waitFor(`document.querySelector("h1").textContent === "Rhubarb fool"`);
  await middle("2 changes were not kept");
  await everyWidth("said-elsewhere");
  await pressMiddle();
  await says(REFUSED);
  await everyWidth("said-panel");
  await openUnkept("Plum porridge");
  await page.waitFor(`document.querySelector("#title")?.value.includes("Plum porridge")`);
  await still();
  assert.equal(await page.evaluate(`document.querySelectorAll(".prosopon-sheet").length`), 1, "the panel is shut under the form");
  await shot("said-opened");
  // A refusal is of one opening of the page, so nothing is said of it after a reload.
  await page.reload();
  await says("Pear porridge");
  await middle(QUIET);
});

const SENTENCE = `document.querySelector(".prosopon-topline-says > button")`;
const sentence = (words: string): Promise<void> => page.waitFor(`${SENTENCE}?.textContent === ${JSON.stringify(words)}`);
/** Where each line of the page stands in the window, and how far the page is scrolled. */
const LINES = `[...document.querySelectorAll(".prosopon-topped > .prosopon-shell :is(h1, h2, li)")].map((e) => Math.round(e.getBoundingClientRect().top))`;
const lines = (): Promise<number[]> => page.evaluate(LINES);
const scrolled = (): Promise<number> => page.evaluate(`document.scrollingElement.scrollTop`);
/** The lines and the scroll in the last frame before the sentence comes or goes, and the lines in the first two after. */
const turning = (to: "comes" | "goes"): string => `new Promise((done) => {
  const now = () => [${LINES}, document.scrollingElement.scrollTop];
  let before = now();
  const frame = () => {
    if ((${SENTENCE} === null) === ${to === "comes"}) { before = now(); requestAnimationFrame(frame); return; }
    const first = ${LINES};
    requestAnimationFrame(() => done([...before, first, ${LINES}]));
  };
  frame();
})`;

for (const [where, height, from] of [
  ["at its top", 460, "0"],
  ["in its middle", 460, "60"],
  ["at its end", 460, "document.scrollingElement.scrollHeight"],
  ["shorter than the window", 844, "0"],
] as const)
  phone.scene(`a refusal says itself over a page ${where}, and no line of the page moves as it comes and goes`, async () => {
    await open("?answer=refused");
    await page.viewport(360, height);
    await openPorridge();
    await page.evaluate(`document.scrollingElement.scrollTo(0, ${from})`);
    const start = await scrolled();
    await edit();
    await page.evaluate(`document.querySelector("#title").select()`);
    await page.type("#title", "Plum porridge");
    await page.evaluate(`window.turning = ${turning("comes")}, 0`);
    await save(page);
    const [before, scroll, first, second] = await page.evaluate<[number[], number, number[], number[]]>(`window.turning`);
    assert.equal(scroll, start, "the form left the page where it was");
    assert.equal(start > 0, from !== "0");
    assert.deepEqual([first, second], [before, before], "it comes");
    await sentence(`Plum porridge was not saved. ${REFUSED}`);
    await shot(`sentence-${where.replaceAll(" ", "-")}`);
    // One scroll up shows what it covers.
    const at = await scrolled();
    if (from === "0") {
      await page.evaluate(`document.scrollingElement.scrollTo(0, 0)`);
      const [end, top] = await page.evaluate<[number, number]>(`[${SENTENCE}.getBoundingClientRect().bottom, ${LINES}[0]]`);
      assert.ok(top >= end, `the first line at ${top} is under the sentence, which ends at ${end}`);
      await shot(`sentence-${where.replaceAll(" ", "-")}-up`);
      // A long page is pressed where it was, and a short one with those lines in view.
      if (where === "at its top") await page.evaluate(`document.scrollingElement.scrollTo(0, ${at})`);
      await page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))`);
    }
    const stood = await lines();
    await page.evaluate(`window.held = document.activeElement, window.turning = ${turning("goes")}, 0`);
    await page.clickNode(SENTENCE);
    const [last, , gone, next] = await page.evaluate<[number[], number, number[], number[]]>(`window.turning`);
    assert.deepEqual([last, gone, next], [stood, stood, stood], "it goes");
    await says(REFUSED);
    await still();
    await page.press("Escape");
    await shut();
    assert.deepEqual(await lines(), stood, "the panel goes");
    assert.equal(await page.evaluate(`document.activeElement === window.held`), true, "the focus is where it was");
    assert.equal(await page.evaluate(`${SENTENCE} === null`), true, "it is said once");
    await page.viewport(PHONE[0], PHONE[1]);
  });

/** The middle of an element in the window. */
const centre = (finder: string): Promise<[number, number]> =>
  page.evaluate(`(() => { const r = ${finder}.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
const raw = async (at: [number, number]): Promise<void> => {
  await page.pointer("Down", at, "Finger");
  await page.pointer("Up", at, "Finger");
};

phone.scene("a press as the sentence or the page comes does nothing, and the same press does its work half a second later", async () => {
  const BOX = `document.querySelector(".prosopon-topped > .prosopon-shell [role=checkbox]")`;
  const ticked = (): Promise<string> => page.evaluate(`${BOX}.getAttribute("aria-checked")`);
  await open("?answer=refused");
  await stands();
  const row = await centre(`[...document.querySelectorAll(".prosopon-item-open")].find((b) => b.textContent.includes("Pear porridge"))`);
  await page.evaluate(`window.box = new Promise((done) => {
    const frame = () => (${BOX} === null ? requestAnimationFrame(frame) : requestAnimationFrame(() => done(true)));
    frame();
  }), 0`);
  await raw(row);
  await page.evaluate(`window.box`);
  const box = await centre(BOX);
  await raw(box);
  await stands();
  assert.equal(await ticked(), "false", "the page had just come");
  await raw(box);
  await page.waitFor(`${BOX}.getAttribute("aria-checked") === "true"`);

  await edit();
  await page.evaluate(`document.querySelector("#title").select()`);
  await page.type("#title", "Plum porridge");
  await page.evaluate(`window.turning = ${turning("comes")}, 0`);
  await save(page);
  await page.evaluate(`window.turning`);
  const at = await centre(SENTENCE);
  await raw(at);
  await stands();
  assert.equal(await page.evaluate(`${SENTENCE} === null`), false, "the sentence had just come");
  await shut();
  await raw(at);
  await says(REFUSED);
  assert.equal(await page.evaluate(`${SENTENCE} === null`), true);
});

phone.scene("two refusals are one sentence, on the page where the person is, and a new one says itself again", async () => {
  await open("?answer=refused");
  await add(page, "Ada's flatbread");
  await add(page, "Bean soup");
  await middle("2 changes were not kept");
  await page.waitFor(`${SENTENCE}?.textContent.endsWith("and 1 more were not kept.")`);
  await openPorridge();
  await everyWidth("sentence");
  await pressMiddle();
  await pressMiddle();
  await shut();
  await edit();
  await page.evaluate(`document.querySelector("#title").select()`);
  await page.type("#title", "Plum porridge");
  await save(page);
  await sentence(`Plum porridge was not saved. ${REFUSED}`);
  // Four lines of it at most, however large the text; the panel has the rest.
  await page.viewport(360, 740);
  await page.textSize(32);
  await shot("sentence-refused-narrow-large");
  await page.textSize(16);
  await page.viewport(PHONE[0], PHONE[1]);
  // A key's press on it takes away what had the focus, which then goes to the middle.
  await page.evaluate(`${SENTENCE}.focus()`);
  await page.press("Enter");
  await page.waitFor(`${SENTENCE} === null`);
  await still();
  await page.press("Escape");
  await shut();
  assert.equal(await page.evaluate(`document.activeElement === ${MIDDLE}`), true, "the focus is on the middle");
});

phone.scene("a page that may keep nothing says so at the write and under More", async () => {
  const undo = await barred();
  await open();
  await add(page, "Ada's flatbread");
  await says("Not kept: this browser does not let the page keep anything.");
  // The box is out of reach while the device keeps nothing (`web/src/recipes/main.ts`).
  await middle("Offline");
  await shot("not-allowed");
  await openPorridge();
  await edit();
  await page.evaluate(`document.querySelector("#title").select()`);
  await page.type("#title", "Plum porridge");
  await save(page);
  await shut();
  await says("Not kept: this browser");
  await shot("not-allowed-edit");
  await undo();
});

phone.scene("a forgetting that the browser refuses says so, and the box is as it was", async () => {
  await open();
  await add(page, "Ada's flatbread");
  const forget = async (): Promise<void> => {
    await tap("More");
    await tap("Forget everything");
    await says("This cannot be undone.");
    await page.clickNode(MENU_ACT);
  };
  const refuses = (name: string): Promise<unknown> =>
    page.evaluate(`IDBObjectStore.prototype.clear = () => { throw new DOMException("no", ${JSON.stringify(name)}); }`);
  await refuses("QuotaExceededError");
  await forget();
  await says("Not forgotten: this device has no room left.");
  await says("Ada's flatbread");
  await still();
  await shot("not-forgotten");
  await refuses("SecurityError");
  await forget();
  await says("Not forgotten: this browser does not let the page forget.");
  await page.reload();
  await says("Ada's flatbread");
});

phone.scene("everything is forgotten, in every tab", async () => {
  await open();
  const other = await phone.tab();
  await visit(other);
  await add(page, "Ada's flatbread");
  await says("Ada's flatbread", other);
  await tap("More");
  await says("Forget everything");
  await shot("keeping");
  await tap("Forget everything");
  await says("This cannot be undone.");
  await shot("forget-asked");
  await page.clickNode(MENU_ACT);
  for (const tab of [page, other]) {
    await tab.waitFor(`!document.body.innerText.includes("flatbread") && document.body.innerText.includes("Pear porridge")`);
  }
  await shot("forgotten");
  await visit(page);
  assert.equal(await page.evaluate(`document.body.innerText.includes("flatbread")`), false);
  await other.close();
});
