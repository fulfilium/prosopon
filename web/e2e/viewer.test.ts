/**
 * The store viewer, built and served with no deployment behind it (`web/run.sh viewer`), in a browser: its address names a
 * store on the host that served the page (`#/?<base>/fixture/rooted/`), the page fetches the store's `index.json` and objects
 * from that host, and shows the list of open todos, typeset from the rows the program read: each todo's text, and the
 * groups that name it. A row links to its todo's page, which the page opens as the address moves. A link may name several
 * stores, whose open todos list together, each row saying its store and what it waits on, and may name an objective
 * (`&+<genesis>/<id>`), under which every listed todo is priced.
 */

import assert from "node:assert/strict";

import { cpSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { fixtureStores } from "./fixture";
import { suite } from "../harness/harness";
import { serve } from "./apps";

const app = await suite("viewer", [1280, 720]);
// The geneses of the two fixture stores that refer to each other, which the fixture writes with them.
let pair: { east: string; west: string } | undefined;
// The rooted fixture store is also the site's own: its `index.json` and `objects/` lie beside the page.
const BASE = await serve("viewer", (site) => {
  fixtureStores(site);
  pair = JSON.parse(readFileSync(join(site, "fixture", "pair.json"), "utf8"));
  cpSync(join(site, "fixture", "rooted"), site, { recursive: true });
});

app.scene("the page reads a store's objects from the host and shows the list of its open todos with their groups", async () => {
  await app.page.navigate(`${BASE}#/?${BASE}fixture/rooted/`);
  await app.page.waitFor(`document.querySelector(".list .prosopon-typst-page") !== null`);
  const words = await app.page.evaluate<string>(`document.querySelector(".list").textContent`);
  for (const text of ["Ship the first release", "Build it", "Fix the lints", "Draft the guide", "Water the plants"]) {
    assert.ok(words.includes(text), `the list shows ${text}`);
  }
  assert.ok(!words.includes("Tag the previous release"), "a completed todo is not in the list");
  assert.ok(words.includes("in Build it, Write it down"), "a todo shows the groups that name it");
});

app.scene("a page opened with no store in its address lists the store beside it", async () => {
  const tab = await app.tab();
  await tab.navigate(BASE);
  await tab.waitFor(`document.querySelector(".list .prosopon-typst-page") !== null`);
  const words = await tab.evaluate<string>(`document.querySelector(".list").textContent`);
  assert.ok(words.includes("Ship the first release"), "the list shows the store beside the page");
});

app.scene("a row of the list links to its todo's page, which shows its history and leads back to the list", async () => {
  const store = `${BASE}fixture/rooted/`;
  await app.page.navigate(`${BASE}#/?${store}`);
  await app.page.waitFor(`document.querySelector(".list .prosopon-typst-page") !== null`);
  const href = await app.page.evaluate<string>(
    `[...document.querySelectorAll(".list a")].map(a => a.getAttribute("href") ?? a.getAttributeNS("http://www.w3.org/1999/xlink", "href")).find(h => h !== null && h.includes("/todo/lint?"))`,
  );
  await app.page.navigate(`${BASE}${href}`);
  await app.page.waitFor(`document.querySelector(".todo .text") !== null`);
  const words = await app.page.evaluate<string>(`document.querySelector(".todo").textContent`);
  for (const text of ["Fix the lints", "Build it", "Write it down", "Created by ada", "SpecRevised by ada"]) {
    assert.ok(words.includes(text), `the page of the todo shows ${text}`);
  }
  assert.equal(await app.page.evaluate<string>(`document.querySelector(".to-list").getAttribute("href")`), `#/?${store}`);
});

app.scene("several stores list together, each row says its store, and a wait across stores names the row it waits on", async () => {
  const stores = ["alpha", "beta"].map((name) => `${BASE}fixture/library/${name}/`).join("&");
  // Other stores than the page of the first scene shows, so a page of their own.
  const tab = await app.tab();
  await tab.navigate(`${BASE}#/?${stores}`);
  await tab.waitFor(`document.querySelector(".list .prosopon-typst-page") !== null`);
  const words = await tab.evaluate<string>(`document.querySelector(".list").textContent`);
  for (const text of ["Ship the parser", "Write the guide to the parser", "alpha", "beta", "waits on alpha/a1"]) {
    assert.ok(words.includes(text), `the list shows ${text}`);
  }
});

app.scene("stores that refer to each other list together under an objective, and an objective that no listed store holds is a notice", async () => {
  const stores = ["east", "west"].map((name) => `${BASE}fixture/${name}/`);
  assert.ok(pair !== undefined, "the fixture wrote the geneses");
  const tab = await app.tab();
  await tab.navigate(`${BASE}#/?${stores.join("&")}&+${pair.east}/launch`);
  await tab.waitFor(`document.querySelector(".list .prosopon-typst-page") !== null`);
  const words = await tab.evaluate<string>(`document.querySelector(".list").textContent`);
  for (const text of ["Build the dock", "Load the cargo", "Sort the mail", "Rest the crew", "east", "west"]) {
    assert.ok(words.includes(text), `the list shows ${text}`);
  }
  // The store of the objective is not listed: the page says so and lists the store it holds. A new objective is a page of its own.
  const other = await app.tab();
  await other.navigate(`${BASE}#/?${stores[0]}&+${pair.west}/crew`);
  await other.waitFor(`document.querySelector(".notice") !== null`);
  const notice = await other.evaluate<string>(`document.querySelector(".notice").textContent`);
  assert.ok(notice.includes("is no group of the stores in the list"), "the page says that the objective is no group of the list");
  await other.waitFor(`document.querySelector(".list .prosopon-typst-page") !== null`);
  assert.ok((await other.evaluate<string>(`document.querySelector(".list").textContent`)).includes("Build the dock"), "the store that is held is listed");
});

app.scene("a store that nobody reaches is said in the library's words, not the browser's", async () => {
  const tab = await app.tab();
  await tab.navigate(`${BASE}#/?http://127.0.0.1:1/`);
  await tab.waitFor(`document.querySelector(".failed") !== null`);
  const words = await tab.evaluate<string>(`document.querySelector(".failed").textContent`);
  assert.ok(words.includes("The answer did not come"), words);
  assert.ok(!words.includes("Failed to fetch"), words);
});
