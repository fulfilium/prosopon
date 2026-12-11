/**
 * The store viewer, built and served with no deployment behind it (`web/run.sh viewer`), in a browser: its address names a
 * store on the host that served the page (`#/?<base>/fixture/rooted/`), the page fetches the store's `index.json` and objects
 * from that host, and shows the list of open todos, typeset from the rows the program read: each todo's text, and the
 * groups that name it.
 */

import assert from "node:assert/strict";

import { fixtureStores } from "./fixture";
import { serve, suite } from "./harness";

const app = await suite("viewer", [1280, 720]);
const BASE = await serve("viewer", fixtureStores);

app.scene("the page reads a store's objects from the host and shows the list of its open todos with their groups", async () => {
  await app.page.navigate(`${BASE}#/?${BASE}fixture/rooted/`);
  await app.page.waitFor(`document.querySelector(".list .typst-page") !== null`);
  const words = await app.page.evaluate<string>(`document.querySelector(".list").textContent`);
  for (const text of ["Ship the first release", "Build it", "Fix the lints", "Draft the guide", "Water the plants"]) {
    assert.ok(words.includes(text), `the list shows ${text}`);
  }
  assert.ok(!words.includes("Tag the previous release"), "a completed todo is not in the list");
  assert.ok(words.includes("in Build it, Write it down"), "a todo shows the groups that name it");
});
