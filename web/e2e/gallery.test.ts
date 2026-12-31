/**
 * The gallery (`web/run.sh gallery`): every piece in every state it has, photographed at a phone's width and at a desk's,
 * in both themes.
 * The pictures are checked in under `web/e2e/gallery/`; the scene writes them there, so a change to a piece shows as a
 * change to a picture. `zbarimg` reads the codes back from the pictures, as a camera would.
 */

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PHONE, suite } from "../harness/harness";
import { serve } from "./apps";

const DESK: readonly [number, number] = [1280, 800];
const PICTURES = join("web", "e2e", "gallery");
const BASE = await serve("gallery");
mkdirSync(PICTURES, { recursive: true });

const phone = await suite("gallery", PHONE);

/** What the browser holds on the button of an entry in each of these states. The mark of a press that waits is the attribute
 * the host sets; a wait of the view's own is drawn from Rust, and marked too where both stand. */
const HELD: readonly (readonly [state: string, mark: string])[] = [
  ["pressed", "active"], ["keyboard ring", "focus-visible"], ["waiting", "busy"],
  ["own wait, pressed", "active"], ["own wait, keyboard ring", "focus-visible"], ["own wait, marked", "busy"],
];

/** Makes each entry's button what its heading says, and stops what then moves at one time, so a picture is the same every time. */
const hold = async (): Promise<void> => {
  await phone.page.evaluate(`for (const [state, mark] of ${JSON.stringify(HELD)})
    for (const h of document.querySelectorAll(".example > h2"))
      if (h.textContent.endsWith("_button: " + state)) h.parentElement.querySelector("button").dataset.held = mark`);
  await phone.page.force({ '[data-held="active"]': ["active"], '[data-held="focus-visible"]': ["focus", "focus-visible"] });
  await phone.page.evaluate(`{
    for (const button of document.querySelectorAll('[data-held="busy"]')) button.setAttribute("aria-busy", "true");
    for (const waits of document.querySelectorAll('[aria-busy="true"]'))
      for (const a of waits.getAnimations({ subtree: true })) { a.pause(); a.currentTime = 1000; }
  }`);
};

/** The page's whole height at `size`'s width, photographed in one picture into `file`, with `rules` in a sheet of the page's own. */
const photograph = async (file: string, size: readonly [number, number], scheme: "light" | "dark", rules = ""): Promise<void> => {
  await phone.page.colorScheme(scheme);
  await phone.page.viewport(size[0], size[1]);
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
  await phone.page.evaluate(`document.head.append(Object.assign(document.createElement("style"), { textContent: ${JSON.stringify(rules)} }))`);
  // What enters has come to rest; what turns while it waits goes on for ever.
  await phone.page.still();
  const height = await phone.page.evaluate<number>(`document.documentElement.scrollHeight`);
  await hold();
  await phone.page.viewport(size[0], Math.max(size[1], height));
  await phone.page.screenshot(file);
};

phone.scene("every entry is headed by its piece and its state", async () => {
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
  const heads = await phone.page.evaluate<string[]>(`[...document.querySelectorAll(".example > h2")].map(h => h.textContent)`);
  assert.equal(new Set(heads).size, heads.length, "each piece and state is listed once");
  assert.ok(heads.every((head) => head.includes(": ")));
});

phone.scene("the gallery at a phone's width and at a desk's, in both themes", async () => {
  await photograph(join(PICTURES, "phone.png"), PHONE, "light");
  await photograph(join(PICTURES, "phone-dark.png"), PHONE, "dark");
  await photograph(join(PICTURES, "desk.png"), DESK, "light");
  await photograph(join(PICTURES, "desk-dark.png"), DESK, "dark");
});

phone.scene("a word that a picture shows and news says is heard once", async () => {
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
  assert.equal(await phone.page.evaluate(`document.querySelector(".frame.senses").textContent`), "PelicanPelican");
  assert.deepEqual(await phone.page.heard(".frame.senses"), ["Pelican"]);
});

/** Every word the parts are drawn with: those in the library's rules and those on the page's elements, without its name. */
const WORDS = `(() => {
  const rules = (list) => [...list].flatMap((rule) => [rule.selectorText ?? "", ...(rule.cssRules ? rules(rule.cssRules) : [])]);
  const written = [...document.styleSheets].flatMap((sheet) => rules(sheet.cssRules)).join(" ").match(/\\.prosopon-[a-z-]+/g).map((name) => name.slice(1));
  const drawn = [...document.querySelectorAll("[class]")].flatMap((e) => [...e.classList]).filter((name) => name.startsWith("prosopon-"));
  return [...new Set([...written, ...drawn])].map((name) => name.slice("prosopon-".length)).sort();
})()`;

