/**
 * What a device keeps (`web/src/prosopon/device.ts`), on the page of the hosts: the set is the same after any order and
 * repeat of adds from any tabs, what was confirmed is there after the tab is killed, and forgetting reaches every tab.
 */

import assert from "node:assert/strict";
import type { Page } from "../harness/cdp";
import { suite } from "../harness/harness";
import { serve } from "./apps";

const browser = await suite("device");
const BASE = await serve("hosts");


/** Opens the set `name` in `tab`, which then writes down what it holds, what it heard and how often it was restarted. */
const opens = async (tab: Page, name: string): Promise<void> => {
  await tab.navigate("about:blank");
  await tab.navigate(BASE);
  await tab.waitFor("window.device !== undefined");
  await tab.evaluate(`(async () => {
    window.restarts = 0;
    window.kept = await device.open(${JSON.stringify(name)}, () => { window.restarts += 1; });
    window.shown = new Set((kept.held.things ?? []).map(atob));
    window.told = [];
    window.named = (texts) => Promise.all(texts.map(async (t) => {
      const hash = await crypto.subtle.digest("SHA-256", Uint8Array.from(t, (c) => c.charCodeAt(0)));
      return { name: btoa(String.fromCharCode(...new Uint8Array(hash))), thing: btoa(t) };
    }));
    window.keep = async (texts, whose = "Person") => kept.keep(await named(texts), whose);
    // Bytes that do not compress, as a recording's do not.
    window.noise = (length) => Array.from({ length }, () => String.fromCharCode(Math.random() * 256)).join("");
    window.said = [];
    kept.hear((things, whose) => {
      things.map(atob).forEach((t) => { shown.add(t); told.push(t); });
      said.push([whose, ...things.map(atob)]);
    });
  })()`);
};
const keep = (tab: Page, things: readonly string[]): Promise<string> => tab.evaluate(`keep(${JSON.stringify(things)})`);
const shown = (tab: Page): Promise<string[]> => tab.evaluate("[...shown].sort()");

/** Numbers from a seed, so a failing order is found again. */
const numbers = (seed: number) => (below: number): number => {
  seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
  return (seed >>> 16) % below;
};

browser.scene("any order and repeat of adds from three tabs is one set, and each tab hears each thing once", async () => {
  const tabs = [browser.page, await browser.tab(), await browser.tab()];
  for (const seed of [1, 2, 3, 4, 5]) {
    const below = numbers(seed);
    const adds = Array.from({ length: 30 }, () => ({
      tab: tabs[below(tabs.length)]!,
      things: Array.from({ length: below(4) }, () => "thing ".repeat(below(20))),
    }));
    for (const tab of tabs) await opens(tab, `order ${seed}`);
    const answers = await Promise.all(adds.map(({ tab, things }) => keep(tab, things)));
    assert.deepEqual(new Set(answers), new Set(["Kept"]));
    const all = [...new Set(adds.flatMap(({ things }) => things))].sort();
    for (const tab of tabs) {
      await tab.waitFor(`shown.size === ${all.length}`);
      assert.deepEqual(await shown(tab), all, `seed ${seed}`);
      assert.equal(await tab.evaluate("told.length"), all.length, `seed ${seed}: a thing was told twice`);
    }
    await opens(browser.page, `order ${seed}`);
    assert.deepEqual(await shown(browser.page), all, `seed ${seed}, opened again`);
  }
  await tabs[1]!.close();
  await tabs[2]!.close();
});

