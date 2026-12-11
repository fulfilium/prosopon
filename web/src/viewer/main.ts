// The viewer's page: the framework's host over the viewer's program (`crates/prosopon-viewer`) and the ports this page gives
// it. The program names the store's files by URL and the page fetches them, with no credentials and no referrer, from the
// store's own host and nowhere else; it never reads them. The program hands the rows of the list to `/typeset/list`, which
// compiles `list.typ` in the page with the rows as its data (`typeset.ts`), and the block of the list shows the page.
// It reaches the framework alone (`test/framework.test.ts`).

import host from "../prosopon/host"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import typeset from "../prosopon/typeset"
import { VERDICTS } from "../wire/generated/prosopon"
import type { Effect, Input } from "../wire/generated/prosopon"
import type { Answer, Handle } from "../wire/generated/viewtree"
import init, { ViewerPage } from "./viewer.js"

// The program's context holds nothing (`prosopon::Nothing`); `object` stands for it, as the generated `Nothing` admits no `type` tag.
type In = Input<object, Handle, Handle, Handle>
type Out = Effect<Handle, never>
type Around = { readonly box: () => Element }

// The typesetter and the fonts the list names, which the build puts in `typst/` beside the page.
const here = (path: string): URL => new URL(path, import.meta.url)
const list = typeset.of({
  source: here("./list.typ"),
  compiler: { script: here("./typst/typst_ts_web_compiler.mjs"), wasm: here("./typst/typst_ts_web_compiler_bg.wasm") },
  renderer: { script: here("./typst/typst_ts_renderer.mjs"), wasm: here("./typst/typst_ts_renderer_bg.wasm") },
  fonts: ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf", "DejaVuSansMono.ttf"].map(font => here(`./typst/${font}`)),
})

const NO_ANSWER = 0

// A file of the store, as the bytes the host sent.
const stored = (url: string): Promise<Answer> =>
  fetch(url, { credentials: "omit", referrerPolicy: "no-referrer", redirect: "follow", mode: "cors" }).then(
    async (r): Promise<Answer> => (r.ok ? { type: "Done", body: new Uint8Array(await r.arrayBuffer()) } : { type: "Refused", status: r.status, words: `${url}: HTTP ${r.status}` }),
    (e: unknown): Answer => ({ type: "Refused", status: NO_ANSWER, words: `${url}: ${e instanceof Error ? e.message : String(e)}` }),
  )

const ports: effects.Ports = {
  read: stored,
  // `/typeset/list`, with the rows.
  post: (path, rows) => (path === "/typeset/list" ? list.read("rows", rows) : Promise.resolve(plain.refused(path))),
  toast: plain.toast,
  offered: 5000,
}

// The viewer has no rendered HTML, address, tile or second page, so an effect that names one is told to the reader.
const nowhere = plain.nowhere<In, Around>

const handlers: host.Handlers<In, Out, Around> = {
  ...effects.performs<Around>(ports),
  Rendered: nowhere,
  Again: nowhere,
  Go: nowhere,
  Leave: nowhere,
  Replace: nowhere,
  Back: nowhere,
  Release: nowhere,
}

await init({ module_or_path: new URL("./viewer_bg.wasm", import.meta.url) })

const root = document.getElementById("root")
if (root === null) throw new Error("the page has no #root")
const box = (): Element => document.scrollingElement ?? document.documentElement

// The library has no clock: the page says what instant to read at, as an ISO instant with no zone, which reads as UTC.
const now = (): string => new Date().toISOString().slice(0, 19)

plain.mount<In, Out, Handle, never, Around>(
  {
    page: "viewer",
    flags: () => JSON.stringify({ hash: location.hash, now: now() }),
    make: flags => new ViewerPage(flags),
    door: list.door,
    box,
    around: { box },
    verdicts: VERDICTS,
    handlers,
    listen: () => () => {},
    surroundings: { input: () => ({ type: "Context" }), hear: [] },
  },
  root,
)
