// The class a page's wasm module exports for each page, `viewtree::export_element!`'s: an application's `<app>.d.ts`
// declares its pages as this.

import type run from "./run"

/** A program, as the host's `run.Module` reads it. */
export declare class Program implements run.Module {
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
