// The tiles demo's wasm module (`crates/prosopon-tiles`), copied beside the bundle by `web/run.sh`: declared so `tsc`
// resolves `import("./tiles.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** `pane::Leaf`: a page's address, and what it is called over its window. */
export type Leaf = { readonly address: string; readonly name: string }

/** `tiles::running_kept`, in and out as JSON. */
export function running_kept(asked: string): string

/** The desktop on the screen, as the host's `tiles.Circuit` reads it. What is JSON is JSON of the types of `tileshost.ts`. */
export class Desk {
  /** `kept` is what `kept()` answered on this device before, if it did. */
  constructor(kept: string | undefined)
  kept(): string
  arrives(address: string, before: string | undefined): string
  room(w: number, h: number): void
  /** A `Press` in, a `Step | null` out. */
  pressed(press: string): string
  /** A `Followed` out. */
  followed(from: string, written: string): string
  /** A `Touch` in, an `Answer` out. */
  touched(touch: string): string
  /** The page the outline is about, by its address. */
  about(): string | undefined
  /** The `Drawing<Leaf>`. */
  drawing(): string
  free(): void
}

/** A page of the desktop; its flags are JSON of `reader::Flags`. */
export class ReaderPage extends Program {}

/** The window's bar. */
export class BarPage extends Program {}
