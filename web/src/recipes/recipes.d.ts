// The recipe box's wasm module (`crates/prosopon-recipes`), copied beside the bundle by `web/run.sh`.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The store of record of a tab. The arguments and answers are the JSON of the types of `crates/prosopon-recipes`. */
export class RecipesOffice {
  /** The box of this run of the page, for `actor`. It holds the invented recipes alone. */
  constructor(run: string, actor: string)
  /** The box, which refuses to remove a recipe. It takes this one's place. */
  keeping(): RecipesOffice
  /** The flags of a page over the box and over what the `device` held when the page opened. */
  flags(run: string, epoch: bigint, device: string): string
  send(body: string): string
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
