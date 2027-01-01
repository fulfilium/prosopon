// The example application's page: the framework's host (`prosopon/host.ts`) over the example's program
// (`crates/prosopon-example`) and the ports this page gives it. It reaches the framework alone (`test/framework.test.ts`).
//
// The program asks `/typeset/<count>` for its count as a block. No Typst compiler runs in this page, so the port answers
// with the count and its square as plain words in the answer's `html` field, which holds no markup, and the door places
// them as text. An application that typesets answers there with the compiler's HTML.

import canvas from "../prosopon/canvas"
import device from "../prosopon/device"
import effects from "../prosopon/effects"
import painter from "../prosopon/painter"
import line from "../prosopon/line"
import plain from "../prosopon/plain"
import awaited from "../prosopon/awaited"
import seed from "../prosopon/seed"
import sources from "../prosopon/sources"
import thread from "../prosopon/thread"
import type { Given } from "../wire/generated/prosopon"
import type { Answer, Fetching, Source } from "../wire/generated/viewtree"
import init, { AboutPage, AnswersPage, DeskOffice, DeskPage, DialPage, ExampleOffice, ExamplePage, FilmsPage, LinesPage, TalkPage, TallyPage, dial } from "./example.js"
import { dictated, type Written } from "./dictated"
import { KEPT, OFFICE, PERSON, carry, flags } from "./pair"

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

// The posts of the Talk page and of the Answers page. `?answer=held` answers none until the scene does, through `window.posts`, which holds them in
// the order they came; any other page answers each after 300 ms, as a box would.
export type Post = { readonly body: unknown; readonly answer: (how: "done" | "refused" | "unreached") => void }
const posts: Post[] = []
Object.assign(window, { posts })
const post = (path: string, body: unknown): Promise<Answer> =>
  new Promise(answered => {
    const answer: Post["answer"] = how =>
      answered(how === "done" ? effects.done(null) : how === "refused" ? plain.refused(path) : { type: "Unreached" })
    if (answering === "held") posts.push({ body, answer })
    else setTimeout(answer, 300, "done")
  })

const blocks = awaited.kept()

// A block shows its words as text, never as markup.
const words = (text: string): HTMLElement => Object.assign(document.createElement("div"), { className: "block", textContent: text })

const door: painter.Door = {
  plain: words,
  held: key => blocks.held(key).then(content => (content === null ? null : fallback => words(content === "" ? fallback : content))),
  // The films of the Films page and the picture of the Answers page, which stand beside this script.
  owns: path => /^[a-z]+\.(mp4|svg)$/.test(path),
}

await init({ module_or_path: new URL("./example_bg.wasm", import.meta.url) })

// The store of record is the wasm's own `ExampleOffice`, served at `OFFICE` as a server would be. `?answer=stuck` is an
// office that never answers, `?answer=offline` one that cannot be reached, and `?answer=drops` one that answers once and
// then cannot be reached, which the scenes photograph. `?answer=gone` answers each path once and then cannot be reached
// at that path, so a page of reads that polls is behind after its first poll, and `?answer=closed` answers the paths of
// a page of reads with a 403 and its words, which is how the page shows the server's own refusal; `?answer=held-closed`
// does so for one of them alone, the number of things held.
const office = new ExampleOffice(seed.drawn(), PERSON)
const reach = globalThis.fetch.bind(globalThis)
let answered = false
const answeredPaths = new Set<string>()
const CLOSED = "The office is closed to readers today."
const HELD_CLOSED = "The count of things held is closed to readers today."

// The desk of the Desk page, served at `DESK` in the same way. The scenes change what it asks for through `window.desk`.
const DESK = "/desk"
const desk = new DeskOffice(seed.drawn())
desk.asks("Rent for May", 1200, Date.now())
desk.asks("Tea for the office", 40, Date.now())
Object.assign(window, { desk, office })
// The key of the device that posts to the desk, which a server would know from the session.
let phone = ""
const atDesk = (body: string): Response => {
  const { status, body: words } = desk.send(phone, body)
  return new Response(words, { status })
}

globalThis.fetch = (input, init) => {
  if (typeof input !== "string" || (input !== DESK && input !== OFFICE && !input.startsWith(`${OFFICE}/`))) return reach(input, init)
  if (answering === "offline" || (answering === "drops" && answered)) return Promise.reject(new TypeError("offline"))
  if (answering === "gone" && answeredPaths.has(input)) return Promise.reject(new TypeError("offline"))
  answeredPaths.add(input)
  if (answering === "closed" && input.startsWith(`${OFFICE}/`)) return Promise.resolve(new Response(CLOSED, { status: 403 }))
  if (answering === "held-closed" && input === `${OFFICE}/held`) return Promise.resolve(new Response(HELD_CLOSED, { status: 403 }))
  answered = true
  if (answering === "stuck") return new Promise<Response>((_, fail) => init?.signal?.addEventListener("abort", () => fail(new DOMException("aborted", "AbortError"))))
  if (input === DESK) return Promise.resolve(atDesk(String(init?.body)))
  return Promise.resolve(new Response(input === OFFICE ? office.send(String(init?.body)) : office.get(input)))
}

// The Dial page's pictures, given the time and the colours of the look. The one at rest reads no time, so it stands.
const dialAt = (seconds: number, { props, wide, high, ink }: canvas.Seen): Uint32Array => dial(props, seconds, wide, high, ink("--note"), ink("--act"))
const drawn: canvas.Picture = seen => dialAt(seen.now / 1000, seen)
// Where its hand stands is no prop, so it is a cell, which the scenes set through `window.hand`.
const hand = canvas.cell(0)
Object.assign(window, { hand })
const resting: canvas.Picture = seen => dialAt(seen.read(hand), seen)

