// The example's wasm module (`crates/prosopon-example`), copied beside the bundle by `web/run.sh`: declared
// so `tsc` resolves `import("./example.js")` while esbuild keeps it external.

import type run from "../prosopon/run"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The store of record, kept in the page: a send's objects in, the frame it holds out. */
export class ExampleOffice {
  constructor()
  frame(): string
  send(body: string): string
  get(path: string): string
  free(): void
}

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

/** The example page, which writes tasks to the office. */
export class ExamplePage extends Program {}

/** The About page, which only reads what the office answers. */
export class AboutPage extends Program {}
