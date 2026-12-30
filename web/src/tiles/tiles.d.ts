// The tiles demo's wasm module (`crates/prosopon-tiles`), copied beside the bundle by `web/run.sh`: declared so `tsc`
// resolves `import("./tiles.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** `pane::Leaf`: a page's address and what a crumb calls it. */
export type Leaf = { readonly address: string; readonly name: string }

/** `tiles::running_kept`, in and out as JSON. */
export function running_kept(asked: string): string

/** The desk, as the host's `tiles.Circuit` reads it; `drawing` and `pulling` are JSON of a `Drawing<Leaf>`, and
 * `by` is JSON of a `Pull`. */
export class Desk {
  /** `kept` is what `kept()` answered on this device before, if it did. */
  constructor(kept: string | undefined)
  kept(): string
  changed(address: string): void
  room(w: number, h: number): void
  pull(before: number, after: number, by: string): void
  pulling(before: number, after: number, by: string): string
  /** The address of the desk with that page, or `undefined` where the address names no page. */
  requested(from: number | undefined, address: string): string | undefined
  /** The page the outline is about, by its address. */
  about(): string | undefined
  drawing(): string
  free(): void
}

/** A page of the desk; its flags are JSON of `reader::Flags`. */
export class ReaderPage extends Program {}

/** The window's bar. */
export class BarPage extends Program {}

/** The sheet over the bar, as `plain.mount` takes it. */
export class TilesSheets {
  constructor()
  reading(): string
  step(event: string): string
  free(): void
}
