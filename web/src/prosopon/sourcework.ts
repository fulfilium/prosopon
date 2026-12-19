// The typesetter behind a source field (`sourcefield.ts`): the page's side asks it in a Web Worker, and the worker answers
// in the words of the `typeset` module's `highlight`, `compile_html`, `complete` and `hover`, which the machine reads.
// The compiler never runs on the page's thread. Both halves are here so the messages are declared once.

import type { SourceAnswer, SourceAsk } from "../wire/generated/sourcefield"

export namespace sourcework {
  // The file the field's text is set as.
  const MAIN = "/main.typ"

  type Request = { readonly id: number; readonly ask: SourceAsk }
  type Reply = { readonly id: number; readonly answer: SourceAnswer }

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

  const unanswered = (ask: SourceAsk, why: unknown): SourceAnswer => ({ type: "Unanswered", ask, why: String(why) })

  // The worker's half: `serve(assets)` is the whole of a worker's script.
  export const serve = (assets: Assets): void => {
    const loaded: Promise<{ module: Module; typesetter: Typesetter }> = (async () => {
      const module = (await import(/* @vite-ignore */ assets.script.href)) as Module
      await module.default({ module_or_path: assets.wasm })
      const typesetter = new module.Typesetter()
      for (const font of assets.fonts) typesetter.add_font(new Uint8Array(await (await fetch(font)).arrayBuffer()))
      return { module, typesetter }
    })()

    const answer = async (ask: SourceAsk): Promise<SourceAnswer> => {
      const { module, typesetter } = await loaded
      typesetter.set_file(MAIN, ask.source)
      switch (ask.type) {
        case "Compile":
          return { type: "Compiled", source: ask.source, spans: module.Typesetter.highlight(ask.source), compiled: typesetter.compile_html(MAIN) }
        case "Complete":
          return { type: "Offered", source: ask.source, offer: typesetter.complete(MAIN, ask.cursor, ask.explicit) }
        case "Hover":
          return { type: "Hovered", source: ask.source, hover: typesetter.hover(MAIN, ask.cursor) }
      }
    }

    self.onmessage = (e: MessageEvent<Request>): void => {
      const { id, ask } = e.data
      answer(ask).then(
        answer => self.postMessage({ id, answer } satisfies Reply),
        why => self.postMessage({ id, answer: unanswered(ask, why) } satisfies Reply),
      )
    }
  }

  // A compile that takes longer than this is given up on: the worker is stopped (it cannot be interrupted) and the next ask
  // starts a new one.
  export const LIMIT_MS = 2000

  // The page's half: asks the worker made by `spawn`. Every ask is answered: one that cannot be is `Unanswered`.
  // The first ask waits for the compiler to load, which may take longer than the limit, so the limit starts when the
  // worker first answers.
  export const client = (spawn: () => Worker): ((ask: SourceAsk) => Promise<SourceAnswer>) => {
    type Pending = (answer: SourceAnswer) => void
    let worker: Worker | null = null
    let ready = false
    let next = 0
    const pending = new Map<number, { ask: SourceAsk; resolve: Pending }>()

    const stop = (why: unknown): void => {
      worker?.terminate()
      worker = null
      ready = false
      const stopped = [...pending.values()]
      pending.clear()
      for (const { ask, resolve } of stopped) resolve(unanswered(ask, why))
    }

    const started = (): Worker => {
      if (worker !== null) return worker
      const made = spawn()
      made.onmessage = (e: MessageEvent<Reply>): void => {
        ready = true
        const waiting = pending.get(e.data.id)
        pending.delete(e.data.id)
        waiting?.resolve(e.data.answer)
      }
      made.onerror = (e): void => stop(e.message === "" ? "the typesetter stopped" : e.message)
      worker = made
      return made
    }

    return ask =>
      new Promise<SourceAnswer>(resolve => {
        const id = next++
        pending.set(id, { ask, resolve })
        started().postMessage({ id, ask } satisfies Request)
        if (ask.type === "Compile")
          setTimeout(() => (pending.has(id) && ready ? stop("This text took too long to set, so the last page is kept.") : undefined), LIMIT_MS)
      })
  }
}
export default sourcework
