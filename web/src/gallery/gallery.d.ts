// The gallery's wasm module (`crates/prosopon-gallery`), copied beside the bundle by `web/run.sh`: declared
// so `tsc` resolves `import("./gallery.js")` while esbuild keeps it external.

import type run from "../prosopon/run"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** A program, as the host's `run.Module` reads it. */
declare class Program implements run.Module {
  constructor(flags: string)
  first(): Uint8Array
  input(json: string): Uint8Array | undefined
  reply(json: string, text: Uint8Array): Uint8Array | undefined
  look(ids: Uint32Array): Uint8Array | undefined
  show(): Uint8Array | undefined
  waiting(): number
  event(id: number, on: number, words: string, at: number | undefined): Uint8Array | undefined
  effects(): string
  turn(): number | undefined
  wrote(turn: number, object: string): void
  subs(): string
  asked(handle: number): string | undefined
  let_go(handle: number): Uint8Array
  free(): void
}

/** The gallery page: the catalogue of the component library. */
export class GalleryPage extends Program {}
