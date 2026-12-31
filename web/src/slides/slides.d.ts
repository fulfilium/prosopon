// The deck's wasm module (`crates/prosopon-slides`), copied beside the bundle by `web/run.sh`: declared so `tsc` resolves
// `import("./slides.js")` while esbuild keeps it external.

import type run from "../prosopon/run"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The program, as the host's `run.Module` reads it. */
export class SlidesPage implements run.Module {
  constructor(flags: string)
  first(): Uint8Array
  input(json: string): Uint8Array | undefined
  reply(json: string, text: Uint8Array): Uint8Array | undefined
  look(anchor: number | undefined, ids: Uint32Array): Uint8Array | undefined
  hide(): void
  show(): Uint8Array | undefined
  news(): string
  next_new(): number | undefined
  event(id: number, on: number, words: string, at: number | undefined): Uint8Array | undefined
  effects(): string
  wrote(object: string): Uint8Array | undefined
  subs(): string
  asked(handle: number): string | undefined
  let_go(handle: number): Uint8Array
  free(): void
}

/** The stack of the one sheet over the page, as `plain.mount` takes it. */
export class SlidesSheets {
  constructor()
  reading(): string
  step(event: string): string
  free(): void
}
