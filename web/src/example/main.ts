// The example application's page: the framework's host (`prosopon/host.ts`) over the example's program
// (`crates/prosopon-example`) and the ports this page gives it. It reaches the framework alone (`test/framework.test.ts`).
//
// The program asks `/typeset/<count>` for its count as a block. No Typst compiler runs in this page, so the port answers
// with the count and its square as plain words in the answer's `html` field, which holds no markup, and the door places
// them as text. An application that typesets answers there with the compiler's HTML.

import host from "../prosopon/host"
import effects from "../prosopon/effects"
import painter from "../prosopon/painter"
import plain from "../prosopon/plain"
import awaited from "../prosopon/awaited"
import { VERDICTS } from "../wire/generated/prosopon"
import type { Effect, Input } from "../wire/generated/prosopon"
import type { Answer, Handle } from "../wire/generated/viewtree"
import sources from "../prosopon/sources"
import type { Fetching, Syncing } from "../wire/generated/viewtree"
import init, { AboutPage, ExampleOffice, ExamplePage } from "./example.js"

// The program's context holds nothing (`prosopon::Nothing`); `object` stands for it, as the generated `Nothing` admits no `type` tag.
type In = Input<object, Handle, Handle, Handle> | sources.Stored
type Out = Effect<Handle, never>
type Source = Syncing<string> | Fetching
type Around = { readonly box: () => Element }

const TYPESET = /^\/typeset\/(-?\d+)$/

// The words the host answers a block's ask with.
const typeset = (path: string): Answer => {
  const count = TYPESET.exec(path)?.[1]
  if (count === undefined) return plain.refused(path)
  const n = BigInt(count)
  return effects.done({ html: `${n} squared is ${n * n}` })
}

// How this page's port answers, which the browser scene reads to photograph a press that waits and one that is refused:
// `?answer=slow` holds each answer of the typeset block for 3 s, `?answer=refused` refuses it, and any other page answers at once.
const answering = new URLSearchParams(location.search).get("answer")
const answer = (path: string): Promise<Answer> =>
  answering === "refused"
    ? Promise.resolve(plain.refused(path))
    : new Promise<void>(resume => setTimeout(resume, answering === "slow" ? 3000 : 0)).then(() => typeset(path))

const ports: effects.Ports = {
  read: answer,
  // The page asks no write of the host: the runtime sends the tasks itself.
  post: path => Promise.resolve(plain.refused(path)),
  toast: plain.toast,
  offered: 5000,
}

const blocks = awaited.kept()

// A block shows its words as text, never as markup.
const words = (text: string): HTMLElement => Object.assign(document.createElement("div"), { className: "block", textContent: text })

const door: painter.Door = {
  plain: words,
  held: key => blocks.held(key).then(content => (content === null ? null : fallback => words(content === "" ? fallback : content))),
  owns: () => false,
}

// This page holds no question to ask again, no address and no tile, so an effect that names one is told to the reader.
const nowhere = plain.nowhere<In, Around>

const handlers: host.Handlers<In, Out, Around> = {
  ...effects.performs<Around>(ports),
  Rendered: e => blocks.join(e.pairs),
  Again: nowhere,
  Go: nowhere,
  Leave: nowhere,
  Replace: nowhere,
  Back: nowhere,
  Release: nowhere,
}

await init({ module_or_path: new URL("./example_bg.wasm", import.meta.url) })

// The store of record is the wasm's own `ExampleOffice`, served at `OFFICE` as a server would be. `?answer=stuck` is an
// office that never answers, `?answer=offline` one that cannot be reached, and `?answer=drops` one that answers once and
// then cannot be reached, which the scenes photograph. `?answer=gone` answers each path once and then cannot be reached
// at that path, so a page of reads that polls is behind after its first poll, and `?answer=closed` answers the paths of
// a page of reads with a 403 and its words, which is how the page shows the server's own refusal; `?answer=held-closed`
// does so for one of them alone, the number of things held.
const OFFICE = "/office"
const office = new ExampleOffice()
const reach = globalThis.fetch.bind(globalThis)
let answered = false
const answeredPaths = new Set<string>()
const CLOSED = "The office is closed to readers today."
const HELD_CLOSED = "The count of things held is closed to readers today."
globalThis.fetch = (input, init) => {
  if (typeof input !== "string" || (input !== OFFICE && !input.startsWith(`${OFFICE}/`))) return reach(input, init)
  if (answering === "offline" || (answering === "drops" && answered)) return Promise.reject(new TypeError("offline"))
  if (answering === "gone" && answeredPaths.has(input)) return Promise.reject(new TypeError("offline"))
  answeredPaths.add(input)
  if (answering === "closed" && input !== OFFICE) return Promise.resolve(new Response(CLOSED, { status: 403 }))
  if (answering === "held-closed" && input === `${OFFICE}/held`) return Promise.resolve(new Response(HELD_CLOSED, { status: 403 }))
  answered = true
  if (answering === "stuck") return new Promise<Response>((_, fail) => init?.signal?.addEventListener("abort", () => fail(new DOMException("aborted", "AbortError"))))
  return Promise.resolve(new Response(input === OFFICE ? office.send(String(init?.body)) : office.get(input)))
}

// `?page=about` is the About page, which only reads what the office answers. Its chrome is told the person's time zone.
const about = new URLSearchParams(location.search).get("page") === "about"

const root = document.getElementById("root")
if (root === null) throw new Error("the page has no #root")
const box = (): Element => document.scrollingElement ?? document.documentElement

plain.mount<In, Out, Handle, Source, Around>(
  {
    page: about ? "about" : "example",
    flags: () => (about ? JSON.stringify(-new Date().getTimezoneOffset()) : JSON.stringify({ actor: "ada", epoch: Date.now(), objects: JSON.parse(office.frame()).objects })),
    make: flags => (about ? new AboutPage(flags) : new ExamplePage(flags)),
    door,
    box,
    around: { box },
    verdicts: VERDICTS,
    handlers,
    listen: (slot, source, send) => (source.type === "Get" ? sources.fetching(source, slot, send) : sources.store(OFFICE, source, slot, send)),
    // The About page is a page of reads: it asks nothing of its surroundings, so it is told none.
    ...(about ? {} : { surroundings: { input: () => ({ type: "Context" as const }), hear: [] } }),
  },
  root,
)
