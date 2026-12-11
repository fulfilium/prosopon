// A Typst document in the page: its source compiled once, in the tab, and each of its pages drawn as SVG into the block
// that names it. The compiler and the renderer are typst.ts's WebAssembly modules, which the application serves beside the
// page with the fonts the source names; they are loaded on the first ask of the document, so a page that shows none of
// it never loads them. Nothing is fetched from anywhere else.
//
// A document the compiler refuses has one page, which shows the compiler's words. A page that has data for the document
// gives it with the ask (`read(label, data)`): the document reads it as the JSON file `/data.json` (`json("/data.json")`),
// so the data is values in the document and never markup.

import type { Answer } from "../wire/generated/viewtree"
import effects from "./effects"
import { measure } from "./measure"
import type painter from "./painter"

export namespace typeset {
  // Where the application serves the source, the compiler's and the renderer's modules and the font files.
  export type Assets = {
    readonly source: URL
    readonly compiler: Module
    readonly renderer: Module
    readonly fonts: readonly URL[]
  }
  // A wasm-bindgen module: its script and its wasm.
  export type Module = { readonly script: URL; readonly wasm: URL }

  export type T = {
    // A block keyed by a page's number, from 1, shows that page, fitted to its pane by the page's aspect ratio. A key that
    // names no page leaves the block at its fallback.
    readonly door: painter.Door
    // The document, as the answer to an ask: `{ pages, metadata }`, its count of pages and the value of each `metadata`
    // labelled `label`, in the document's order. With `data`, the document is compiled again with that data and the
    // blocks draw its pages; without, it is the document as it was last compiled, or with no data on the first ask.
    readonly read: (label: string, data?: unknown) => Promise<Answer>
  }

  // The part of typst.ts's modules this host calls.
  type Compiled = { readonly result?: Uint8Array; readonly diagnostics?: readonly string[] }
  type Compiler = {
    add_source(path: string, content: string): boolean
    compile(main: string, inputs: null, format: "vector", diagnostics: typeof UNIX): Compiled
    query(main: string, inputs: null, selector: string, field: "value"): string
  }
  type Init = (input: { readonly module_or_path: URL }) => Promise<unknown>
  type CompilerModule = {
    readonly default: Init
    readonly TypstCompilerBuilder: new () => {
      set_dummy_access_model(): void
      add_raw_font(font: Uint8Array): Promise<void>
      build(): Promise<Compiler>
    }
  }
  type Session = { free(): void }
  type RendererModule = {
    readonly default: Init
    readonly TypstRendererBuilder: new () => { build(): Promise<{ session_from_artifact(artifact: Uint8Array, format: "vector"): Session; svg_data(session: Session): string }> }
  }

  // typst.ts's diagnostics as `path:line:column: severity: message`, one string each.
  const UNIX = 2
  const SVG = "http://www.w3.org/2000/svg"

  type Page = { readonly type: "Drawn"; readonly svg: SVGSVGElement } | { readonly type: "Refused"; readonly words: string }
  type Document = { readonly pages: readonly Page[]; readonly metadata: (label: string) => unknown }

  // The file the document reads its data from.
  const DATA = "/data.json"

  const refused = (words: string): Document => ({ pages: [{ type: "Refused", words }], metadata: () => [] })

  // The renderer draws the pages one under another in one SVG, each a group that carries its size. Each page becomes an
  // SVG of its own: the styles and definitions the pages share, and the page's group at the origin, its view box the
  // page's size, so the SVG keeps the page's aspect ratio in whatever box it fills. The SVG is read as HTML reads one
  // inline (its script is not XML, and a template runs nothing), and only its styles, definitions and pages are kept.
  const cut = (svg: string): Page[] => {
    const read = document.createElement("template")
    read.innerHTML = svg
    const whole = [...(read.content.firstElementChild?.children ?? [])]
    const shared = whole.filter(e => e.localName === "style" || e.localName === "defs")
    const pages = whole.filter(e => e.classList.contains("typst-page"))
    return pages.map(group => {
      const page = document.createElementNS(SVG, "svg")
      page.setAttribute("viewBox", `0 0 ${group.getAttribute("data-page-width")} ${group.getAttribute("data-page-height")}`)
      page.setAttribute("width", "100%")
      page.setAttribute("height", "100%")
      const own = document.importNode(group, true)
      own.removeAttribute("transform")
      page.append(...shared.map(e => document.importNode(e, true)), own)
      return { type: "Drawn", svg: page }
    })
  }

