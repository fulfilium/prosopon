// The recipe box's wasm module (`crates/prosopon-recipes`), copied beside the bundle by `web/run.sh`.

import type run from "../prosopon/run"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The store of record, kept in the page: a tab's flags out, and a send's objects in and the objects held out. */
export class RecipesOffice {
  constructor()
  flags(actor: string, epoch: number): string
  send(body: string): string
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

/** The recipe box's page. */
export class RecipesPage extends Program {}
