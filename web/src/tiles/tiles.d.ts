// The tiles demo's wasm module (`crates/prosopon-tiles`), copied beside the bundle by `web/run.sh`: declared so `tsc`
// resolves `import("./tiles.js")` while esbuild keeps it external.

import type { Drawing } from "../wire/generated/tileshost"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** `tiles::running_kept`, in and out as JSON. */
export function running_kept(asked: string): string

/** The desk, as the host's `tiles.Machine` reads it; `drawing` is JSON of a `Drawing<string>`. */
export class Desk {
  constructor()
  changed(address: string): void
  room(w: number, h: number): void
  resize(before: number, after: number, first: number, second: number): void
  requested(from: number | undefined, address: string): string
  drawing(): string
  free(): void
}
export type { Drawing }
