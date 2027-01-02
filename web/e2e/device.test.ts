/**
 * What a device keeps (`web/src/prosopon/device.ts`), on the page of the hosts: the set is the same after any order and
 * repeat of adds from any tabs, what was confirmed is there after the tab is killed, forgetting reaches every tab, and
 * what no root names is removed (`device.law.ts`).
 */

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import type { Page } from "../harness/cdp";
import { suite } from "../harness/harness";
import { serve } from "./apps";
import { numbers } from "./numbers";

const browser = await suite("device");
const BASE = await serve("hosts");

const bundled = (file: string, ...flags: readonly string[]): string =>
  execFileSync("esbuild", [file, "--bundle", "--format=iife", "--target=es2022", "--log-level=warning", ...flags], { encoding: "utf8" });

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
    window.roots = async (texts, whose = "Person", old = []) => {
      const instead = (await named(old)).map(({ name }) => name);
      return (await named(texts)).map((thing) => ({ thing, whose, rests: [], instead }));
    };
    window.keep = async (texts, whose) => kept.keep(await roots(texts, whose));
    // Bytes that do not compress, as a recording's do not.
    window.noise = (length) => Array.from({ length }, () => String.fromCharCode(Math.random() * 256)).join("");
    window.said = [];
    kept.hear(({ things, whose }) => {
      things.map(atob).forEach((t) => { shown.add(t); told.push(t); });
      said.push([whose, ...things.map(atob)]);
    });
  })()`);
};
const keep = (tab: Page, things: readonly string[]): Promise<string> => tab.evaluate(`keep(${JSON.stringify(things)})`);
/** Keeps `text` as a root that takes the place of the roots of `instead`. */
const replace = (tab: Page, text: string, instead: string): Promise<string> =>
  tab.evaluate(`(async () => kept.keep(await roots([${text}], "Person", ${instead})))()`);
const shown = (tab: Page): Promise<string[]> => tab.evaluate("[...shown].sort()");

browser.scene("what is kept as the person's is heard in `writes` under the name an `At` gives it", async () => {
  await opens(browser.page, "named");
  assert.equal(await keep(browser.page, ["a note"]), "Kept");
  // An `At` names an object by the SHA-256 of its bytes, in lowercase hex.
  const object = createHash("sha256").update("a note", "utf8").digest("hex");
  assert.deepEqual(await browser.page.evaluate("writes.recent()"), [object]);
});

browser.scene("after a keep in one tab, `caughtUp` in another finds it before the word between them has come", async () => {
  const other = await browser.tab();
  await opens(browser.page, "behind");
  await opens(other, "behind");
  await browser.page.evaluate("BroadcastChannel.prototype.postMessage = () => {}");
  assert.equal(await keep(browser.page, ["a note"]), "Kept");
  assert.deepEqual(await other.evaluate("kept.caughtUp().then(() => [...told])"), ["a note"]);
  await other.close();
});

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
      await tab.evaluate(`roots([${JSON.stringify(name)} + noise(${length})]).then((things) => { window.things = things; })`);
      // Closed as soon as the task that asks has ended.
      await tab.evaluate(`new Promise((done) => { void kept.keep(things); setTimeout(done); })`);
      await tab.close();
    }
    await opens(browser.page, "closed");
    const held = await browser.page.evaluate<string[]>(`[...shown].filter((t) => t.startsWith("${length} ")).map((t) => t.slice(0, ${names[0]!.length})).sort()`);
    assert.deepEqual(held, names);
    // So it does not read what the next round keeps. A reading of the tab itself can stand before the add.
    await browser.page.navigate("about:blank");
  }
});

browser.scene("an add goes before what its tab reads, so it is there after the tab is closed at once", async () => {
  for (let n = 0; n < 4; n++) {
    const tab = await browser.tab();
    await opens(tab, `reads ${n}`);
    await opens(browser.page, `reads ${n}`);
    // Large, so that reading it takes the browser a while.
    assert.equal(await browser.page.evaluate("keep(Array.from({ length: 4 }, () => noise(4000000)))"), "Kept");
    await browser.page.navigate("about:blank");
    await tab.waitFor("shown.size === 4");
    await tab.evaluate(`roots(["mine"]).then((things) => { window.things = things; })`);
    // It was not told of the four when the tab opened, so it reads them. The add is asked for in the next task.
    await tab.evaluate(`new Promise((done) => {
      kept.hear(() => {});
      setTimeout(() => { void kept.keep(things); setTimeout(done); });
    })`);
    await tab.close();
    await opens(browser.page, `reads ${n}`);
    assert.equal(await browser.page.evaluate(`shown.has("mine")`), true, `try ${n}`);
    await browser.page.navigate("about:blank");
  }
});

browser.scene("what was forgotten is gone after its tab is closed at once", async () => {
  let lost = 0;
  for (let n = 0; n < 6; n++) {
    const tab = await browser.tab();
    await opens(tab, `shut ${n}`);
    // Large, so that deleting it takes the browser a while.
    assert.equal(await tab.evaluate("keep([noise(4000000)])"), "Kept");
    // Closed as soon as the task that asks has ended.
    await tab.evaluate("void kept.forget()");
    await tab.close();
    await opens(browser.page, `shut ${n}`);
    lost += await browser.page.evaluate<number>("shown.size");
    // So it does not read what the next try keeps.
    await browser.page.navigate("about:blank");
  }
  // The browser by itself loses about one in a thousand.
  assert.ok(lost <= 1, `${lost} of 6 lost`);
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
  assert.equal(await browser.page.evaluate("writes.recent().length"), 2, "the refused write is named too");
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
  assert.equal(await browser.page.evaluate("kept.forget()"), "Kept");
  assert.equal(await browser.page.evaluate("restarts"), 1);
  await browser.page.quota(origin, null);

  const open = await browser.page.beforeEveryDocument(`indexedDB.open = () => { throw new DOMException("not here", "SecurityError"); };`);
  await opens(browser.page, "full");
  assert.equal(await browser.page.evaluate("kept.held.type"), "Barred");
  assert.equal(await keep(browser.page, ["small"]), "Barred");
  assert.equal(await browser.page.evaluate("kept.forget()"), "Kept");
  assert.equal(await browser.page.evaluate("restarts"), 1);
  await open();
});

browser.scene("forgetting on a device too full to open what it holds removes it from every tab, or says it cannot", async () => {
  const other = await browser.tab();
  await opens(browser.page, "stuck");
  await keep(browser.page, ["a letter"]);
  await opens(other, "stuck");
  // The opening deletes what no root names, and this tab's browser has no room for that.
  const full = await browser.page.beforeEveryDocument(
    `IDBObjectStore.prototype.delete = () => { throw new DOMException("full", "QuotaExceededError"); };`,
  );
  await opens(browser.page, "stuck");
  assert.equal(await browser.page.evaluate("kept.held.type"), "Barred");
  await browser.page.evaluate(`window.remove = indexedDB.deleteDatabase.bind(indexedDB);
    indexedDB.deleteDatabase = () => { throw new DOMException("full", "QuotaExceededError"); }; undefined`);
  assert.equal(await browser.page.evaluate("kept.forget()"), "NoRoom");
  assert.equal(await browser.page.evaluate("restarts"), 0);
  assert.equal(await other.evaluate("restarts"), 0);
  await browser.page.evaluate("indexedDB.deleteDatabase = remove; undefined");
  assert.equal(await browser.page.evaluate("kept.forget()"), "Kept");
  assert.equal(await browser.page.evaluate("restarts"), 1);
  await other.waitFor("restarts > 0");
  await full();
  await opens(browser.page, "stuck");
  assert.deepEqual(await shown(browser.page), []);
  // A browser that no longer opens the database, nor removes it, says that nothing was removed.
  await keep(browser.page, ["a letter"]);
  const refusing = await browser.page.beforeEveryDocument(
    `indexedDB.open = () => { throw new DOMException("no", "SecurityError"); };
    indexedDB.deleteDatabase = () => { throw new DOMException("no", "SecurityError"); };`,
  );
  await opens(browser.page, "stuck");
  assert.equal(await browser.page.evaluate("kept.forget()"), "Barred");
  assert.equal(await browser.page.evaluate("restarts"), 0);
  await refusing();
  await other.close();
});

browser.scene("with no room for the new beside the old, the old stays; with room, a replacement leaves nothing of the old", async () => {
  const { origin } = new URL(BASE);
  await browser.page.navigate("about:blank");
  await browser.page.forget(origin);
  await browser.page.quota(origin, 2000000);
  await opens(browser.page, "room");
  await browser.page.evaluate("window.old = noise(1200000); undefined");
  assert.equal(await replace(browser.page, "old", "[]"), "Kept");
  assert.equal(await replace(browser.page, "noise(1200000)", "[old]"), "NoRoom");
  assert.equal(await browser.page.evaluate(`device.open("room").then(({ held }) => held.things.length === 1 && atob(held.things[0]) === old)`), true);
  // The browser still counts the bytes that it refused, so on this small device even a small replacement may find no room.
  await browser.page.quota(origin, null);
  assert.equal(await replace(browser.page, `"new"`, "[old]"), "Kept");
  await opens(browser.page, "room");
  assert.deepEqual(await shown(browser.page), ["new"]);
});

browser.scene("a full device gives the things of a root roots of their own, because it has them", async () => {
  const { origin } = new URL(BASE);
  await browser.page.navigate("about:blank");
  await browser.page.forget(origin);
  await browser.page.quota(origin, 2000000);
  await opens(browser.page, "ends");
  await browser.page.evaluate("window.big = noise(1200000); undefined");
  assert.equal(
    await browser.page.evaluate(`(async () => {
      const [[mark], rests] = [await roots(["mark"]), await named([big])];
      return kept.keep([{ ...mark, rests }]);
    })()`),
    "Kept",
  );
  assert.equal(await browser.page.evaluate(`(async () => kept.replace([{ root: (await named(["mark"]))[0].name, by: await roots([big]) }]))()`), "Kept");
  await browser.page.quota(origin, null);
  assert.equal(await browser.page.evaluate(`device.open("ends").then(({ held }) => held.things.length === 1 && atob(held.things[0]) === big)`), true);
});

browser.scene("a replacement or a forgetting whose write the browser refuses as it is asked for leaves the old whole", async () => {
  await opens(browser.page, "refused");
  await browser.page.evaluate(`window.put = IDBObjectStore.prototype.put; window.refuses = (name) => { IDBObjectStore.prototype.put = () => { throw new DOMException("no", name); }; }`);
  assert.equal(await replace(browser.page, `"old"`, "[]"), "Kept");
  await browser.page.evaluate(`refuses("QuotaExceededError")`);
  assert.equal(await replace(browser.page, `"new"`, `["old"]`), "NoRoom");
  await browser.page.evaluate(`refuses("InvalidStateError")`);
  assert.equal(await replace(browser.page, `"new"`, `["old"]`), "Barred");
  assert.equal(await browser.page.evaluate("kept.forget()"), "Barred");
  assert.equal(await browser.page.evaluate("restarts"), 0);
  await browser.page.evaluate("IDBObjectStore.prototype.put = put; undefined");
  await opens(browser.page, "refused");
  assert.deepEqual(await shown(browser.page), ["old"]);
});

browser.scene("a replacement is there, and the old is not, after its tab is closed at once", async () => {
  for (let n = 1; n <= 6; n++) {
    const tab = await browser.tab();
    await opens(tab, "replaced");
    await tab.evaluate(`(async () => { window.next = await roots(["${n} " + noise(1000000)], "Person", [...shown]); })()`);
    // Closed as soon as the task that asks has ended.
    await tab.evaluate(`new Promise((done) => { void kept.keep(next); setTimeout(done); })`);
    await tab.close();
    await opens(browser.page, "replaced");
    assert.deepEqual(await browser.page.evaluate("[...shown].map((t) => [parseInt(t), t.length])"), [[n, 1000002]]);
    // So it does not read what the next try keeps.
    await browser.page.navigate("about:blank");
  }
});

// The stored format from before there were roots.
browser.scene("what a device kept before there were roots is held, whole and whosever it was, and can be replaced", async () => {
  await opens(browser.page, "other");
  await browser.page.evaluate(`(async () => {
    const request = indexedDB.open("kept old");
    request.onupgradeneeded = () => {
      request.result.createObjectStore("things");
      request.result.createObjectStore("mark").put("m", "mark");
    };
    await new Promise((done) => { request.onsuccess = done; });
    const [long, short] = await named(["long ".repeat(20000), "short"]);
    const tx = request.result.transaction("things", "readwrite");
    const piece = (thing) => Uint8Array.from(atob(thing), (c) => c.charCodeAt(0));
    tx.objectStore("things").put(piece(long.thing).slice(0, 60000), ["m", long.name, 0]);
    tx.objectStore("things").put(piece(long.thing).slice(60000), ["m", long.name, 1]);
    tx.objectStore("things").put(piece(short.thing), ["m", short.name, 0]);
    tx.objectStore("things").put(true, ["m", short.name, "person"]);
    await new Promise((done) => { tx.oncomplete = done; });
    request.result.close();
  })()`);
  await opens(browser.page, "old");
  assert.deepEqual(await shown(browser.page), ["long ".repeat(20000), "short"]);
  // Both are told again only if they were from outside until now.
  assert.equal(await browser.page.evaluate(`keep(["long ".repeat(20000), "short"])`), "Kept");
  await browser.page.waitFor("said.length === 1");
  assert.equal(await browser.page.evaluate("said[0].length"), 2);
  assert.equal(await replace(browser.page, `"new"`, `["short"]`), "Kept");
  await opens(browser.page, "old");
  assert.deepEqual(await shown(browser.page), ["long ".repeat(20000), "new"]);
});

browser.scene("a loop of 4,000,000 bytes is kept and read again", async () => {
  await opens(browser.page, "loop");
  const [spent, kept] = await browser.page.evaluate<[number, string]>(`(async () => {
    const loop = await roots([noise(4000000)], "Outside");
    const from = performance.now();
    if ((await kept.keep(loop)) !== "Kept") throw new Error("not kept");
    return [performance.now() - from, loop[0].thing.name];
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

/** What a tab does with the key of the set that it opened. */
const keyOf = (tab: Page): Promise<string> => tab.evaluate("kept.signer().then((signer) => signer.key)");
const verifies = (tab: Page, by: string): Promise<boolean> =>
  tab.evaluate(`(async () => {
    const bytes = (hex) => Uint8Array.from(hex.match(/../g), (pair) => parseInt(pair, 16));
    const signature = bytes(atob(await (await kept.signer()).sign({ says: "a \u00fc write", before: "", after: "" })));
    const key = await crypto.subtle.importKey("raw", bytes(${JSON.stringify(by)}), "Ed25519", false, ["verify"]);
    return crypto.subtle.verify("Ed25519", key, signature, new TextEncoder().encode("a \u00fc write"));
  })()`);

browser.scene("the tabs that open one set at once have one key, which stays until the set is forgotten and which no script can read", async () => {
  const tabs = [browser.page, await browser.tab(), await browser.tab()];
  await Promise.all(tabs.map((tab) => opens(tab, "signs")));
  const key = await keyOf(browser.page);
  for (const tab of tabs) assert.equal(await verifies(tab, key), true);
  await opens(browser.page, "signs");
  assert.equal(await keyOf(browser.page), key, "opened again");
  const read = await browser.page.evaluate(`(async () => {
    const db = await new Promise((done) => { const asked = indexedDB.open("kept signs"); asked.onsuccess = () => done(asked.result); });
    const pair = await new Promise((done) => { const asked = db.transaction("mark").objectStore("mark").get("key"); asked.onsuccess = () => done(asked.result); });
    db.close();
    return Promise.all(["jwk", "pkcs8"].map((form) => crypto.subtle.exportKey(form, pair.secret).then(() => "read", ({ name }) => name)));
  })()`);
  assert.deepEqual(read, ["InvalidAccessError", "InvalidAccessError"]);
  await tabs[1]!.close();
  await tabs[2]!.close();
  assert.equal(await browser.page.evaluate("kept.forget()"), "Kept");
  await opens(browser.page, "signs");
  assert.notEqual(await keyOf(browser.page), key, "forgotten");
});

browser.scene("a device that has no room for the key still shows what it holds, and says why it signs nothing", async () => {
  await opens(browser.page, "no key kept");
  await keep(browser.page, ["a write"]);
  const full = await browser.page.beforeEveryDocument(`IDBObjectStore.prototype.put = () => { throw new DOMException("full", "QuotaExceededError"); };`);
  await opens(browser.page, "no key kept");
  assert.deepEqual(await shown(browser.page), ["a write"]);
  assert.match(await browser.page.evaluate("kept.signer().then((signer) => signer.words)"), /no room for the key/);
  await full();
});

/** The generated orders that are run: `PROSOPON_LAW_CASES` asks for more than CI runs. */
const CASES = Number(process.env["PROSOPON_LAW_CASES"] ?? 300);

browser.scene("after any order of two tabs' keeps, replacements, forgettings and closings the device holds what the roots name", async () => {
  const [device, law] = [bundled("web/src/prosopon/device.ts", "--global-name=kept"), bundled("web/e2e/device.law.ts")];
  const [lanes, at] = [6, 25];
  let next = 0;
  await browser.page.navigate("about:blank");
  await browser.page.navigate(BASE);
  await browser.page.waitFor("window.device !== undefined");
  await browser.page.evaluate(law);
  await browser.page.evaluate(`window.code = ${JSON.stringify(device)}; undefined`);
  await Promise.all(Array.from({ length: lanes }, async () => {
    while (next < CASES) {
      const seed = next;
      next += at;
      assert.equal(await browser.page.evaluate(`law.run(code, ${seed}, ${Math.min(at, CASES - seed)})`), null);
    }
  }));
});
