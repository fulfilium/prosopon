// The recipe box's wasm module (`crates/prosopon-recipes`), copied beside the bundle by `web/run.sh`.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The store of record, kept in the page: a tab's flags out, and a send's objects in and the objects held out. */
export class RecipesOffice {
  constructor()
  /** The box, which refuses to remove a recipe. */
  static keeping(): RecipesOffice
  flags(actor: string, epoch: number): string
  send(body: string): string
  free(): void
}

/** The recipe box's page. */
export class RecipesPage extends Program {}