  const fetched = async (url: URL): Promise<Response> => {
    const response = await fetch(url)
    if (!response.ok) throw new Error(`${url.pathname}: ${response.status} ${response.statusText}`)
    return response
  }

  // The compiler and the renderer, loaded and built once; the answer compiles the source with `data` and draws its pages.
  // The source's file name is its path for the compiler, so its words name the file the application serves.
  const prepare = async (assets: Assets): Promise<(data: unknown) => Document> => {
    const main = assets.source.pathname.slice(assets.source.pathname.lastIndexOf("/"))
    const [compilers, renderers, source, fonts] = await Promise.all([
      import(assets.compiler.script.href) as Promise<CompilerModule>,
      import(assets.renderer.script.href) as Promise<RendererModule>,
      fetched(assets.source).then(r => r.text()),
      Promise.all(assets.fonts.map(url => fetched(url).then(r => r.arrayBuffer()))),
    ])
    await Promise.all([compilers.default({ module_or_path: assets.compiler.wasm }), renderers.default({ module_or_path: assets.renderer.wasm })])
    const builder = new compilers.TypstCompilerBuilder()
    builder.set_dummy_access_model()
    for (const font of fonts) await builder.add_raw_font(new Uint8Array(font))
    const compiler = await builder.build()
    compiler.add_source(main, source)
    const renderer = await new renderers.TypstRendererBuilder().build()
    return data => {
      const start = performance.now()
      if (data !== undefined) compiler.add_source(DATA, JSON.stringify(data))
      const compiled = compiler.compile(main, null, "vector", UNIX)
      const compiledAt = performance.now()
      if (compiled.result === undefined) return refused((compiled.diagnostics ?? []).join("\n"))
      const session = renderer.session_from_artifact(compiled.result, "vector")
      const pages = cut(renderer.svg_data(session))
      session.free()
      measure("typeset:compile", start, { pages: pages.length, drawn: Math.round(performance.now() - compiledAt) })
      return { pages, metadata: label => JSON.parse(compiler.query(main, null, `<${label}>`, "value")) }
    }
  }

  const box = (className: string): HTMLDivElement => {
    const div = document.createElement("div")
    div.className = className
    div.style.width = "100%"
    div.style.height = "100%"
    return div
  }

  const drawing = (page: Page): painter.Drawing => () => {
    switch (page.type) {
      case "Drawn": {
        const div = box("typeset")
        div.append(page.svg.cloneNode(true))
        return div
      }
      case "Refused": {
        const div = box("typeset refused")
        div.append(Object.assign(document.createElement("pre"), { textContent: page.words }))
        return div
      }
    }
  }

  // The page a key names: its number from 1, in decimal digits alone.
  const numbered = (key: string): number | null => (/^[1-9]\d*$/.test(key) ? Number(key) : null)

  export const of = (assets: Assets): T => {
    // Prepared on the first ask, once.
    let prepared: Promise<(data: unknown) => Document> | null = null
    const compile = (data: unknown): Promise<Document> =>
      (prepared ??= prepare(assets)).then(typeset => typeset(data)).catch((e: unknown) => refused(e instanceof Error ? e.message : String(e)))
    // The document the blocks draw: the last one compiled.
    let current: Promise<Document> | null = null
    const loaded = (): Promise<Document> => (current ??= compile(undefined))
    return {
      door: {
        plain: text => Object.assign(box("typeset"), { textContent: text }),
        held: key => {
          const n = numbered(key)
          return n === null ? Promise.resolve(null) : loaded().then(d => {
            const page = d.pages[n - 1]
            return page === undefined ? null : drawing(page)
          })
        },
        owns: () => false,
      },
      read: (label, data) =>
        (data === undefined ? loaded() : (current = compile(data))).then(d => {
          try {
            return effects.done({ pages: d.pages.length, metadata: d.metadata(label) })
          } catch (e: unknown) {
            return { type: "Refused", status: 422, words: e instanceof Error ? e.message : String(e) }
          }
        }),
    }
  }
}
export default typeset
