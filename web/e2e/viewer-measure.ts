/**
 * The viewer's measure (`docs/viewer-plan.md`, section 3): from opening the page with a cold cache until the list is on
 * screen, and the bytes the page downloads, for the fixture store served from the page's own loopback host. Each of three
 * runs is a tab of its own with the HTTP cache and the service worker off. The time is the page's own clock at the moment
 * the typeset list is first in the document, so it includes the module, the typesetter and its fonts, `index.json` and
 * every object. Bytes are what crossed the wire, by what they are: the site's own files, the listing, the objects.
 *
 *   scripts/web-test.sh web/e2e/viewer-measure.ts
 */

import { fixtureStores } from "./fixture";
import { serve, suite } from "./harness";

const RUNS = 3;

const app = await suite("viewer-measure", [1280, 720]);
const BASE = await serve("viewer", fixtureStores);

// Stamps the page's clock when the list's first typeset page enters the document.
const STAMP = `new MutationObserver((_, watch) => {
  if (document.querySelector(".list .typst-page") === null) return;
  window.__listed = performance.now();
  watch.disconnect();
}).observe(document, { subtree: true, childList: true })`;

const sum = (sizes: readonly number[]): number => sizes.reduce((a, b) => a + b, 0);

app.scene("time to the list and bytes downloaded, with a cold cache", async () => {
  for (let run = 1; run <= RUNS; run++) {
    const tab = await app.tab();
    await tab.cold(true);
    await tab.beforeEveryDocument(STAMP);
    const stop = await tab.wire();
    await tab.navigate(`${BASE}#/?${BASE}fixture/rooted/`);
    await tab.waitFor(`window.__listed !== undefined`);
    const wired = stop();
    const listed = await tab.evaluate<number>(`window.__listed`);
    const of = (matches: (url: string) => boolean): { n: number; bytes: number } => {
      const these = wired.filter((w) => matches(w.url));
      return { n: these.length, bytes: sum(these.map((w) => w.bytes)) };
    };
    const objects = of((url) => url.includes("/objects/"));
    const listing = of((url) => url.endsWith("/index.json"));
    const site = of((url) => !url.startsWith("/fixture/"));
    console.log(
      `run ${run}: list on screen after ${Math.round(listed)} ms; site ${site.n} files ${site.bytes} bytes; listing ${listing.n} file ${listing.bytes} bytes; objects ${objects.n} files ${objects.bytes} bytes`,
    );
    await tab.close();
  }
});
