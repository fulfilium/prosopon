/**
 * The host's growth of a field of lines (`web/src/prosopon/grow.ts`) under the real stylesheet, in a browser: a field one
 * line high when it holds one, as high as its content up to `most` lines, and then scrolled to its end.
 */

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PHONE, serveSite, suite } from "../harness/harness";

const app = await suite("field", PHONE);

const site = mkdtempSync(join(tmpdir(), "prosopon-field-"));
copyFileSync("web/serve.mjs", join(site, "serve.mjs"));
copyFileSync("web/src/prosopon/tokens.css", join(site, "tokens.css"));
copyFileSync("web/src/wire/generated/components.css", join(site, "components.css"));
execFileSync("esbuild", ["web/src/prosopon/grow.ts", "--bundle", "--format=esm", "--target=es2022", `--outfile=${join(site, "grow.js")}`], { encoding: "utf8" });
writeFileSync(
  join(site, "index.html"),
  `<!doctype html>
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="stylesheet" href="tokens.css">
<link rel="stylesheet" href="components.css">
<style>html { overflow-anchor: none }</style>
<div class="prosopon-field"><label class="prosopon-field-label" for="draft">Draft</label>
<textarea id="draft" class="prosopon-tap prosopon-field-input" rows="1" data-most="6"></textarea></div>
<div style="height: 1200px; overflow-anchor: none"></div>
<script type="module">
  import grow from "./grow.js"
  grow.watch(document.body)
  window.grow = grow
</script>`,
);
const BASE = await serveSite(site);

const lines = (n: number): string => Array.from({ length: n }, (_, i) => `line ${i + 1}`).join("\n");

// The field's height in lines of its own line height, and whether its last line is in view.
const measure = `(() => {
  const f = document.querySelector("#draft");
  const s = getComputedStyle(f);
  const frame = parseFloat(s.paddingTop) + parseFloat(s.paddingBottom) + parseFloat(s.borderTopWidth) + parseFloat(s.borderBottomWidth);
  return { lines: Math.round((f.offsetHeight - frame) / parseFloat(s.lineHeight)), atEnd: f.scrollTop + f.clientHeight >= f.scrollHeight - 1 };
})()`;

const fill = (text: string): string => `(() => { const f = document.querySelector("#draft"); f.value = ${JSON.stringify(text)}; window.grow.all(document); return true })()`;

app.scene("a field of lines grows with its content to its most, and then shows its last line", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`typeof window.grow === "object"`);
  for (const [text, shown] of [["", 1], [lines(1), 1], [lines(3), 3], [lines(6), 6]] as const) {
    await app.page.evaluate(fill(text));
    assert.equal((await app.page.evaluate<{ lines: number }>(measure)).lines, shown, `${shown} lines for ${JSON.stringify(text.slice(0, 20))}`);
  }
  await app.page.evaluate(fill(`${lines(40)} and the last words`));
  assert.deepEqual(await app.page.evaluate(measure), { lines: 6, atEnd: true }, "a long text stops at 6 lines, scrolled to its end");
  await app.page.evaluate(fill(lines(2)));
  assert.equal((await app.page.evaluate<{ lines: number }>(measure)).lines, 2, "it shrinks when the text does");
});

app.scene("a field that is typed in grows on each input", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`typeof window.grow === "object"`);
  await app.page.evaluate(`(() => { const f = document.querySelector("#draft"); f.value = ${JSON.stringify(lines(4))}; f.dispatchEvent(new Event("input", { bubbles: true })); return true })()`);
  assert.equal((await app.page.evaluate<{ lines: number }>(measure)).lines, 4);
});

app.scene("fitting a field does not move a page scrolled to its foot", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`typeof window.grow === "object"`);
  await app.page.evaluate(fill(lines(6)));
  const scrolled = await app.page.evaluate<number>(`(() => { scrollTo(0, document.documentElement.scrollHeight); return scrollY })()`);
  assert.ok(scrolled > 0, "the page scrolls");
  assert.equal(await app.page.evaluate<number>(`(() => { window.grow.all(document); return scrollY })()`), scrolled, "a fit leaves the scroll where it was");
});
