/**
 * How long the step that decides whether news is drawn or waits takes (`crates/viewtree/src/still.rs`), on a list of
 * 612 rows (`crates/components/examples/long_list.rs`) where a reading changes one row, with the processor slowed four
 * times. Each figure is a line `measure <name> <value>`. A row changed out of view is drawn (`still_below_*`) and one
 * in view waits (`still_seen_*`). The time is the wasm's own step, which makes the view, weighs it and prints the
 * patches; applying them to a document is not in it.
 *
 *   nix develop -c scripts/web-test.sh web/e2e/still-measure.ts
 */

import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

import { suite } from "../harness/harness";
import { serve } from "./apps";

const RUNS = 3;
const SAMPLES = 40;
const SLOWER = 4;

const app = await suite("still-measure");
const BASE = await serve("example", (site) => {
  const target = "wasm32-unknown-unknown";
  execFileSync("cargo", ["build", "--profile", "wasm-release", "--target", target, "-p", "components", "--example", "long_list"], { encoding: "utf8" });
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", site, `target/${target}/wasm-release/examples/long_list.wasm`], { encoding: "utf8" });
  writeFileSync(join(site, "long.html"), `<!doctype html><meta charset="utf-8"><script type="module">
import init, { LongList } from "./long_list.js";
await init();
window.LongList = LongList;
</script>`);
});

// The first elements drawn are those of the first rows, so these ids put a phone's screenful of rows in view.
const IDS = 80;

const median = (values: readonly number[]): number => {
  const sorted = [...values].sort((a, b) => a - b);
  return (sorted[Math.floor((sorted.length - 1) / 2)]! + sorted[Math.ceil((sorted.length - 1) / 2)]!) / 2;
};

app.scene("the step that weighs one changed row of 612", async () => {
  for (let run = 1; run <= RUNS; run++) {
    const tab = await app.tab();
    await tab.navigate(`${BASE}long.html`);
    await tab.waitFor(`window.LongList !== undefined`);
    await tab.throttle(SLOWER);
    for (const [name, row] of [["below", 300], ["seen", 2]] as const) {
      // Each sample is a page of its own, so each times the first reading it hears.
      const samples = await tab.evaluate<{ ms: number; patched: number; seen: number }[]>(`Array.from({ length: ${SAMPLES} }, () => {
        const page = new LongList(${IDS});
        const from = performance.now();
        const patched = page.reading(${row});
        const ms = performance.now() - from;
        const seen = page.seen();
        page.free();
        return { ms, patched, seen };
      })`);
      const times = samples.map((s) => s.ms);
      console.log(`run ${run} ${name}: ${samples[0]!.seen} rows in view, ${samples[0]!.patched} bytes of patches`);
      console.log(`measure still_${name}_run${run}_median_ms ${median(times).toFixed(1)}`);
      console.log(`measure still_${name}_run${run}_max_ms ${Math.max(...times).toFixed(1)}`);
    }
    await tab.close();
  }
});
