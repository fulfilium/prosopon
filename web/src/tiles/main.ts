// Six applications on one desktop: that of `crates/prosopon-tiles` in the host of `prosopon/tiles.ts`, each page a
// program of that crate, and so is the bar. The address is kept in the URL's fragment, so a reload of this static page
// opens the same desktop. It reaches the framework alone.

import leaving from "../prosopon/leaving"
import names from "../prosopon/names"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import tiles from "../prosopon/tiles"
import toast from "../prosopon/toast"
import init, { BarPage, CalendarPage, Desk, InboxPage, MailPage, SecretaryPage, SettingsPage, TodosPage, running_kept } from "./tiles.js"
import type { Does, Leaf } from "./tiles.js"

await init({ module_or_path: new URL("./tiles_bg.wasm", import.meta.url) })

const view = document.getElementById("view")
const layers = document.getElementById("layers")
const bar = document.getElementById("bar")
if (view === null || layers === null || bar === null) throw new Error("the page has no #view, #layers or #bar")

// Every link is a fragment, and so is the address of a desktop.
const address = (hash: string): string => decodeURIComponent(hash.slice(1)) || "/"
const url = (address: string): string => `#${encodeURIComponent(address)}`

// `open(page, e)` for each link followed in `on`.
const links = (on: HTMLElement, open: (page: string, e: Event) => void): void =>
  on.addEventListener("click", e => {
    const a = e.target instanceof Element ? e.target.closest<HTMLAnchorElement>("a[href]") : null
    if (a !== null && !e.defaultPrevented) open(address(a.hash), e)
  })

const text = (tag: string, words: string): HTMLElement => Object.assign(document.createElement(tag), { textContent: words })

// One notice box for the page, drawn outside the tiles: a notice that answers an act in a note stands in that note's tile.
const box = Object.assign(document.createElement("div"), { className: names.of("toast"), hidden: true })
box.dataset["foot"] = "notice"
document.body.append(box)
const notices = toast.host({ box: () => box, now: () => performance.now(), changed: () => {} })
window.addEventListener("online", () => notices.aside("Back online."))

// What a talk's page stands at its foot: the line for writes kept on this device and the handle that opens a composer.
// The bar is the window's, in `index.html`.
const foot = (root: HTMLElement): (() => void) => {
  const handle = text("button", "Write a comment")
  handle.className = "handle"
  handle.dataset["foot"] = "dock"
  const line = document.createElement("div")
  line.className = names.of("pinned")
  line.dataset["foot"] = "line"
  line.append(text("p", "Offline. Writes are kept on this device."))
  // Each takes back a notice of the note, whose Undo would open a composer for a talk that is gone.
  const withdraws: (() => void)[] = []
  let sheet: HTMLElement | null = null
  const close = (): void => {
    if (sheet !== null) leaving.leave(sheet)
    sheet = null
  }
  const open = (draft: string): void => {
    close()
    sheet = composer(draft, close, words => {
      // A refusal leaves the sheet and its words as they are.
      if (words.trim() === "") return void withdraws.push(notices.act("Refused: the comment is empty.", undefined, handle))
      close()
      // Undo takes the comment back into the composer.
      withdraws.push(notices.act("Comment kept on this device.", { label: "Undo", onClick: () => open(words), lasts: 60_000 }, handle))
    })
    layers.append(sheet)
  }
  handle.addEventListener("click", () => open(""))
  root.append(handle, line)
  return () => {
    withdraws.forEach(withdraw => withdraw())
    ;[handle, line, sheet].forEach(e => e?.remove())
  }
}

const composer = (draft: string, close: () => void, send: (words: string) => void): HTMLElement => {
  const layer = document.createElement("div")
  layer.className = names.of("sheet-layer")
  const scrim = Object.assign(document.createElement("div"), { className: names.of("scrim") })
  scrim.addEventListener("click", close)
  const sheet = Object.assign(document.createElement("div"), { className: names.of("sheet"), role: "dialog", ariaLabel: "A comment" })
  sheet.dataset["foot"] = "sheet"
  const body = Object.assign(document.createElement("div"), { className: "composer" })
  const words = Object.assign(document.createElement("textarea"), { ariaLabel: "Comment", value: draft })
  const post = text("button", "Post")
  post.addEventListener("click", () => send(words.value))
  const cancel = text("button", "Cancel")
  cancel.addEventListener("click", close)
  body.append(words, post, cancel)
  sheet.append(body)
  layer.append(scrim, sheet)
  return layer
}

