// Four applications on one desk: the desk of `crates/prosopon-tiles` in the host of `prosopon/tiles.ts`, each page a
// program of that crate, and so is the bar. The address is kept in the URL's fragment, so a reload of this static page
// opens the same desk. It reaches the framework alone.

import leaving from "../prosopon/leaving"
import names from "../prosopon/names"
import plain from "../prosopon/plain"
import tiles from "../prosopon/tiles"
import toast from "../prosopon/toast"
import type { Drawing } from "../wire/generated/tileshost"
import init, { BarPage, Desk, ReaderPage, TilesSheets, running_kept } from "./tiles.js"
import type { Leaf } from "./tiles.js"

await init({ module_or_path: new URL("./tiles_bg.wasm", import.meta.url) })

const view = document.getElementById("view")
const layers = document.getElementById("layers")
const bar = document.getElementById("bar")
if (view === null || layers === null || bar === null) throw new Error("the page has no #view, #layers or #bar")

// Every link is a fragment. One in a page is to a page, which the desk opens beside it (`requested`); a crumb, a button of
// the bar and "Close" go to a desk, as the browser goes to a fragment.
const address = (hash: string): string => decodeURIComponent(hash.slice(1)) || "/"

// Goes to a desk, for a program: its address is as good as a link's.
const Go = ({ href }: { readonly href: string }): void => void (location.hash = href)

const text = (tag: string, words: string): HTMLElement => Object.assign(document.createElement(tag), { textContent: words })

// One notice box for the page, drawn outside the tiles: a notice that answers an act in a note stands in that note's tile.
const box = Object.assign(document.createElement("div"), { className: names.of("toast"), hidden: true })
box.dataset["foot"] = "notice"
document.body.append(box)
const notices = toast.host({ box: () => box, now: () => performance.now(), changed: () => {} })
window.addEventListener("online", () => notices.aside("Back online."))

// What a note's page stands at its foot: the line for writes kept on this device and the handle that opens a composer.
// The bar is the window's, in `index.html`.
const foot = (root: HTMLElement): (() => void) => {
  const handle = text("button", "Write a comment")
  handle.className = "handle"
  handle.dataset["foot"] = "dock"
  const line = document.createElement("div")
  line.className = names.of("pinned")
  line.dataset["foot"] = "line"
  line.append(text("p", "Offline. Writes are kept on this device."))
  // Each takes back a notice of the note, whose Undo would open a composer for a note that is gone.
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

// The desk is kept on this device, so a reload has the lines and the applications on no pane, which no address says.
const KEPT = "prosopon-tiles"
const desk = new Desk(localStorage.getItem(KEPT) ?? undefined)
const keep = (): void => localStorage.setItem(KEPT, desk.kept())
// The desk was drawn again: the outline is about another page, and the bar has other applications on the screen.
const heard = new Set<() => void>()
const hear = (moved: () => void): (() => void) => (heard.add(moved), () => heard.delete(moved))

// A page is the program of its leaf, in an element of its own beside what stands at the foot of a note.
let made = 0
const page = (leaf: Leaf, { box, place }: tiles.Mount<Leaf>) => (root: HTMLElement): tiles.Mounted => {
  const body = document.createElement("div")
  root.append(body)
  const mounted = plain.mount({
    page: "tiles",
    root: body,
    make: flags => new ReaderPage(flags),
    flags: () => JSON.stringify({ pane: leaf.address, made: ++made }),
    surroundings: { input: () => ({ type: "Context", closes: place.closes(), about: desk.about() ?? null }), hear: [place.hear, hear] },
    handlers: { Go },
    box,
  })
  const standing = leaf.address.startsWith("/note/") ? foot(root) : () => {}
  return {
    destroy: () => {
      standing()
      mounted.destroy()
      body.remove()
    },
  }
}

let host: tiles.Host<Leaf>

// The desk as the host's circuit: a request is answered by the address it comes to, which the host then draws.
const circuit: tiles.Circuit<Leaf> = {
  changed: url => {
    desk.changed(url)
    keep()
  },
  room: ({ w, h }) => desk.room(w, h),
  pull: (before, after, by) => {
    desk.pull(before, after, JSON.stringify(by))
    keep()
  },
  pulling: (before, after, by) => JSON.parse(desk.pulling(before, after, JSON.stringify(by))) as Drawing<Leaf>,
  requested: (from, to) => {
    const next = desk.requested(from ?? undefined, address(to.url))
    if (next === undefined) return
    const url = `#${encodeURIComponent(next)}`
    if (to.type === "Push") history.pushState(null, "", url)
    else history.replaceState(null, "", url)
    void host.go(next, false, false)
  },
  drawing: () => JSON.parse(desk.drawing()) as Drawing<Leaf>,
}

host = tiles.install<Leaf, tiles.Circuit<Leaf>>(view, layers, {
  start: async () => circuit,
  arrived: () => {},
  moved: () => heard.forEach(moved => moved()),
  kept: running_kept,
  load: page,
  crumbs: row =>
    row.crumbs.map(c => {
      const a = Object.assign(text("a", c.leaf.name), { href: c.to })
      if (c.at === "Drawn") a.setAttribute("aria-current", "page")
      return a
    }),
  links: (on, open) =>
    on.addEventListener("click", e => {
      const a = e.target instanceof Element ? e.target.closest("a[href]") : null
      if (a !== null && !e.defaultPrevented) open(a.getAttribute("href") ?? "#", e)
    }),
  tap: 44,
  words: { crumbs: "Pages", divider: "Resize the tiles" },
})

plain.mount({
  page: "bar",
  root: bar,
  make: flags => new BarPage(flags),
  surroundings: { input: () => ({ type: "Context", apps: host.apps() }), hear: [hear] },
  layers: new TilesSheets(),
  handlers: { Go },
})

window.addEventListener("popstate", () => void host.go(address(location.hash), false, true))
await host.go(address(location.hash), false, false)
