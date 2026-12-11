// The viewer's page: the framework's host over the viewer's program (`crates/prosopon-viewer`) and the ports this page gives
// it. The program names the store's files by URL and the page fetches them, with no credentials and no referrer, from the
// store's own host and nowhere else; it never reads them. The program hands the rows of the list to `/typeset/list`, which
// compiles `list.typ` in the page with the rows as its data (`typeset.ts`), and the block of the list shows the page.
// A todo's page is nodes of the program's own view; the program hears the address move as its context.
// It reaches the framework alone (`test/framework.test.ts`).

import host from "../prosopon/host"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import typeset from "../prosopon/typeset"
import { VERDICTS } from "../wire/generated/prosopon"
import type { Effect, Input } from "../wire/generated/prosopon"
import type { Answer, Handle } from "../wire/generated/viewtree"
import init, { ViewerPage } from "./viewer.js"

// The program's context is the page's fragment, which it reads again each time the address moves.
type Context = { readonly base: string; readonly hash: string }
type In = Input<Context, Handle, Handle, Handle>
type Out = Effect<Handle, never>
type Around = { readonly box: () => Element }

// The typesetter and the fonts the list names, which the build puts in `typst/` beside the page.
const here = (path: string): URL => new URL(path, import.meta.url)
const list = typeset.of({
  source: here("./list.typ"),
  compiler: { script: here("./typst/typeset.js"), wasm: here("./typst/typeset_bg.wasm") },
  fonts: ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf"].map(font => here(`./typst/${font}`)),
})

const NO_ANSWER = 0

// The most bytes of one body, as the library's old viewer bounds them: an object's print (`.py`) at 1 MiB, a listing at 16 MiB.
const atMost = (url: string): number => (url.endsWith(".py") ? 1 << 20 : 16 << 20)

// A body read as it arrives, so that a host that sends no end, or a false length, costs at most `most` bytes. Undefined where it is longer.
const bounded = async (body: ReadableStream<Uint8Array> | null, most: number): Promise<Uint8Array | undefined> => {
  const chunks: Uint8Array[] = []
  let total = 0
  const reader = body?.getReader()
  for (let chunk = await reader?.read(); chunk !== undefined && !chunk.done; chunk = await reader?.read()) {
    total += chunk.value.length
    if (total > most) return void (await reader?.cancel())
    chunks.push(chunk.value)
  }
  const bytes = new Uint8Array(total)
  chunks.reduce((at, chunk) => (bytes.set(chunk, at), at + chunk.length), 0)
  return bytes
}

// A file of the store, as the bytes the host sent.
const stored = (url: string): Promise<Answer> =>
  fetch(url, { credentials: "omit", referrerPolicy: "no-referrer", redirect: "follow", mode: "cors" }).then(
    async (r): Promise<Answer> => {
      if (!r.ok) return { type: "Refused", status: r.status, words: `${url}: HTTP ${r.status}` }
      const most = atMost(url)
      const body = await bounded(r.body, most)
      return body === undefined ? { type: "Refused", status: r.status, words: `${url}: larger than ${most} bytes, the page's bound` } : { type: "Done", body }
    },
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

// The directory the page is served from, with no query and no fragment: the store a fragment that names none means.
const base = (): string => new URL(".", location.href).href

// The library has no clock: the page says what instant to read at, as an ISO instant with no zone, which reads as UTC.
const now = (): string => new Date().toISOString().slice(0, 19)

plain.mount<In, Out, Handle, never, Around>(
  {
    page: "viewer",
    flags: () => JSON.stringify({ base: base(), hash: location.hash, now: now() }),
    make: flags => new ViewerPage(flags),
    door: list.door,
    box,
    around: { box },
    verdicts: VERDICTS,
    handlers,
    listen: () => () => {},
    surroundings: { input: () => ({ type: "Context", base: base(), hash: location.hash }), hear: [sources.hashchange] },
  },
  root,
)
