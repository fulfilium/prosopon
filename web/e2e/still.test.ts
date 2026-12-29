// `still.ts` and `stay.ts` over a page of its own, read as the runtime reads it (`run.ts`): a button that draws in while it
// is held takes the next press at once, and one that has just moved takes none.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { serveSite, suite } from "../harness/harness";

const site = mkdtempSync(join(tmpdir(), "prosopon-still-"));
copyFileSync("web/serve.mjs", join(site, "serve.mjs"));
// One bundle for both, so that the looks and the presses hear of one another through one `stay`.
writeFileSync(join(site, "both.ts"), ["still", "stay"].map(name => `export { default as ${name} } from ${JSON.stringify(join(process.cwd(), "web/src/prosopon", name))}\n`).join(""));
execFileSync("esbuild", [join(site, "both.ts"), "--bundle", "--format=esm", `--outfile=${join(site, "both.js")}`], { encoding: "utf8" });
writeFileSync(
  join(site, "index.html"),
  `<!doctype html><meta charset="utf-8"><style>
body { margin: 0 } button { display: block; margin: 100px auto; width: 200px; height: 200px } button:active { transform: scale(0.97) }
</style><main><button>Press</button></main>
<script type="module">
  import { still, stay } from "./both.js"
  const root = document.querySelector("main")
  const ids = new Map([[root.firstElementChild, 1]])
  let last = null
  window.read = () => {
    const now = still.look(document.scrollingElement, root, null, n => ids.get(n))
    still.noted(last, now)
    last = now
  }
  stay.reads(read)
  window.clicks = 0
  root.firstElementChild.addEventListener("click", () => clicks++)
  window.settled = () => new Promise(done => setTimeout(done, stay.WINDOW_MS + 100))
  read()
</script>`,
);

const address = await serveSite(site);
const { page, scene } = await suite("still");

const at: readonly [number, number] = [187, 200];

/** A press, with the page read while the finger is down, as a frame reads it. */
const press = async (): Promise<void> => {
  await page.pointer("Down", at, "Finger");
  await page.evaluate(`read()`);
  await page.pointer("Up", at, "Finger");
  await page.evaluate(`read()`);
};
const open = async (): Promise<void> => {
  await page.navigate(address);
  await page.waitFor(`window.read !== undefined`);
  await page.evaluate(`settled()`);
};

scene("a button that draws in while it is held takes the next press at once", async () => {
  await open();
  await press();
  await press();
  await page.waitFor(`clicks === 2`);
});

scene("a button that has just moved takes no press", async () => {
  await open();
  await page.evaluate(`(document.querySelector("button").style.marginTop = "103px", read())`);
  await press();
  assert.equal(await page.evaluate(`clicks`), 0);
  await page.evaluate(`settled()`);
  await press();
  await page.waitFor(`clicks === 1`);
});
