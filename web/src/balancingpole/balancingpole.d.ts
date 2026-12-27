// The toy's wasm module (`crates/prosopon-balancingpole`), copied beside the bundle by `web/run.sh`: declared so `tsc`
// resolves `import("./balancingpole.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The page around the picture. */
export class BalancingPage extends Program {}

/** The toy as the page plays it (`crates/prosopon-balancingpole/src/play.rs`). Times are in milliseconds, points in CSS pixels of the picture. */
export class Play {
  constructor(now: number)
  draw(late: string, now: number, wide: number, high: number, rail: number, sight: number, thought: number, truth: number): Uint32Array
  press(now: number, x: number, y: number, wide: number, high: number): void
  slide(now: number, x: number, y: number, wide: number, high: number): void
  lift(now: number): void
  says(): string
  free(): void
}