browser.scene("what was confirmed is there, and whole, after the tab is killed at any moment", async () => {
  await browser.page.navigate(BASE);
  await browser.page.evaluate(`(() => {
    window.confirmed = new Set();
    window.ear = new BroadcastChannel("confirmed");
    ear.onmessage = ({ data }) => confirmed.add(data);
  })()`);
  for (const after of [1, 7, 20, 45]) {
    const doomed = await browser.tab();
    await opens(doomed, "killed");
    const before = await browser.page.evaluate<number>("confirmed.size");
    // 200,000 bytes each, so a kill falls in the middle of a write.
    await doomed.evaluate(`(() => {
      const said = new BroadcastChannel("confirmed");
      const add = async (n) => {
        const thing = (n + " " + noise(200000)).slice(0, 200000);
        if ((await keep([thing])) === "Kept") said.postMessage(n);
        return add(n + 1);
      };
      void add(${after * 1000});
    })()`);
    await browser.page.waitFor(`confirmed.size >= ${before + after}`);
    await doomed.kill();
    await doomed.close();
    const next = await browser.tab();
    await opens(next, "killed");
    const confirmed = await browser.page.evaluate<number[]>("[...confirmed]");
    const held = await next.evaluate<[number, number][]>("[...shown].map((t) => [parseInt(t), t.length])");
    const names = new Set(held.map(([n]) => n));
    assert.deepEqual(confirmed.filter((n) => !names.has(n)), [], "confirmed and not there");
    assert.deepEqual(held.filter(([, length]) => length !== 200000), [], "there and not whole");
    await next.close();
  }
});

browser.scene("an add is there after its tab is closed at once", async () => {
  for (const length of [200, 1000000]) {
    const names = Array.from({ length: 8 }, (_, n) => `${length} ${n} `);
    for (const name of names) {
      const tab = await browser.tab();
      await opens(tab, "closed");
      await tab.evaluate(`named([${JSON.stringify(name)} + noise(${length})]).then((things) => { window.things = things; })`);
      // Closed as soon as the task that asks has ended.
      await tab.evaluate(`new Promise((done) => { void kept.keep(things, "Person"); setTimeout(done); })`);
      await tab.close();
    }
    await opens(browser.page, "closed");
    const held = await browser.page.evaluate<string[]>(`[...shown].filter((t) => t.startsWith("${length} ")).map((t) => t.slice(0, ${names[0]!.length})).sort()`);
    assert.deepEqual(held, names);
  }
});

browser.scene("what was forgotten is gone after its tab is closed at once", async () => {
  for (let n = 0; n < 6; n++) {
    const tab = await browser.tab();
    await opens(tab, "shut");
    // Large, so that deleting it takes the browser a while.
    assert.equal(await tab.evaluate("keep([noise(4000000)])"), "Kept");
    // The tab has read it back, so no transaction stands before the forgetting's.
    await tab.waitFor("shown.size === 1");
    // Closed as soon as the task that asks has ended.
    await tab.evaluate("void kept.forget()");
    await tab.close();
    await opens(browser.page, "shut");
    assert.equal(await browser.page.evaluate("shown.size"), 0, `try ${n}`);
    // So it does not read what the next try keeps.
    await browser.page.navigate("about:blank");
  }
});

// The stored format: a thing kept as the person's stays theirs, whichever keep came first.
browser.scene("a thing from outside that is then kept as the person's is told again as theirs, and never goes back", async () => {
  const other = await browser.tab();
  await opens(browser.page, "whose");
  await opens(other, "whose");
  const keeps = async (thing: string, whose: string): Promise<void> => {
    await browser.page.evaluate(`keep([${JSON.stringify(thing)}], ${JSON.stringify(whose)})`);
  };
  await keeps("x", "Outside");
  await other.waitFor("said.length === 1");
  await keeps("x", "Person");
  await other.waitFor("said.length === 2");
  await keeps("x", "Outside");
  // A later add is told after all that came before it.
  await keeps("y", "Outside");
  await other.waitFor("shown.size === 2");
  assert.deepEqual(await other.evaluate("said"), [["Outside", "x"], ["Person", "x"], ["Outside", "y"]]);
  await other.close();
});

