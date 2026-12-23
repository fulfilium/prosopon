// The counter's wasm module (`crates/prosopon-counter`), copied beside the bundle by `web/run.sh`: declared
// so `tsc` resolves `import("./counter.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The counter's page. */
export class CounterPage extends Program {}