phone.scene("a page's rules for the words of the parts reach no part, and the library's rules reach nothing the page names", async () => {
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
  const words = await phone.page.evaluate<string[]>(WORDS);
  for (const word of ["place", "item", "bar", "short", "button"]) assert.ok(words.includes(word), word);

  const plain = await phone.page.evaluate<string[]>(`[...document.querySelectorAll("[class]:not(.frame, .example)")].flatMap((e) => [...e.classList]).filter((name) => !name.startsWith("prosopon-"))`);
  // `people` and `dial` are the words that the catalogue, as a page, gives a layout and a drawing for its own rules.
  assert.deepEqual([...new Set(plain)].sort(), ["dial", "people"], "a part draws a plain word");

  const styled = await phone.page.evaluate<string[]>(`(() => {
    const look = (name) => {
      const e = Object.assign(document.createElement("div"), { className: name });
      document.body.append(e);
      const read = [null, "::before", "::after"].map((part) => { const s = getComputedStyle(e, part); return [...s].map((p) => s.getPropertyValue(p)).join(";"); }).join();
      e.remove();
      return read;
    };
    const bare = look("");
    return ${JSON.stringify(words)}.filter((word) => look(word) !== bare);
  })()`);
  assert.deepEqual(styled, [], "the library's sheet styles a word of the page");

  // The gallery's own frames are named by the piece they hold, and they are the page's.
  const rules = words.map((word) => `.${word}:not(.frame) { position: fixed !important; inset: 0 !important; z-index: 9999 !important; background: red !important; }`).join("\n");
  const pictures = mkdtempSync(join(tmpdir(), "names-"));
  for (const [name, size, scheme] of [["phone", PHONE, "light"], ["desk", DESK, "dark"]] as const) {
    const file = join(pictures, `${name}.png`);
    await photograph(file, size, scheme, rules);
    const drawn = join(PICTURES, scheme === "dark" ? `${name}-dark.png` : `${name}.png`);
    assert.ok(readFileSync(file, "base64") === readFileSync(drawn, "base64"), `${file} is not ${drawn}`);
  }
  const covered = await phone.page.evaluate<string>(`(() => {
    const e = Object.assign(document.createElement("div"), { className: "place" });
    document.body.append(e);
    return getComputedStyle(e).position;
  })()`);
  assert.equal(covered, "fixed", "the page's rules hold for what the page names");
});

// The texts of the gallery's codes, as `components::code` states them.
const CODES = ["https://example.test/#join", `https://example.test/#join.${"0123456789abcdef".repeat(8)}`];

phone.scene("a camera reads each code from the drawn picture, in both themes", async () => {
  for (const name of ["phone", "phone-dark"]) {
    const read = execFileSync("zbarimg", ["--raw", "-q", join(PICTURES, `${name}.png`)], { encoding: "utf8" });
    assert.deepEqual(read.trim().split("\n").sort(), [...CODES].sort(), name);
  }
});

/** Where the bar and the line at its value end, for each such row, and every bar's length, as the page is written `dir`. */
const measured = (dir: "ltr" | "rtl"): Promise<{ bars: number[]; lines: number[]; scales: number[] }> =>
  phone.page.evaluate(`(() => {
    document.documentElement.dir = "${dir}";
    const box = (e) => e.getBoundingClientRect();
    // From the start of the scale, so that a mirror gives the same numbers.
    const end = (e) => "${dir}" === "ltr" ? box(e).right - box(e.parentElement).left : box(e.parentElement).right - box(e).left;
    const ends = (what) => [...document.querySelectorAll(what)].map((e) => Math.round(end(e) * 8) / 8);
    return {
      bars: ends(".prosopon-scale > .prosopon-bar"),
      lines: ends(".prosopon-scale > .prosopon-against"),
      // How many starts and lengths the scales of each list have between them.
      scales: [...document.querySelectorAll(".prosopon-pile:has(.prosopon-scale)")].map((list) => new Set([...list.querySelectorAll(".prosopon-scale")].map((e) => [Math.round(box(e).left), Math.round(box(e).width)].join())).size),
    };
  })()`);

