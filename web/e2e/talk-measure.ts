/**
 * What one more message costs a talk on a signed shelf (`docs/shelf-holders.md`), at phone width with the processor slowed
 * by 6. The page is `prosopon-talk`; a press takes the next letter, as a socket would. Each figure is a line
 * `measure <name> <value>`, over 20 letters: `total`, from the press (the event's own time stamp) to the end of the first
 * frame that holds the message, and within it `exchange`, which joins the letter and keeps what it brought, and `by`
 * (`Shelf::by`, from the page's own marks). The talk is written and signed in the page before the first press, and that
 * time is not in any figure. `PROSOPON_MEASURE_TALKS` names the lengths, 200,1000,5000 by default.
 *
 *   PROSOPON_E2E_WAIT_MS=200000 nix develop -c scripts/web-test.sh web/e2e/talk-measure.ts
 */

import assert from "node:assert/strict";
import { suite } from "../harness/harness";
import { serve } from "./apps";

const SAMPLES = 20;
const SLOWED = 6;
const TALKS = (process.env["PROSOPON_MEASURE_TALKS"] ?? "200,1000,5000").split(",").map(Number);

const app = await suite("talk-measure", [390, 844]);
const BASE = await serve("talk");

const ARM = `(() => {
  delete window.__drawn;
  performance.clearMarks();
  addEventListener("click", (click) => {
    new MutationObserver((_, watch) => {
      watch.disconnect();
      requestAnimationFrame(() => setTimeout(() => {
        const span = (name) => performance.getEntriesByName(name + ":end").at(-1).startTime - performance.getEntriesByName(name + ":start").at(-1).startTime;
        window.__drawn = { total: performance.now() - click.timeStamp, exchange: span("exchange"), by: span("by") };
      }));
    }).observe(document, { subtree: true, childList: true, characterData: true });
  }, { capture: true, once: true });
  return true;
})()`;

const ROWS = `document.querySelectorAll(".talk .message").length`;

const median = (values: readonly number[]): number => {
  const sorted = [...values].sort((a, b) => a - b);
  return (sorted[Math.floor((sorted.length - 1) / 2)]! + sorted[Math.ceil((sorted.length - 1) / 2)]!) / 2;
};

for (const messages of TALKS) {
  app.scene(`a letter arrives in a talk of ${messages}`, async () => {
    const tab = await app.tab();
    await tab.viewport(390, 844);
    await tab.navigate(`${BASE}?n=${messages}`);
    await tab.waitFor(`${ROWS} === ${messages}`, { timeout: 1_800_000 });
    await tab.throttle(SLOWED);
    const samples: { total: number; exchange: number; by: number }[] = [];
    for (let sample = 1; sample <= SAMPLES; sample++) {
      await tab.evaluate(ARM);
      await tab.click("button");
      await tab.waitFor(`window.__drawn !== undefined`, { timeout: 600_000 });
      samples.push(await tab.evaluate(`window.__drawn`));
      assert.equal(await tab.evaluate<number>(ROWS), messages + sample);
    }
    for (const part of ["total", "exchange", "by"] as const) {
      const values = samples.map((s) => s[part]);
      console.log(`measure talk_${messages}_${part}_median_ms ${median(values).toFixed(1)}`);
      console.log(`measure talk_${messages}_${part}_max_ms ${Math.max(...values).toFixed(1)}`);
    }
    await tab.close();
  });
}
