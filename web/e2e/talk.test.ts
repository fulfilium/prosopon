/**
 * The end of a talk as the runtime holds it (`web/src/prosopon/scroll.ts`), with the phone's keyboard at the foot of the
 * window (`floor.ts`), under the real stylesheet. The page is written by hand after what `components::talk` draws in a
 * `Body::Writing`, and the scene plays the program: it adds a message and settles the step. Which rows wait for the reader
 * is Rust's to say (`crates/viewtree/tests/behind.rs`). The last scene holds that a second reading of the foot of a still
 * page, tiled or not, writes nothing.
 */

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PHONE, serveSite, suite } from "../harness/harness";

const app = await suite("talk", PHONE);

const site = mkdtempSync(join(tmpdir(), "prosopon-talk-"));
for (const [from, to] of [["web/serve.mjs", "serve.mjs"], ["web/src/prosopon/tokens.css", "tokens.css"], ["web/src/wire/generated/components.css", "components.css"]] as const)
  copyFileSync(from, join(site, to));
const parts = ["scroll", "floor"].map(name => `web/src/prosopon/${name}.ts`);
execFileSync("esbuild", [...parts, "--bundle", "--splitting", "--format=esm", "--target=es2022", `--outdir=${site}`], { encoding: "utf8" });
writeFileSync(
  join(site, "index.html"),
  `<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="stylesheet" href="tokens.css"><link rel="stylesheet" href="components.css"><style>body { margin: 0 }</style>
<div id="root"><section class="prosopon-shell prosopon-writing">
  <div class="prosopon-shell-bar" data-head=""><div class="prosopon-titled"><h1 class="prosopon-title">Ada</h1></div></div>
  <div class="prosopon-talk" role="log"><ul class="prosopon-pile prosopon-said"></ul></div>
  <div class="prosopon-write-foot" data-foot="bar"><div class="prosopon-field"><textarea class="prosopon-tap prosopon-field-input" rows="1" aria-label="Message" placeholder="Message"></textarea></div><button class="prosopon-button prosopon-main prosopon-tap">Send</button></div>
</section></div>
<script type="module">
  import { floor } from "./floor.js"
  import { scroll } from "./scroll.js"
  const box = document.scrollingElement, list = document.querySelector(".prosopon-said"), foot = document.querySelector(".prosopon-write-foot")
  const row = (side, words) => {
    const li = document.createElement("li")
    li.innerHTML = '<div class="prosopon-message prosopon-' + side + ' prosopon-first"><div class="prosopon-over"></div><p class="prosopon-bubble"></p><div class="prosopon-under"></div></div>'
    li.querySelector(".prosopon-bubble").textContent = words
    return li
  }
  floor.watch()
  window.talk = {
    // One step of a program: the messages it adds at the end, and whose step it is.
    // Answers whether the reader sent one, on which a page shows what waited.
    step: (cause, ...said) => { list.append(...said.map(([side, words]) => row(side, words))); return scroll.settle(box, cause) },
    // A step that changes how high message n is, as one that is being written, or whose steps a press opens.
    size: (cause, n, lines) => { list.children.item(n).querySelector(".prosopon-bubble").innerHTML = "word<br>".repeat(lines); return scroll.settle(box, cause) },
    // A picture that is loaded: the message is higher, and no step was made.
    loads: (n, px) => list.children.item(n).querySelector(".prosopon-bubble").append(Object.assign(document.createElement("div"), { style: "height: " + px + "px" })),
    // The reader sends one while a message of somebody else's came that is later than theirs.
    before: words => { list.lastElementChild.before(row("mine", words)); return scroll.settle(box, "Press") },
    // A step that is drawn while the page is hidden is not settled; the foot is measured when the page is shown.
    hidden: (...said) => { root.hidden = true; list.append(...said.map(([side, words]) => row(side, words))); root.hidden = false; dispatchEvent(new Event("resize")) },
    // A press such as "Newest", which asks for the end.
    end: () => scroll.move(box, root, { type: "End" }),
    // How far the last message ends above the box to write in, and where it begins below the bar.
    gap: () => Math.round(foot.getBoundingClientRect().top - list.lastElementChild.getBoundingClientRect().bottom),
    begins: () => {
      const head = document.querySelector("[data-head]")
      return Math.round(list.lastElementChild.getBoundingClientRect().top - head.getBoundingClientRect().bottom - parseFloat(getComputedStyle(head).marginBottom))
    },
    top: n => Math.round(list.children[n].getBoundingClientRect().top),
    foot: () => Math.round(innerHeight - foot.getBoundingClientRect().bottom),
    // The keyboard as a browser that lays it over the page tells it: only the visual viewport gets lower.
    keyboard: px => {
      const v = visualViewport, height = innerHeight - px
      Object.defineProperty(v, "height", { configurable: true, get: () => height })
      v.dispatchEvent(new Event("resize"))
    },
  }
</script></html>`,
);
// A page that only reads its foot, with what writes to it recorded. One that writes itself without an end never draws
// again, so past a thousand writes it is emptied, which ends the writing.
const still = (name: string, body: string): void =>
  writeFileSync(
    join(site, name),
    `<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="stylesheet" href="tokens.css"><link rel="stylesheet" href="components.css"><style>body { margin: 0 }</style>
<div id="root">${body}</div>
<script type="module">
  import { floor } from "./floor.js"
  window.written = []
  new MutationObserver(records => {
    window.written.push(...records.map(r => r.target.localName + " " + (r.attributeName ?? r.type)))
    if (window.written.length > 1000 && !window.looped) { window.looped = true; document.body.replaceChildren() }
  }).observe(document.documentElement, { subtree: true, childList: true, attributes: true })
  floor.watch()
</script></html>`,
  );
