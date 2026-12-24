// The example's wasm module (`crates/prosopon-example`), copied beside the bundle by `web/run.sh`: declared
// so `tsc` resolves `import("./example.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The store of record, kept in the page: a send's objects in, the frame it holds out. */
export class ExampleOffice {
  constructor()
  frame(): string
  send(body: string): string
  get(path: string): string
  free(): void
}

/** The example page, which writes tasks to the office. */
export class ExamplePage extends Program {}

/** The About page, which only reads what the office answers. */
export class AboutPage extends Program {}

/** The Lines page, a list that keeps its place in the address. */
export class LinesPage extends Program {}
