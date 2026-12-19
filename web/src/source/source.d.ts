// The source field's wasm module (`crates/prosopon-source`), copied beside the bundle by `web/run.sh`: declared
// so `tsc` resolves `import("./source.js")` while esbuild keeps it external.

import type sourcefield from "../prosopon/sourcefield"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The machine, as the host's `sourcefield.Machine` reads it. */
export class SourceField implements sourcefield.Machine {
  constructor()
  reading(): string
  step(event: string): string
  free(): void
}