const lines = "<p>Line</p>".repeat(60);
still("room.html", `${lines}<div data-room></div>`);
still(
  "tiled.html",
  `<div class="prosopon-tiled" style="height: 600px">
    <div class="prosopon-tile" style="inset: 0 50% 0 0">${lines}<div data-room="held"></div></div>
    <div class="prosopon-tile" style="inset: 0 0 0 50%"><div role="log">${lines}</div><div data-room></div></div>
  </div>`,
);
const BASE = await serveSite(site);

const run = <T>(script: string): Promise<T> => app.page.evaluate<T>(`(() => { const t = window.talk; ${script} })()`);
// The value once the page has drawn, which is when an observer has heard of a new size.
const drawn = <T>(value: string): Promise<T> =>
  app.page.evaluate<T>(`new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(() => done((t => ${value})(window.talk))))))`);

const opened = async (): Promise<number> => {
  await app.page.viewport(PHONE[0], PHONE[1]);
  await app.page.navigate(BASE);
  await app.page.waitFor(`typeof window.talk === "object"`);
  await run(`t.step("Told", ...Array.from({ length: 30 }, (_, i) => [i % 3 ? "theirs" : "mine", "Message " + i]))`);
  const gap = await drawn<number>("t.gap()");
  assert.ok(gap >= 0 && gap < 60, `a talk opens at its end: the last message ends ${gap} px above the box to write in`);
  return gap;
};

app.scene("a message that comes to a reader at the end comes into view, and moves nothing for one who is further up", async () => {
  const gap = await opened();
  await run(`t.step("Told", ["theirs", "Good night"])`);
  assert.equal(await drawn("t.gap()"), gap, "the end stays where it was");

  await app.page.wheel(-900);
  await app.page.scrollSettled();
  const at = await drawn<number>("t.top(12)");
  assert.equal(await run(`return t.step("Told", ["theirs", "Are you there?"])`), false);
  assert.equal(await drawn("t.top(12)"), at, "what the reader reads stays where it was");
  assert.equal(await run(`return t.step("Press", ["mine", "Yes"])`), true, "what waited is shown with it");
  assert.equal(await drawn("t.gap()"), gap, "the reader's own message shows the end");
});

app.scene("a reader further up who asks for the end sees it, and it is held when the next message comes", async () => {
  const gap = await opened();
  await app.page.wheel(-900);
  await app.page.scrollSettled();
  assert.notEqual(await drawn("t.gap()"), gap, "the reader is further up");
  await run("t.end()");
  assert.equal(await drawn("t.gap()"), gap, "the end is in view");
  await run(`t.step("Told", ["theirs", "Good night"])`);
  assert.equal(await drawn("t.gap()"), gap, "the next message comes into view");
});

app.scene("what the reader sends shows the end, also when another person's message is later than theirs", async () => {
  const gap = await opened();
  await app.page.wheel(-900);
  await app.page.scrollSettled();
  assert.equal(await run(`return t.before("Yes")`), true);
  assert.equal(await drawn("t.gap()"), gap);
});

app.scene("a talk that was drawn while its page was hidden opens at its end when the page is shown", async () => {
  await app.page.viewport(PHONE[0], PHONE[1]);
  await app.page.navigate(BASE);
  await app.page.waitFor(`typeof window.talk === "object"`);
  await run(`t.hidden(...Array.from({ length: 30 }, (_, i) => ["theirs", "Message " + i]))`);
  const gap = await drawn<number>("t.gap()");
  assert.ok(gap >= 0 && gap < 60, `${gap} px`);
});

app.scene("a message that is higher than the window shows its beginning", async () => {
  await opened();
  await run(`t.step("Told", ["theirs", "word ".repeat(900)])`);
  assert.equal(await drawn("t.begins()"), 0);
});

