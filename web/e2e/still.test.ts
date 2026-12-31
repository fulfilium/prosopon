// `still.ts` and `stay.ts` over a page of its own, read as the runtime reads it (`run.ts`): which presses count.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { serveSite, suite } from "../harness/harness";
import { stands } from "./stands";

const site = mkdtempSync(join(tmpdir(), "prosopon-still-"));
copyFileSync("web/serve.mjs", join(site, "serve.mjs"));
// Split, so that the looks and the presses hear of one another through one `stay`.
execFileSync("esbuild", ["web/src/prosopon/still.ts", "web/src/prosopon/stay.ts", "--bundle", "--splitting", "--format=esm", `--outdir=${site}`], { encoding: "utf8" });
writeFileSync(
  join(site, "index.html"),
  `<!doctype html><meta charset="utf-8"><style>
body { margin: 0 } button { display: block; margin: 100px auto; width: 200px; height: 200px } button:active { transform: scale(0.97) }
</style><main><button>Press</button></main>
<script type="module">
  import still from "./still.js"
  import stay from "./stay.js"
  const root = document.querySelector("main")
  // With ?words the first drawing is words alone, and the button comes later.
  if (location.search === "?words") root.innerHTML = "<p>Words</p>"
  const ids = new Map([[root.firstElementChild, 1]])
  window.clicks = 0
  window.put = () => {
    const button = document.createElement("button")
    button.textContent = "Press"
    button.addEventListener("click", () => clicks++)
    ids.set(button, ids.size + 1)
    root.replaceChildren(button)
    read()
  }
  let last = null
  // With ?two a second program draws beside the first and is read in the same task, as two panes of a desk are.
  const beside = () => {
    const other = document.createElement("main")
    other.innerHTML = "<button>Beside</button>"
    document.body.prepend(other)
    other.firstElementChild.addEventListener("click", () => clicks++)
    still.noted(null, still.look(document.scrollingElement, other, null, () => 2))
  }
  window.read = () => {
    const now = still.look(document.scrollingElement, root, null, n => ids.get(n))
    still.noted(last, now)
    last = now
  }
  stay.reads(read)
  root.firstElementChild.addEventListener("click", () => clicks++)
  read()
  if (location.search === "?two") beside()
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
const open = async (query = ""): Promise<void> => {
  await page.navigate(`${address}${query}`);
  await page.waitFor(`window.read !== undefined`);
};

scene("a press right after the first drawing counts", async () => {
  await open();
  await press();
  await page.waitFor(`clicks === 1`);
});

scene("a press counts on a second program that is first read with the first", async () => {
  await open("?two");
  await press();
  await page.waitFor(`clicks === 1`);
});

scene("a press counts on the first control to come to a document that showed only words", async () => {
  await open("?words");
  await page.evaluate(`put()`);
  await press();
  await page.waitFor(`clicks === 1`);
});

scene("a control in the place of another takes no press at first, and takes one later", async () => {
  await open();
  await page.evaluate(`put()`);
  await press();
  assert.equal(await page.evaluate(`clicks`), 0);
  await stands();
  await press();
  await page.waitFor(`clicks === 1`);
});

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
  await stands();
  await press();
  await page.waitFor(`clicks === 1`);
});
