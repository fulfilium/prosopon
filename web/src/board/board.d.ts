// The board's wasm module (`crates/prosopon-board`), copied beside the bundle by `web/run.sh`: declared so `tsc`
// resolves `import("./board.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The board's page. */
export class BoardPage extends Program {}
