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
import type { Effect, Input, Sub } from "../wire/generated/prosopon"
import type { Answer, Handle } from "../wire/generated/viewtree"
import office from "./office"
import init, { ExamplePage } from "./example.js"

// The program's context holds nothing (`prosopon::Nothing`); `object` stands for it, as the generated `Nothing` admits no `type` tag.
type In = Input<object, Handle, Handle, Handle>
type Out = Effect<Handle, never>
type Source = Sub<never, never>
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
// `?answer=slow` holds each answer for 3 s, `?answer=refused` refuses it, and any other page answers at once. A send to the
// store has two more: `stuck` and `offline`.
const answering = new URLSearchParams(location.search).get("answer")
const answer = (path: string): Promise<Answer> =>
  answering === "refused"
    ? Promise.resolve(plain.refused(path))
    : new Promise<void>(resume => setTimeout(resume, answering === "slow" ? 3000 : 0)).then(() => typeset(path))

const ports: effects.Ports = {
  read: answer,
  post: (path, body) => {
    if (path !== "/store/send") return Promise.resolve(plain.refused(path))
    // `?answer=stuck` never answers a send, and `?answer=offline` answers that the store cannot be reached.
    if (answering === "stuck") return new Promise<Answer>(() => {})
    if (answering === "offline") return Promise.resolve({ type: "Refused", status: 0, words: "no connection" })
    return office.send(body).then(frame => effects.done(JSON.parse(frame)))
  },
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
// The tasks stream is the page's own box; it is opened, then told its frames (`box.ts`).
const listening = (ask: Handle, send: (input: In) => void): (() => void) => {
  send({ type: "Opened", ask })
  return office.watch((frame, at) => send({ type: "Heard", ask, frame, at }))
}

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

const root = document.getElementById("root")
if (root === null) throw new Error("the page has no #root")
const box = (): Element => document.scrollingElement ?? document.documentElement

plain.mount<In, Out, Handle, Source, Around>(
  {
    page: "example",
    flags: () => "{}",
    make: flags => new ExamplePage(flags),
    door,
    box,
    around: { box },
    verdicts: VERDICTS,
    handlers,
    listen: (slot, source, send) => (source.type === "Stream" ? listening(slot, send) : () => {}),
    surroundings: { input: () => ({ type: "Context" }), hear: [] },
  },
  root,
)
