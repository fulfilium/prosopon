// The tiles demo's wasm module (`crates/prosopon-tiles`), copied beside the bundle by `web/run.sh`: declared so `tsc`
// resolves `import("./tiles.js")` while esbuild keeps it external.

import type { Drawing } from "../wire/generated/tileshost"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** `tiles::running_kept`, in and out as JSON. */
export function running_kept(asked: string): string

/** The desk, as the host's `tiles.Circuit` reads it; `drawing` and `pulling` are JSON of a `Drawing<string>`, and
 * `by` is JSON of a `Pull`. */
export class Desk {
  constructor()
  changed(address: string): void
  room(w: number, h: number): void
  pull(before: number, after: number, by: string): void
  pulling(before: number, after: number, by: string): string
  requested(from: number | undefined, address: string): string
  drawing(): string
  free(): void
}
export type { Drawing }
