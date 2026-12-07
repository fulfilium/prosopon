// The deck's page: the framework's host over the deck's program (`crates/prosopon-slides`) and the four things this page
// gives it. The deck is `deck.typ`, which `typeset` compiles in the page: each slide's block is a page of it, and the
// program's ask for its pages is answered with their count and notes. The program names the keys it listens to, and
// `sources.keys` hears them. It asks the address to hold the slide (`Replace`), which is `history.replaceState`, and is
// told when the address moves (`hashchange`). It reaches the framework alone (`test/framework.test.ts`).

import host from "../prosopon/host"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import typeset from "../prosopon/typeset"
import { VERDICTS } from "../wire/generated/prosopon"
import type { Effect, Input, Sub } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import init, { SlidesPage } from "./slides.js"

// What the host tells the program of the address, and the keys it names (as `KeyboardEvent.key` spells them).
type Context = { readonly hash: string; readonly search: string }
type In = Input<Context, Handle, Handle, Handle>
type Out = Effect<Handle, never>
type Source = Sub<never, string>
type Around = { readonly box: () => Element }

// The typesetter and the fonts the deck names, which the build puts in `typst/` beside the page.
const here = (path: string): URL => new URL(path, import.meta.url)
const deck = typeset.of({
  source: here("./deck.typ"),
  compiler: { script: here("./typst/typst_ts_web_compiler.mjs"), wasm: here("./typst/typst_ts_web_compiler_bg.wasm") },
  renderer: { script: here("./typst/typst_ts_renderer.mjs"), wasm: here("./typst/typst_ts_renderer_bg.wasm") },
  fonts: ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf", "DejaVuSansMono.ttf"].map(font => here(`./typst/${font}`)),
})

// `/pages/<label>`: the deck's pages, with the metadata the source labels so. The deck posts nothing.
const PAGES = /^\/pages\/([\w-]+)$/

const ports: effects.Ports = {
  read: path => {
    const label = PAGES.exec(path)?.[1]
    return label === undefined ? Promise.resolve(plain.refused(path)) : deck.read(label)
  },
  post: path => Promise.resolve(plain.refused(path)),
  toast: plain.toast,
  offered: 5000,
}

// The deck has no rendered HTML, and no tile, register or second page, so an effect that names one is told to the reader.
const nowhere = plain.nowhere<In, Around>

const handlers: host.Handlers<In, Out, Around> = {
  ...effects.performs<Around>(ports),
  Replace: e => history.replaceState(null, "", e.href),
  Rendered: nowhere,
  Again: nowhere,
  Go: nowhere,
  Leave: nowhere,
  Back: nowhere,
  Release: nowhere,
}

// The deck listens to keys alone.
const listen = (slot: Handle, source: Source, send: (input: In) => void): (() => void) =>
  source.type === "Keys" ? sources.keys(source.keys, slot, send) : () => {}

const hashchange = (moved: () => void): (() => void) => {
  addEventListener("hashchange", moved)
  return () => removeEventListener("hashchange", moved)
}

await init({ module_or_path: new URL("./slides_bg.wasm", import.meta.url) })

const root = document.getElementById("root")
if (root === null) throw new Error("the page has no #root")
const box = (): Element => document.scrollingElement ?? document.documentElement

plain.mount<In, Out, Handle, Source, Around>(
  {
    page: "slides",
    flags: () => JSON.stringify({ hash: location.hash, search: location.search }),
    make: flags => new SlidesPage(flags),
    door: deck.door,
    box,
    around: { box },
    verdicts: VERDICTS,
    handlers,
    listen,
    surroundings: { input: () => ({ type: "Context", hash: location.hash, search: location.search }), hear: [hashchange] },
  },
  root,
)