browser.scene("forgetting reaches the other tab, and a tab that has not heard writes nothing", async () => {
  const other = await browser.tab();
  await opens(browser.page, "forgotten");
  await keep(browser.page, ["a letter"]);
  await opens(other, "forgotten");
  assert.deepEqual(await shown(other), ["a letter"]);
  // The add is asked for in the same breath as the other tab's forgetting, so it comes before it or after it.
  await Promise.all([browser.page.evaluate("kept.forget()"), other.evaluate(`void keep(["late"])`)]);
  await browser.page.waitFor("restarts > 0");
  await other.waitFor("restarts > 0");
  // The tab goes on after its restart was asked for, as one does until the browser has left the page.
  await other.evaluate(`void keep(["later still"])`);
  await opens(browser.page, "forgotten");
  assert.deepEqual(await shown(browser.page), []);
  // Nor is it left on the device.
  await browser.page.evaluate(`(async () => {
    const request = indexedDB.open("kept forgotten");
    await new Promise((done) => { request.onsuccess = done; });
    window.left = 1;
    const count = () => {
      const counted = request.result.transaction("things").objectStore("things").count();
      counted.onsuccess = () => { window.left = counted.result; if (left > 0) count(); };
    };
    count();
  })()`);
  await browser.page.waitFor("left === 0");
  await other.close();
});

browser.scene("a full device says so and holds what it held; a page that may keep nothing says that", async () => {
  const { origin } = new URL(BASE);
  // Set before the first write, because the browser remembers for a while how much room it counted.
  await browser.page.navigate("about:blank");
  await browser.page.forget(origin);
  await browser.page.quota(origin, 2000000);
  await opens(browser.page, "full");
  assert.equal(await keep(browser.page, ["small"]), "Kept");
  assert.equal(await browser.page.evaluate(`keep([noise(3000000)])`), "NoRoom");
  // A forgetting that is refused leaves every tab as it was.
  await browser.page.evaluate(`IDBObjectStore.prototype.clear = () => { throw new DOMException("full", "QuotaExceededError"); }`);
  assert.equal(await browser.page.evaluate("kept.forget()"), "NoRoom");
  assert.equal(await browser.page.evaluate("restarts"), 0);
  await browser.page.quota(origin, null);
  await opens(browser.page, "full");
  assert.deepEqual(await shown(browser.page), ["small"]);

  // No room even for an empty set.
  await browser.page.navigate("about:blank");
  await browser.page.forget(origin);
  await browser.page.quota(origin, 1);
  await opens(browser.page, "full");
  assert.equal(await browser.page.evaluate("kept.held.type"), "Barred");
  assert.equal(await keep(browser.page, ["small"]), "NoRoom");
  await browser.page.quota(origin, null);

  const open = await browser.page.beforeEveryDocument(`indexedDB.open = () => { throw new DOMException("not here", "SecurityError"); };`);
  await opens(browser.page, "full");
  assert.equal(await browser.page.evaluate("kept.held.type"), "Barred");
  assert.equal(await keep(browser.page, ["small"]), "Barred");
  assert.equal(await browser.page.evaluate("kept.forget()"), "Barred");
  await open();
});

browser.scene("a loop of 4,000,000 bytes is kept and read again", async () => {
  await opens(browser.page, "loop");
  const [spent, kept] = await browser.page.evaluate<[number, string]>(`(async () => {
    const loop = await named([noise(4000000)]);
    const from = performance.now();
    if ((await kept.keep(loop)) !== "Kept") throw new Error("not kept");
    return [performance.now() - from, loop[0].name];
  })()`);
  await opens(browser.page, "nothing");
  const [read, held] = await browser.page.evaluate<[number, string[]]>(`(async () => {
    const from = performance.now();
    const { held } = await device.open("loop");
    const read = performance.now() - from;
    return [read, (await named(held.things.map(atob))).map(({ name }) => name)];
  })()`);
  assert.deepEqual(held, [kept]);
  console.log(`measure device_keep_4mb_ms ${Math.round(spent)}\nmeasure device_open_4mb_ms ${Math.round(read)}`);
});