phone.scene("a line at a bar's value ends where the bar ends, the scales of a list have one start and one length, and right-to-left is the mirror", async () => {
  for (const [width, height] of [PHONE, DESK]) {
    await phone.page.viewport(width, height);
    await phone.page.navigate(BASE);
    await phone.page.waitFor(`document.querySelectorAll(".prosopon-scale").length > 0`);
    const drawn = await measured("ltr");
    assert.deepEqual(new Set(drawn.scales), new Set([1]));
    assert.ok(drawn.lines.some((line) => drawn.bars.includes(line)));
    assert.deepEqual(await measured("rtl"), drawn);
  }
});

phone.scene("a bar goes to its new place and nothing else on the page moves", async () => {
  await phone.page.viewport(PHONE[0], PHONE[1]);
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".prosopon-scale").length > 0`);
  await phone.page.still();
  const moved = await phone.page.evaluate<{ part: number; others: number }>(`(async () => {
    const all = [...document.querySelectorAll(".example, .prosopon-item, .prosopon-item *")];
    const boxes = () => all.map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].join(); });
    const bar = document.querySelector(".prosopon-bar");
    const before = boxes();
    bar.style.setProperty("--p", "0.2");
    bar.getBoundingClientRect();
    for (const a of bar.getAnimations()) { a.pause(); a.currentTime = 100; }
    const part = bar.getBoundingClientRect().width / bar.parentElement.getBoundingClientRect().width;
    const after = boxes();
    return { part, others: all.filter((e, n) => e !== bar && before[n] !== after[n]).length };
  })()`);
  assert.equal(moved.others, 0);
  assert.ok(moved.part > 0.2 && moved.part < 0.82, `on its way at ${moved.part}`);
});

phone.scene("an item keeps its height and its title's place when its press is spent", async () => {
  await phone.page.viewport(PHONE[0], PHONE[1]);
  await phone.page.navigate(BASE);
  await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
  const [pressed, spent] = await phone.page.evaluate<number[][]>(`[...document.querySelectorAll(".example > h2")]
    .find((h) => h.textContent === "item: a long title that wraps, with its press and with it spent")
    .parentElement.querySelectorAll(".prosopon-item").values().map((item) => {
      const row = item.getBoundingClientRect();
      const title = item.querySelector(".prosopon-item-title").getBoundingClientRect();
      return [row.height, title.x - row.x, title.y - row.y, title.width, title.height];
    }).toArray()`);
  assert.deepEqual(spent, pressed);
});

phone.scene("a press anywhere on a row that opens reaches what opens it, or the row's own press", async () => {
  for (const [width, height] of [PHONE, DESK]) {
    await phone.page.viewport(width, height);
    await phone.page.navigate(BASE);
    await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
    const reached = await phone.page.evaluate<string[]>(`[...document.querySelectorAll(".prosopon-item:has(> .prosopon-item-open), .prosopon-unfolds-head")].flatMap((row) => {
      row.scrollIntoView({ block: "center" });
      const r = row.getBoundingClientRect();
      const found = new Set();
      // A link among the facts takes the presses on its own words and line, and the row the others.
      const own = (link) => {
        const words = document.createRange();
        words.selectNodeContents(link);
        const box = link.getBoundingClientRect();
        // As high as its box on the line, which is a thumb's height, and the lines of a link that wraps.
        const line = link.closest(".prosopon-joint").getBoundingClientRect();
        return box.width <= words.getBoundingClientRect().width + 1 && box.height <= line.height + 2;
      };
      for (let y = r.top + 2; y < r.bottom - 2; y += 4)
        for (let x = r.left + r.width / 4; x < r.right - r.width / 4; x += 4) {
          const at = document.elementFromPoint(x, y);
          const link = at.closest(".prosopon-link");
          const target = link ? (own(link) ? link : null) : at.closest(".prosopon-item-open, .prosopon-item-press, .prosopon-unfolds-title, .prosopon-unfolds-head button");
          found.add(target?.tagName ?? row.textContent);
        }
      return [...found];
    })`);
    assert.deepEqual(reached.filter((what) => !["BUTTON", "A"].includes(what)), []);
  }
});

phone.scene("from 320 to 1280 px, a time keeps to its row's words, and no line starts or ends with the mark between two facts", async () => {
  for (const look of ["", readFileSync(join("web", "looks", "warm", "tokens.css"), "utf8")]) {
    await phone.page.viewport(...PHONE);
    await phone.page.navigate(BASE);
    await phone.page.waitFor(`document.querySelectorAll(".example").length > 0`);
    await phone.page.evaluate(`document.head.append(Object.assign(document.createElement("style"), { textContent: ${JSON.stringify(look)} }))`);
    await phone.page.evaluate(`document.fonts.ready.then(() => true)`);
    const beside = new Set<number>();
    for (let width = 320; width <= 1280; width += 32) {
      await phone.page.viewport(width, 800);
      const { rows, runs, wrong } = await phone.page.evaluate<{ rows: { title: string; beside: boolean }[]; runs: number; wrong: string[] }>(`(() => {
        const box = (e) => e.getBoundingClientRect();
        const words = (e) => { const range = document.createRange(); range.selectNodeContents(e); return range.getClientRects(); };
        const wrong = [];
        const rows = [...document.querySelectorAll(".prosopon-item, .prosopon-unfolds-head")].flatMap((row) => {
          const when = row.querySelector(".prosopon-when");
          if (!when || when.getClientRects().length === 0) return [];
          const title = row.querySelector(".prosopon-item-title, .prosopon-unfolds-title");
          const name = title.textContent;
          const [first] = words(title);
          const at = words(when)[0];
          const beside = at.top < first.bottom;
          if (beside ? at.left < Math.max(...[...words(title)].map((line) => line.right)) : at.top < box(title).bottom - 1) wrong.push(name + ": the time is over the title");
          const lines = new Set([...words(when)].map((line) => Math.round(line.top))).size;
          when.style.whiteSpace = "nowrap";
          const whole = words(when)[0].width;
          when.style.whiteSpace = "";
          const press = row.querySelector(".prosopon-item-press");
          if (!press && lines > 1 && whole < box(row).width / 2 - 24) wrong.push(name + ": the time is broken");
          const letters = document.createTreeWalker(title, NodeFilter.SHOW_TEXT).nextNode();
          for (const word of letters.data.matchAll(/\\S+/g)) {
            const range = document.createRange();
            range.setStart(letters, word.index);
            range.setEnd(letters, word.index + word[0].length);
            if (beside && range.getClientRects().length > 1) wrong.push(name + ": a word of the title is broken");
          }
          const height = box(row).height;
          const twin = row.closest(".prosopon-pile") && [...row.closest(".prosopon-pile").querySelectorAll(".prosopon-item")].find((other) => other !== row && other.querySelector(".prosopon-item-title").textContent === name);
          if (beside && twin && box(twin).height !== height) wrong.push(name + ": a write that is slow moves the row");
          return [{ title: name, beside }];
        });
        let runs = 0;
        for (const run of document.querySelectorAll(".prosopon-facts:has(> .prosopon-fact, > .prosopon-when), .prosopon-run")) {
          const style = getComputedStyle(run);
          const cut = style.clipPath.match(/[\\d.]+px\\)$/);
          if (!cut || style.display === "contents") continue;
          runs += 1;
          const start = box(run).left + parseFloat(cut[0]);
          const when = run.querySelector(":scope > .prosopon-when");
          if (when?.getClientRects().length && Math.abs(words(when)[0].left - start) > 0.5) wrong.push(when.textContent + ": it starts beside the facts' edge");
          for (const fact of run.querySelectorAll(".prosopon-fact")) {
            if (getComputedStyle(fact, "::before").content === "none") continue;
            const lead = parseFloat(getComputedStyle(fact).paddingInlineStart);
            const before = fact.previousElementSibling ?? fact.parentElement.previousElementSibling;
            const follows = [...before.getClientRects()].at(-1)?.bottom > box(fact).top + 1;
            if (!follows && box(fact).left + lead > start + 1) wrong.push(fact.textContent + ": its mark starts a line");
          }
        }
        return { rows, runs, wrong };
      })()`);
      assert.deepEqual(wrong, [], `at ${width} px`);
      assert.ok(rows.length >= 5 && runs >= 5, "the rows with a time, and the runs of facts");
      if (rows.some((row) => row.beside)) beside.add(width);
    }
    assert.ok(!beside.has(320) && beside.has(1280), "a time stands under its title on a phone and on its line at a desk");
  }
});
