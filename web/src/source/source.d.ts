// The source field's wasm module (`crates/prosopon-source`), copied beside the bundle by `web/run.sh`: declared
// so `tsc` resolves `import("./source.js")` while esbuild keeps it external.

import type sourcefield from "../prosopon/sourcefield"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The circuit, as the host's `sourcefield.Circuit` reads it. */
export class SourceField implements sourcefield.Circuit {
  constructor()
  reading(): string
  step(event: string): string
  free(): void
}