app.scene("a message that is being written stays in view as it grows, up to its beginning, and moves nothing for one who is further up", async () => {
  const gap = await opened();
  await run(`t.step("Told", ["theirs", "Take"])`);
  await run(`t.size("Told", 30, 8)`);
  assert.equal(await drawn("t.gap()"), gap, "the end stays where it was");
  await run(`t.size("Told", 30, 80)`);
  assert.equal(await drawn("t.begins()"), 0, "the reader reads from its beginning");
  await run(`t.size("Told", 30, 90)`);
  assert.equal(await drawn("t.begins()"), 0, "and nothing moves as it grows on");
  await run("t.end()");
  assert.equal(await drawn("t.gap()"), gap, "a reader who goes to the end");
  await run(`t.size("Told", 30, 100)`);
  assert.equal(await drawn("t.gap()"), gap, "follows it");

  await app.page.wheel(-3000);
  await app.page.scrollSettled();
  const at = await drawn<number>("t.top(12)");
  await run(`t.size("Told", 30, 110)`);
  assert.equal(await drawn("t.top(12)"), at, "what the reader reads stays where it was");
});

app.scene("a picture that loads in the last message leaves its beginning in view", async () => {
  const gap = await opened();
  await run("t.loads(29, 100)");
  assert.equal(await drawn("t.gap()"), gap);
  await run("t.loads(29, 2000)");
  assert.equal(await drawn("t.begins()"), 0);
});

app.scene("what a press opens in a message opens where it stands", async () => {
  const gap = await opened();
  const at = await drawn<number>("t.top(28)");
  await run(`t.size("Press", 28, 12)`);
  assert.equal(await drawn("t.top(28)"), at, "the message stays under the finger");
  await run(`t.size("Press", 28, 1)`);
  assert.deepEqual(await drawn("[t.top(28), t.gap()]"), [at, gap], "and shuts to what it was");
  await run(`t.step("Told", ["theirs", "Good night"])`);
  assert.equal(await drawn("t.gap()"), gap, "the end is held again");
});

