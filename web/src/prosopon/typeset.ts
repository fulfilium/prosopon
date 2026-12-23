// A Typst document in the page: its source compiled once, in the tab, and each of its pages drawn as SVG into the block
// that names it. The compiler is the `typeset` crate's WebAssembly module (`crates/typeset`), which the application serves
// beside the page with the fonts the source names; it is loaded on the first ask of the document, so a page that shows
// none of it never loads it. Nothing is fetched from anywhere else.
//
// A document the compiler refuses has one page, which shows the compiler's words. A page that has data for the document
// gives it with the ask (`read(label, data)`): the document reads it as the JSON file `/data.json` (`json("/data.json")`),
// so the data is values in the document and never markup.

import type { Answer } from "../wire/generated/viewtree"
import effects from "./effects"
import { measure } from "./measure"
import type painter from "./painter"

export namespace typeset {
  // Where the application serves the source, the compiler's module and the font files.
  export type Assets = {
    readonly source: URL
    readonly compiler: Module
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

  // The part of the `typeset` module this host calls. A compile that fails throws what the compiler said, as
  // `path:line:column: severity: message` lines.
  type Typesetter = {
    add_font(font: Uint8Array): number
    set_file(path: string, text: string): void
    compile(main: string): string[]
    metadata(label: string): string
  }
  type CompilerModule = {
    readonly default: (input: { readonly module_or_path: URL }) => Promise<unknown>
    readonly Typesetter: new () => Typesetter
  }

  const SVG = "http://www.w3.org/2000/svg"

  type Page = { readonly type: "Drawn"; readonly svg: SVGSVGElement } | { readonly type: "Refused"; readonly words: string }
  type Document = { readonly pages: readonly Page[]; readonly metadata: (label: string) => unknown }

  // The file the document reads its data from.
  const DATA = "/data.json"

  const refused = (words: string): Document => ({ pages: [{ type: "Refused", words }], metadata: () => [] })

  // The compiler draws each glyph as a `<use>` of a symbol, and the browser draws each `<use>` as a tree of its own: a page of
  // a few hundred lines holds thousands, and its style and layout are a pause a reader feels. A glyph's outline is a path that
  // says only its `d`, `M 0 0` and then relative commands (no capital but `Z`), so adjacent glyphs painted alike are one path, each outline begun where its `<use>` stood.
  // A glyph that is not one outline (a colour glyph, or the box drawn for one the compiler cannot) and paint that is a reference (a gradient, which the `<use>` places)
  // keep their `<use>`.
  const OUTLINE = /^M 0 0([^A-Y]*)$/
  const HREF = "xlink:href"
  const joined = (drawn: SVGSVGElement): void => {
    const outlines = new Map<string, string>(
      [...drawn.querySelectorAll("symbol")].flatMap(symbol => {
        const only = symbol.children.length === 1 ? symbol.firstElementChild : null
        const d = only?.localName === "path" && only.attributes.length === 1 ? only.getAttribute("d") : null
        const rest = OUTLINE.exec(d ?? "")?.[1]
        return rest === undefined ? [] : [[`#${symbol.id}`, rest] as const]
      }),
    )
    let run: { readonly path: Element; readonly paint: string; d: string } | null = null
    const written = (): void => run?.path.setAttribute("d", run.d)
    for (const use of drawn.querySelectorAll("use")) {
      const outline = outlines.get(use.getAttribute(HREF) ?? "")
      const paint = [...use.attributes].filter(a => a.name !== "x" && a.name !== "y" && a.name !== HREF)
      if (outline === undefined || paint.some(a => a.value.startsWith("url("))) continue
      const placed = `M ${use.getAttribute("x") ?? 0} ${use.getAttribute("y") ?? 0}${outline}`
      const alike = paint.map(a => `${a.name}=${a.value}`).join(" ")
      if (run !== null && run.paint === alike && run.path === use.previousElementSibling) {
        run.d += placed
        use.remove()
        continue
      }
      written()
      const path = document.createElementNS(SVG, "path")
      for (const a of paint) path.setAttribute(a.name, a.value)
      use.replaceWith(path)
      run = { path, paint: alike, d: placed }
    }
    written()
  }

  // The compiler gives each page as an SVG of its own, its view box the page's size. The page keeps that box, so it keeps its
  // aspect ratio in whatever box it fills, and its drawing moves into a group that names it: the page's number, from 1.
  // The SVG is read as HTML reads one inline (its script is not XML, and a template runs nothing).
  const cut = (svgs: readonly string[]): Page[] =>
    svgs.map((text, index) => {
      const read = document.createElement("template")
      read.innerHTML = text
      const drawn = read.content.firstElementChild as SVGSVGElement
      joined(drawn)
      const page = document.createElementNS(SVG, "svg")
      page.setAttribute("viewBox", drawn.getAttribute("viewBox") as string)
      page.setAttribute("width", "100%")
      page.setAttribute("height", "100%")
      const own = document.createElementNS(SVG, "g")
      own.setAttribute("class", "typst-page")
      own.setAttribute("data-tid", String(index + 1))
      own.append(...[...drawn.childNodes].map(node => document.importNode(node, true)))
      page.append(own)
      return { type: "Drawn", svg: page }
    })

  const fetched = async (url: URL): Promise<Response> => {
    const response = await fetch(url)
    if (!response.ok) throw new Error(`${url.pathname}: ${response.status} ${response.statusText}`)
    return response
  }

  // The compiler, loaded and fed its fonts and source once; the answer compiles the source with `data` and draws its pages.
  // The source's file name is its path for the compiler, so its words name the file the application serves.
  const prepare = async (assets: Assets): Promise<(data: unknown) => Document> => {
    const main = assets.source.pathname.slice(assets.source.pathname.lastIndexOf("/"))
    const [compilers, source, fonts] = await Promise.all([
      import(assets.compiler.script.href) as Promise<CompilerModule>,
      fetched(assets.source).then(r => r.text()),
      Promise.all(assets.fonts.map(url => fetched(url).then(r => r.arrayBuffer()))),
    ])
    await compilers.default({ module_or_path: assets.compiler.wasm })
    const typesetter = new compilers.Typesetter()
    for (const font of fonts) typesetter.add_font(new Uint8Array(font))
    typesetter.set_file(main, source)
    return data => {
      const start = performance.now()
      if (data !== undefined) typesetter.set_file(DATA, JSON.stringify(data))
      let svgs: string[]
      try {
        svgs = typesetter.compile(main)
      } catch (e: unknown) {
        return refused(String(e))
      }
      const pages = cut(svgs)
      measure("typeset:compile", start, { pages: pages.length })
      return { pages, metadata: label => JSON.parse(typesetter.metadata(label)) }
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
