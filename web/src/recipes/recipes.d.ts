// The recipe box's wasm module (`crates/prosopon-recipes`), copied beside the bundle by `web/run.sh`.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The store of record of a tab. The arguments and answers are the JSON of the types of `crates/prosopon-recipes`. */
export class RecipesOffice {
  /** The box of this run of the page, over what the device of `actor` held when the page opened. */
  constructor(run: string, actor: string, device: string)
  /** The box, which refuses to remove a recipe. It takes this one's place. */
  keeping(): RecipesOffice
  flags(run: string, epoch: bigint): string
  /** What to keep of a send. */
  roots(body: string): string
  /** Takes what the device keeps. */
  receive(things: string): void
  send(body: string): string
  /** Answers a send that was not kept, for the reason `why`. */
  refuse(body: string, why: string): string
  free(): void
}

/** The recipe box's page. */
export class RecipesPage extends Program {}

/** The sheets over the page, as `plain.mount` takes them. */
export class RecipesSheets {
  constructor()
  reading(): string
  step(event: string): string
  free(): void
}