// The desktop is kept on this device with what its pages say, so a reload has both.
const KEPT = "prosopon-tiles"
const desk = new Desk(localStorage.getItem(KEPT) ?? undefined)
// The windows were drawn again, or a page's words changed: each page and the bar read what is around them again.
const heard = new Set<() => void>()
const hear = (moved: () => void): (() => void) => (heard.add(moved), () => heard.delete(moved))
const changed = (): void => {
  localStorage.setItem(KEPT, desk.kept())
  heard.forEach(moved => moved())
}

// A press on a button of a page or of the bar, which the desk performs.
const post = async (path: string, body: unknown): Promise<ReturnType<typeof effects.done>> => {
  if (path === "/story") desk.wished(JSON.stringify(body))
  else {
    const does = body as Does
    if (does.type === "Done") desk.done(does.todo)
    else await host.step(() => JSON.parse(desk.take_out()))
  }
  changed()
  return effects.done(null)
}

// The program of each application's pages, and what it is told of what is around it.
const beside = (): unknown => JSON.parse(desk.around())
const APPLICATIONS = {
  Todos: { Page: TodosPage, around: (address: string): unknown => JSON.parse(desk.around_todo(address)) },
  Inbox: { Page: InboxPage, around: beside },
  Mail: { Page: MailPage, around: beside },
  Calendar: { Page: CalendarPage, around: beside },
  Secretary: { Page: SecretaryPage, around: beside },
  Settings: { Page: SettingsPage, around: beside },
} as const

// A page is the program of its application, in an element of its own beside what stands at the foot of a talk.
const page = (leaf: Leaf, { box, place }: tiles.Mount<Leaf>) => (root: HTMLElement): tiles.Mounted => {
  const body = document.createElement("div")
  root.append(body)
  const { Page, around } = APPLICATIONS[leaf.type]
  // The page's own address: the desktop's without the application's name.
  const own = place.page().slice(leaf.type.length + 1)
  const mounted = plain.mount({
    page: "tiles",
    root: body,
    make: flags => new Page(flags),
    flags: () => JSON.stringify(own),
    surroundings: { input: () => ({ type: "Context", ...(around(place.page()) as object) }), hear: [place.hear, hear] },
    ports: { post },
    box,
  })
  const standing = place.page().startsWith("/secretary/talk/") ? foot(root) : () => {}
  return {
    destroy: () => {
      standing()
      mounted.destroy()
      body.remove()
    },
  }
}

// A page's code comes with the document, so none can fail to load but one that a scene names here, as if the page had to
// be fetched with the connection gone.
const unreachable = (address: string): boolean => {
  const away: unknown = Reflect.get(globalThis, "unreachable")
  return Array.isArray(away) && away.includes(address)
}

// What stands in the tile of a page that could not be loaded. The link leads to the page itself, which loads it again.
const unloaded = (_: Leaf, address: string): HTMLElement => {
  const said = Object.assign(document.createElement("div"), { className: "unloaded" })
  const again = Object.assign(text("a", "Try again"), { href: url(address) })
  said.append(text("h1", desk.name(address)), text("p", "This page could not be loaded."), again)
  return said
}

const host = tiles.install<Leaf, tiles.Circuit<Leaf>>(view, layers, {
  start: async () => ({
    arrives: (address, before) => desk.arrives(address, before ?? undefined),
    room: ({ w, h }) => desk.room(w, h),
    pressed: press => JSON.parse(desk.pressed(JSON.stringify(press))),
    followed: (from, written) => JSON.parse(desk.followed(from, written)),
    touched: touch => JSON.parse(desk.touched(JSON.stringify(touch))),
    drawing: () => JSON.parse(desk.drawing()),
  }),
  moved: changed,
  kept: running_kept,
  load: (leaf, mount) =>
    unreachable(mount.place.page()) ? Promise.reject(new Error(`${mount.place.page()} is unreachable`)) : page(leaf, mount),
  unloaded,
  name: (_, address) => desk.name(address),
  address: () => address(location.hash),
  url,
  fragment: address,
  words: { names: "Where this is", close: name => `Close ${name}`, line: "Resize the windows" },
})

plain.mount({
  page: "bar",
  root: bar,
  make: flags => new BarPage(flags),
  surroundings: { input: () => ({ type: "Context", ...JSON.parse(desk.beside()) }), hear: [hear] },
  ports: { post },
})
links(bar, (page, e) => {
  if (tiles.elsewhere(e)) return
  e.preventDefault()
  host.open(page)
})

await host.arrive(false)
