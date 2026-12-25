/**
 * The viewer's measures (`docs/viewer-plan.md`, section 3). Each figure is a line `measure <name> <value>`.
 *
 * Drawing a list, at phone width, on the fixture's list and on one of 300 rows: from a click on "The open todos" on a todo's
 * page (the event's own time stamp) to the end of the first frame that holds the list, split at the moment the list's page is
 * in the document and its observers have run (`_dom`, which includes any layout a script forces), and the rest of the frame
 * (`_frame`). The page has typeset the list before
 * the click, so typesetting is not in it: it is printed beside it as `typeset_*`, from the page's own `typeset:compile`
 * measure over reloads. Rasterising and compositing off the main thread are in neither.
 *
 * Opening the page: from opening the page with a cold cache until the list is on
 * screen, and the bytes the page downloads, for the fixture store served from the page's own loopback host, or for the store in
 * the directory that `PROSOPON_MEASURE_STORE` names (one with an `objects/`, such as `roadmap/` of the library's `roadmap-data`
 * branch), which is served the same way with an `index.json` written beside it. Each of three
 * runs is a tab of its own with the HTTP cache and the service worker off. The time is the page's own clock at the moment
 * the typeset list is first in the document, so it includes the module, the typesetter and its fonts, `index.json` and
 * every object. Bytes are the bodies as the browser decoded them (the figures of section 3), by what they are: the site's own
 * files, the listing, the objects, and beside them what crossed the wire.
 *
 *   scripts/web-test.sh web/e2e/viewer-measure.ts
 */

import { fixtureStores, measuredStore } from "./fixture";
import { suite } from "../harness/harness";
import { serve } from "./apps";

const RUNS = 3;
const SAMPLES = 20;
const RELOADS = 10;

const app = await suite("viewer-measure", [1280, 720]);
const MEASURED = process.env["PROSOPON_MEASURE_STORE"];
const BASE = await serve("viewer", (site) => {
  fixtureStores(site, "--long");
  if (MEASURED !== undefined) measuredStore(MEASURED)(site);
});
const STORE = MEASURED === undefined ? "fixture/rooted/" : "fixture/measured/";

// Stamps the page's clock when the list's first typeset page enters the document.
const STAMP = `new MutationObserver((_, watch) => {
  if (document.querySelector(".list .prosopon-typst-page") === null) return;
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
    await tab.navigate(`${BASE}#/?${BASE}${STORE}`);
    await tab.waitFor(`window.__listed !== undefined`);
    const wired = stop();
    const listed = await tab.evaluate<number>(`window.__listed`);
    const of = (matches: (url: string) => boolean): { n: number; bytes: number; decoded: number } => {
      const these = wired.filter((w) => matches(w.url));
      return { n: these.length, bytes: sum(these.map((w) => w.bytes)), decoded: sum(these.map((w) => w.decoded)) };
    };
    const objects = of((url) => url.includes("/objects/"));
    const listing = of((url) => url.endsWith("/index.json"));
    const site = of((url) => !url.startsWith("/fixture/"));
    console.log(
      `run ${run}: list on screen after ${Math.round(listed)} ms; site ${site.n} files ${site.decoded} bytes; listing ${listing.n} file ${listing.decoded} bytes; objects ${objects.n} files ${objects.decoded} bytes (on the wire, headers included: ${site.bytes}, ${listing.bytes}, ${objects.bytes})`,
    );
    await tab.close();
  }
});

// Arms one sample: the click's time stamp, when the list's first typeset page enters the document, and when the frame that
// holds it has been rendered (a task queued from its animation frame runs after it).
const ARM = `(() => {
  delete window.__drawn;
  addEventListener("click", (click) => {
    new MutationObserver((_, watch) => {
      if (document.querySelector(".list .prosopon-typst-page") === null) return;
      const listed = performance.now();
      watch.disconnect();
      requestAnimationFrame(() => setTimeout(() => {
        window.__drawn = { dom: listed - click.timeStamp, frame: performance.now() - listed, total: performance.now() - click.timeStamp };
      }));
    }).observe(document, { subtree: true, childList: true });
  }, { capture: true, once: true });
  return true;
})()`;

const median = (values: readonly number[]): number => {
  const sorted = [...values].sort((a, b) => a - b);
  return (sorted[Math.floor((sorted.length - 1) / 2)]! + sorted[Math.ceil((sorted.length - 1) / 2)]!) / 2;
};

const print = (name: string, values: readonly number[]): void => {
  console.log(`measure ${name}_median_ms ${median(values).toFixed(1)}`);
  console.log(`measure ${name}_max_ms ${Math.max(...values).toFixed(1)}`);
};

for (const [list, store] of [["fixture", "fixture/rooted/"], ["long", "fixture/long/"]] as const) {
  app.scene(`time to draw the ${list} list at phone width, and to typeset it`, async () => {
    const tab = await app.tab();
    await tab.viewport(390, 844);
    await tab.navigate(`${BASE}#/?${BASE}${store}`);
    const listed = `document.querySelector(".list .prosopon-typst-page") !== null`;

    const typeset: number[] = [];
    for (let reload = 0; reload < RELOADS; reload++) {
      await tab.waitFor(listed, { timeout: 60000 });
      typeset.push(await tab.evaluate<number>(`performance.getEntriesByName("typeset:compile")[0].duration`));
      await tab.reload();
    }
    await tab.waitFor(listed, { timeout: 60000 });

    const hrefs = await tab.evaluate<string[]>(
      `[...new Set([...document.querySelectorAll(".list a")].map(a => a.getAttribute("href") ?? a.getAttributeNS("http://www.w3.org/1999/xlink", "href")).filter(h => h !== null && h.includes("/todo/")))]`,
    );
    const samples: { dom: number; frame: number; total: number }[] = [];
    for (let sample = 0; sample < SAMPLES; sample++) {
      await tab.navigate(`${BASE}${hrefs[sample % hrefs.length]!}`);
      await tab.waitFor(`document.querySelector(".todo .text") !== null`);
      await tab.evaluate(ARM);
      await tab.click(".to-list");
      await tab.waitFor(`window.__drawn !== undefined`);
      samples.push(await tab.evaluate(`window.__drawn`));
    }

    console.log(`measure draw_${list}_rows ${hrefs.length}`);
    print(`draw_${list}`, samples.map((s) => s.total));
    print(`draw_${list}_dom`, samples.map((s) => s.dom));
    print(`draw_${list}_frame`, samples.map((s) => s.frame));
    print(`typeset_${list}`, typeset);
    await tab.close();
  });
}
