// The typesetter behind a source field (`sourcefield.ts`): it answers in the words of the `typeset` module's `highlight`,
// `compile_html`, `complete` and `hover`, which the circuit reads. A compile can take seconds, so a page asks it in a
// worker (`away.ts`).

import type { SourceAnswer, SourceAsk } from "../wire/generated/sourcefield"
import type away from "./away"
import fetched from "./fetched"

export namespace sourcework {
  // The file the field's text is set as.
  const MAIN = "/main.typ"

  // Where the application serves the compiler's module (built with the `html` and `ide` features) and the fonts.
  export type Assets = { readonly script: URL; readonly wasm: URL; readonly fonts: readonly URL[] }

  type Typesetter = {
    add_font(font: Uint8Array): number
    set_file(path: string, text: string): void
    compile_html(main: string): string
    complete(path: string, cursor: number, explicit: boolean): string
    hover(path: string, cursor: number): string
  }
  type Module = {
    readonly default: (input: { readonly module_or_path: URL }) => Promise<unknown>
    readonly Typesetter: (new () => Typesetter) & { highlight(source: string): string }
  }

  // The typesetter, once its compiler and fonts are here. An ask rejects only when the compiler itself broke, and then every
  // later one does.
  export const load = async (assets: Assets): Promise<(ask: SourceAsk) => Promise<SourceAnswer>> => {
    const module = (await import(/* @vite-ignore */ assets.script.href)) as Module
    await module.default({ module_or_path: assets.wasm })
    const typesetter = new module.Typesetter()
    for (const font of assets.fonts) typesetter.add_font(new Uint8Array(await (await fetched(font)).arrayBuffer()))

    return async ask => {
      typesetter.set_file(MAIN, ask.source)
      switch (ask.type) {
        case "Compile":
          return { type: "Compiled", at: ask.at, spans: module.Typesetter.highlight(ask.source), compiled: typesetter.compile_html(MAIN) }
        case "Complete":
          return { type: "Offered", source: ask.source, offer: typesetter.complete(MAIN, ask.cursor, ask.explicit) }
        case "Hover":
          return { type: "Hovered", source: ask.source, hover: typesetter.hover(MAIN, ask.cursor) }
      }
    }
  }

  const WHY: Readonly<Record<away.Why, string>> = {
    Unloaded: "The typesetter did not load. It is tried again when the text changes.",
    Slow: "This text took too long to set.",
    Broke: "The typesetter stopped. It is started again when the text changes.",
  }

  // How long a page waits for the typesetter in a worker, and what the field hears after that. The compiler is 20 MB, so
  // it may take a minute to load.
  export const waits: Omit<away.How<SourceAsk, SourceAnswer>, "spawn"> = {
    loading: 60_000,
    limit: 2000,
    unanswered: (ask, why) => ({ type: "Unanswered", ask, why: WHY[why] }),
  }
}
export default sourcework