const asked = new URLSearchParams(location.search).get("page")
const page = asked === "about" || asked === "lines" || asked === "dial" || asked === "films" || asked === "talk" || asked === "answers" ? asked : "example"
// What a page keeps on this device for a person is in a store of its own.
const kept = await device.open(asked === "tally" ? KEPT : `example-${asked === "desk" ? asked : page}-${PERSON}`)

// The pages, by the name `?page=` gives. The About page only reads what the office answers, and its chrome is told the person's
// time zone. The Lines page keeps its place in the address. The Dial page shows one picture three times: for show, as
// a clock, which is a reading, and at rest. The Films page keeps its place in the address too.
const PAGES = {
  example: { make: (flags: string) => new ExamplePage(flags), flags: () => JSON.stringify({ run: seed.drawn(), actor: PERSON, epoch: Date.now(), store: JSON.parse(office.frame()), device: kept.held, holder: "Office" }) },
  about: { make: (flags: string) => new AboutPage(flags), flags: () => JSON.stringify(-new Date().getTimezoneOffset()) },
  lines: { make: (flags: string) => new LinesPage(flags), flags: () => JSON.stringify({ hash: location.hash }), address: sources.address },
  dial: {
    make: (flags: string) => new DialPage(flags),
    parts: canvas.parts({ dial: drawn, clock: { reading: drawn }, rest: resting }),
  },
  films: { make: (flags: string) => new FilmsPage(flags), flags: () => JSON.stringify({ hash: location.hash }), address: sources.address },
  talk: { make: (flags: string) => new TalkPage(flags), flags: () => JSON.stringify({ now: Date.now() }) },
  answers: { make: (flags: string) => new AnswersPage(flags), flags: () => JSON.stringify({ now: Date.now() }) },
}

// A host that shows pages beside each other takes this one out of the document and puts it back: it marks the root
// `data-aside` while the page still stands, and says with `aside` that this may have moved. `?box=own` has `#root` scroll
// itself, as a tile beside others does.
const root = document.getElementById("root")
const own = new URLSearchParams(location.search).get("box") === "own" ? root : null
own?.classList.add("own")


// The Desk page alone has two holders: the device keeps and signs each answer, and the desk judges it. The desk knows this
// device's key, except with `?answer=unknown`.
async function atTheDesk(): Promise<void> {
  const signer = await kept.signer()
  if (signer.type === "Cannot") return plain.instead(signer.words)
  phone = signer.key
  if (answering !== "unknown") desk.admits(phone)
  plain.mount<sources.Stored | sources.Undone, Source<readonly Given[]>>({
    page: "desk",
    make: flags => new DeskPage(flags),
    flags: () => JSON.stringify({ machine: "Phone", key: signer.key, run: seed.drawn(), now: Date.now(), device: kept.held }),
    listen: sources.page(DESK, line.signed(kept, signer), plain.toast),
    device: kept,
  })
}

const writing = dictated(answering === "held")

const others = (): void => {
  const written = sources.page(OFFICE, line.kept(kept), plain.toast)
  plain.mount<sources.Stored | sources.Undone, Source<readonly line.Said[]> | Fetching | Written>({
    page,
    ...(own === null ? {} : { box: () => own }),
    standing: { shown: () => (root?.dataset["aside"] === undefined ? "Drawn" : "Hidden"), hear: moved => (addEventListener("aside", moved), () => removeEventListener("aside", moved)) },
    ...PAGES[page],
    door,
    // The page asks no write of the host: the runtime sends the tasks itself.
    ports: { read: answer, post },
    device: kept,
    handlers: { Rendered: e => blocks.join(e.pairs) },
    listen: (slot, source, send, at) => (source.type === "Stream" ? writing(slot, send) : source.type === "Undo" || source.type === "Waits" || "holder" in source ? written(slot, source, send, at) : sources.fetching(source, slot, send)),
  })
}

// The count of the tasks that were added stands over the page of tasks. Each is a program of its own, and one worker holds
// the store of both. The scenes end it through `window.worker`.
const besideATally = (): void => {
  const office = crypto.randomUUID()
  carry(office)
  const store = thread.over<readonly line.Said[]>(() => {
    const worker = new Worker(new URL(`./worker.js?office=${office}`, import.meta.url), { type: "module" })
    Object.assign(window, { worker })
    return worker
  })
  const written = (): ReturnType<typeof sources.holders<readonly line.Said[]>> => {
    const own = line.kept(kept)
    return sources.holders(holder => (holder === "Device" ? own : store), plain.toast)
  }
  const above = document.createElement("div")
  root?.before(above)
  plain.mount<sources.Stored | sources.Undone, Source<readonly line.Said[]>>({
    page: "tally",
    root: above,
    make: flags => new TallyPage(flags),
    flags: () => flags(kept.held),
    listen: written(),
    device: kept,
  })
  const list = written()
  plain.mount<sources.Stored | sources.Undone, Source<readonly line.Said[]> | Fetching>({
    page: "example",
    make: flags => new ExamplePage(flags),
    flags: () => flags(kept.held),
    door,
    ports: { read: answer },
    device: kept,
    handlers: { Rendered: e => blocks.join(e.pairs) },
    listen: (slot, source, send, at) => (source.type === "Undo" || source.type === "Waits" || "holder" in source ? list(slot, source, send, at) : sources.fetching(source, slot, send)),
  })
}

if (asked === "desk") await atTheDesk()
else if (asked === "tally") besideATally()
else others()
