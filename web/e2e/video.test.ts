// The painter's film: one that a view mutes is silent, so a browser may start it, it loads only the page's own paths, and it
// stops when its path goes. The file server gives a film in parts, so that a person can seek in it.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { serveSite, suite } from "../harness/harness";

const site = mkdtempSync(join(tmpdir(), "prosopon-video-"));
copyFileSync("web/serve.mjs", join(site, "serve.mjs"));
for (const [from, to] of [["prosopon/painter", "painter"], ["wire/generated/viewtree", "wire"]])
  execFileSync("esbuild", [`web/src/${from}.ts`, "--bundle", "--format=esm", `--outfile=${join(site, `${to}.js`)}`], { encoding: "utf8" });
writeFileSync(
  join(site, "index.html"),
  `<!doctype html><meta charset="utf-8"><div id="root"></div>
<script type="module">
  import painter from "./painter.js"
  import { OP, TAGS } from "./wire.js"
  // The patches as the program prints them; every number and length here is under 128, so it is one byte.
  const words = text => [text.length, ...new TextEncoder().encode(text)]
  const door = { ...painter.PLAIN, owns: path => path.startsWith("media/") }
  const painted = painter.create(document.getElementById("root"), () => new Text(""), door, () => false)
  window.film = () => painted.apply(new Uint8Array([OP.Element, 1, 0, 0, TAGS.indexOf("video")]))
  window.set = (name, value) => painted.apply(new Uint8Array([OP.Set, 1, ...words(name), ...words(value)]))
  window.unset = name => painted.apply(new Uint8Array([OP.Unset, 1, ...words(name)]))
</script>`,
);

writeFileSync(join(site, "ten.mp4"), "0123456789");

const address = await serveSite(site);
const { page, scene } = await suite("video");

const open = async (): Promise<void> => {
  await page.navigate(address);
  await page.waitFor(`window.film !== undefined`);
  await page.evaluate(`film()`);
};
const read = <T>(what: string): Promise<T> => page.evaluate<T>(`(e => ${what})(document.querySelector("video"))`);

scene("a film that the view mutes is silent, and one it no longer mutes is not", async () => {
  await open();
  assert.equal(await read(`e.muted`), false);
  await page.evaluate(`set("muted", "")`);
  assert.equal(await read(`e.muted`), true);
  await page.evaluate(`unset("muted")`);
  assert.equal(await read(`e.muted`), false);
});

scene("a film and its picture load from the page's own paths and from nowhere else", async () => {
  await open();
  for (const name of ["src", "poster"]) {
    await page.evaluate(`set("${name}", "media/a")`);
    assert.equal(await read(`e.getAttribute("${name}")`), "media/a");
    await page.evaluate(`set("${name}", "https://example.org/a")`);
    assert.equal(await read(`e.getAttribute("${name}")`), null);
  }
});

scene("a film stops when the view takes its path away, or gives one that is not the page's", async () => {
  for (const gone of [`unset("src")`, `set("src", "https://example.org/a")`]) {
    await open();
    await page.evaluate(`set("src", "media/a")`);
    assert.notEqual(await read(`e.networkState`), 0);
    await page.evaluate(gone);
    assert.equal(await read(`e.networkState`), 0, gone);
  }
});

scene("the file server gives the part of a film that is asked for", async () => {
  const part = async (range: string): Promise<readonly [number, string | null, string]> => {
    const answer = await fetch(new URL("ten.mp4", address), { headers: { range } });
    return [answer.status, answer.headers.get("content-range"), await answer.text()];
  };
  assert.deepEqual(await part("bytes=2-4"), [206, "bytes 2-4/10", "234"]);
  assert.deepEqual(await part("bytes=7-"), [206, "bytes 7-9/10", "789"]);
  assert.deepEqual(await part("bytes=-2"), [206, "bytes 8-9/10", "89"]);
  assert.deepEqual(await part("bytes=0-99"), [206, "bytes 0-9/10", "0123456789"]);
  assert.deepEqual(await part("bytes=10-"), [416, "bytes */10", ""]);
  assert.equal((await fetch(new URL("ten.mp4", address))).status, 200);
});