app.scene("a control reached with Tab stands clear of the head and the foot, and what stands in either scrolls nothing", async () => {
  await opened();
  // A way back in the head, and a first control under it, as a page to write on may hold them.
  await app.page.evaluate(`(() => {
    const button = id => Object.assign(document.createElement("button"), { id, textContent: id, className: "prosopon-button prosopon-quiet prosopon-tap" })
    document.querySelector("[data-head]").prepend(button("back"))
    document.querySelector("[data-head] + *").before(button("first"))
  })()`);
  const focused = (): Promise<[string, number, number]> =>
    drawn(`(() => {
      const e = document.activeElement, ring = getComputedStyle(e)
      const reach = parseFloat(ring.outlineWidth) + parseFloat(ring.outlineOffset)
      return [e.id, Math.round(e.getBoundingClientRect().top - reach - document.querySelector("[data-head]").getBoundingClientRect().bottom), scrollY]
    })()`);
  const heights: number[] = [];
  const long = "The kitchen of Ada, and everything that is cooked in it";
  // Last under an application's header, where the head sticks: `--head` counts the header's height with the head's own.
  for (const [title, above] of [["Ada", 0], [long, 0], [long, 48]] as const) {
    await app.page.evaluate(`document.querySelector(".prosopon-title").textContent = ${JSON.stringify(title)}`);
    if (above > 0)
      await app.page.evaluate(`(() => {
        document.body.prepend(Object.assign(document.createElement("header"), { style: "position: sticky; top: 0; z-index: 2; height: ${above}px; background: Canvas" }))
        document.querySelector("[data-head]").style.top = "${above}px"
      })()`);
    heights.push(await drawn<number>(`document.querySelector("[data-head]").offsetHeight`));
    await app.page.evaluate(`(scrollTo(0, 40), document.querySelector("textarea").focus({ preventScroll: true }))`);
    await app.page.press("Tab", { shift: true });
    const [id, clear] = await focused();
    assert.equal(id, "first");
    assert.ok(clear >= 0, `${title}, under ${above} px: the ring begins ${clear} px below the head`);

    await app.page.evaluate(`(scrollTo(0, 300), document.getElementById("first").focus({ preventScroll: true }))`);
    await app.page.press("Tab", { shift: true });
    const [back, , at] = await focused();
    assert.deepEqual([back, at], ["back", 300]);
  }
  assert.ok((heights[1] ?? 0) > (heights[0] ?? 0), "the long title wraps");

  // A row draws its ring around itself and not around its button, and of a box to write in the browser shows the caret
  // alone: each begins 10 px under the head and is reached from the button after it.
  await app.page.evaluate(`document.getElementById("first").insertAdjacentHTML("afterend",
    '<div style="height: 900px"></div><div class="prosopon-pile"><div><div class="prosopon-item"><button id="row" class="prosopon-item-title prosopon-item-open">Ada</button><p class="prosopon-facts">Due Friday<br>for six</p></div></div></div>' +
    '<button id="between" class="prosopon-button prosopon-quiet prosopon-tap">between</button><textarea id="box" class="prosopon-field-input" style="height: 120px">Ada</textarea><button id="after">after</button><div style="height: 900px"></div>')`);
  for (const [from, to, whole] of [["between", "row", ".prosopon-item"], ["after", "box", "#box"]]) {
    await app.page.evaluate(`(() => {
      scrollBy(0, document.querySelector(${JSON.stringify(whole)}).getBoundingClientRect().top - document.querySelector("[data-head]").getBoundingClientRect().bottom + 10)
      document.getElementById(${JSON.stringify(from)}).focus({ preventScroll: true })
    })()`);
    await app.page.press("Tab", { shift: true });
    const [id, clear] = await drawn<[string, number]>(`[document.activeElement.id,
      Math.round(document.querySelector(${JSON.stringify(whole)}).getBoundingClientRect().top - document.querySelector("[data-head]").getBoundingClientRect().bottom)]`);
    assert.equal(id, to);
    assert.ok(clear >= 0, `${to} begins ${clear} px below the head`);
  }

  // Forwards, each begins 10 px below the top of the foot, or lies half behind it, and ends above it with its ring.
  for (const [from, to, whole] of [["first", "row", ".prosopon-item"], ["row", "between", "#between"], ["between", "box", "#box"]]) {
    for (const half of [false, true]) {
      await app.page.evaluate(`(() => {
        const at = document.querySelector(${JSON.stringify(whole)}).getBoundingClientRect(), foot = document.querySelector("[data-foot]").getBoundingClientRect()
        scrollBy(0, at.top - foot.top ${half ? "+ at.height / 2" : "- 10"})
        document.getElementById(${JSON.stringify(from)}).focus({ preventScroll: true })
      })()`);
      await app.page.press("Tab");
      const [id, clear] = await drawn<[string, number]>(`(() => {
        const e = document.activeElement, whole = document.querySelector(${JSON.stringify(whole)}), ring = getComputedStyle(e)
        // A row's ring is inside it.
        const reach = e === whole ? parseFloat(ring.outlineWidth) + parseFloat(ring.outlineOffset) : 0
        return [e.id, Math.round(document.querySelector("[data-foot]").getBoundingClientRect().top - whole.getBoundingClientRect().bottom - reach)]
      })()`);
      assert.equal(id, to);
      assert.ok(clear >= 0, `${to}, ${half ? "half" : "all"} behind: the ring ends ${-clear} px under the foot`);
    }
  }
  await app.page.evaluate(`(scrollTo(0, 100), document.getElementById("after").focus({ preventScroll: true }))`);
  await app.page.press("Tab");
  assert.deepEqual(await drawn(`[document.activeElement.tagName, scrollY]`), ["TEXTAREA", 100]);
});

app.scene("the last message stays above the box to write in when the keyboard opens, by either way to make room for it", async () => {
  const gap = await opened();
  await run("t.keyboard(320)");
  assert.deepEqual(await drawn("[t.gap(), t.foot()]"), [gap, 320], "the keyboard lies over the page");
  await run(`t.step("Told", ["theirs", "Good night"])`);
  assert.equal(await drawn("t.gap()"), gap, "a message comes above the keyboard");
  await run("t.keyboard(0)");
  assert.deepEqual(await drawn("[t.gap(), t.foot()]"), [gap, 0], "the keyboard is gone");

  await app.page.viewport(PHONE[0], PHONE[1] - 320);
  assert.deepEqual(await drawn("[t.gap(), t.foot()]"), [gap, 0], "the keyboard takes its room from the page");
});

app.scene("the last message stays above the box to write in when the text of the phone is larger", async () => {
  await opened();
  await run(`document.documentElement.style.fontSize = "200%"`);
  const gap = await drawn<number>("t.gap()");
  assert.ok(gap >= 0 && gap < 60, `${gap} px`);
});

app.scene("a second reading of the foot writes nothing", async () => {
  for (const name of ["room.html", "tiled.html"]) {
    await app.page.navigate(new URL(name, BASE).href);
    await app.page.waitFor(`Array.isArray(window.written)`);
    const read = await drawn<boolean>(`(window.written.length = 0, dispatchEvent(new Event("resize")), window.looped === true)`);
    assert.equal(read, false, `${name} writes itself without an end`);
    assert.deepEqual(await drawn("window.written"), [], name);
  }
});
