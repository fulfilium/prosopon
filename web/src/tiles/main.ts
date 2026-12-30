// Tiles alone on a page: the desk of `crates/prosopon-tiles` in the host of `prosopon/tiles.ts`. The address is kept in the
// URL's fragment, so a reload of this static page opens the same tiles. It reaches the framework alone.

import floor from "../prosopon/floor"
import leaving from "../prosopon/leaving"
import names from "../prosopon/names"
import tiles from "../prosopon/tiles"
import toast from "../prosopon/toast"
import type { Drawing } from "../wire/generated/tileshost"
import init, { Desk, running_kept } from "./tiles.js"

await init({ module_or_path: new URL("./tiles_bg.wasm", import.meta.url) })

const view = document.getElementById("view")
const layers = document.getElementById("layers")
if (view === null || layers === null) throw new Error("the page has no #view or #layers")

const NOTES = ["Ada's first note", "Ada's second note", "Ada's third note"] as const

const addressNow = (): string => decodeURIComponent(location.hash.slice(1)) || "/"
// A link to the tiles of an address, which the crumbs and the release of the pinned page are; a page's link is to a page,
// which the desk opens beside the page it is followed in.
const fragment = (address: string): string => `#${encodeURIComponent(address)}`
const treeOf = (href: string): string | null => (href.startsWith("#") ? decodeURIComponent(href.slice(1)) : null)

// What a crumb says of its leaf.
const titled = (leaf: string): string => (leaf === "/" ? "Notes" : leaf === "/outline" ? "Outline" : `Note ${leaf.slice("/note/".length)}`)

const text = (tag: string, words: string): HTMLElement => Object.assign(document.createElement(tag), { textContent: words })
const link = (href: string, words: string): HTMLElement => Object.assign(text("a", words), { href })

// One notice box for the page, drawn outside the tiles: a notice that answers an act in a note stands in that note's tile.
const box = Object.assign(document.createElement("div"), { className: names.of("toast"), hidden: true })
box.dataset["foot"] = "notice"
document.body.append(box)
const notices = toast.host({ box: () => box, now: () => performance.now(), changed: () => {} })
window.addEventListener("online", () => notices.aside("Back online."))

// What a note's page stands at its foot: the line for writes kept on this device and the handle that opens a composer.
// The tab bar is the window's, in `index.html`.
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

// A page, by its leaf: the list, a note, or the outline that stays beside whichever note is open.
const page = (leaf: string, place: tiles.Place): ((root: HTMLElement) => tiles.Mounted) => root => {
  const body = document.createElement("div")
  body.className = "page"
  const note = /^\/note\/(\d+)$/.exec(leaf)?.[1]
  if (leaf === "/") {
    const list = document.createElement("ul")
    NOTES.forEach((title, i) => {
      const item = document.createElement("li")
      item.append(link(`/note/${i + 1}`, title))
      list.append(item)
    })
    body.append(text("h1", "Notes"), list, link("/outline", "Pin the outline"))
  } else if (note !== undefined) {
    const area = document.createElement("textarea")
    area.setAttribute("aria-label", "Ada's scratch")
    body.append(text("h1", NOTES[Number(note) - 1] ?? "A note"), area)
    for (let i = 1; i <= 40; i++) body.append(text("p", `Paragraph ${i} of note ${note}: Ada writes a line about the example.test project.`))
  } else {
    const close = text("button", "Close the outline")
    close.addEventListener("click", () => place.release())
    const list = document.createElement("ul")
    NOTES.forEach((title, i) => {
      const item = document.createElement("li")
      item.append(link(`/note/${i + 1}`, title))
      list.append(item)
    })
    body.append(text("h1", "Outline"), list, close)
  }
  root.append(body)
  const standing = note === undefined ? () => {} : foot(root)
  return {
    destroy: () => {
      standing()
      body.remove()
    },
  }
}

let host: tiles.Host<string>

// The desk as the host's circuit: a request is answered by the address it comes to, which the host then draws.
const circuit = (desk: Desk): tiles.Circuit<string> => ({
  changed: url => desk.changed(url),
  room: ({ w, h }) => desk.room(w, h),
  pull: (before, after, by) => desk.pull(before, after, JSON.stringify(by)),
  pulling: (before, after, by) => JSON.parse(desk.pulling(before, after, JSON.stringify(by))) as Drawing<string>,
  requested: (from, to) => {
    const address = treeOf(to.url) ?? desk.requested(from ?? undefined, to.url)
    if (to.type === "Push") history.pushState(null, "", fragment(address))
    else history.replaceState(null, "", fragment(address))
    void host.go(address, false, false)
  },
  drawing: () => JSON.parse(desk.drawing()) as Drawing<string>,
})

host = tiles.install<string, tiles.Circuit<string>>(view, layers, {
  start: async () => circuit(new Desk()),
  arrived: () => {},
  moved: () => {},
  release: () => {
    const pinned = host.pinned()
    if (pinned?.type === "Drawn") host.request({ type: "Push", url: fragment(pinned.without) })
  },
  kept: running_kept,
  load: (leaf, mount) => page(leaf, mount.place),
  crumbs: row =>
    row.crumbs.map(c => {
      const a = link(fragment(c.to), titled(c.leaf))
      if (c.at === "Drawn") a.setAttribute("aria-current", "page")
      return a
    }),
  links: (on, open) =>
    on.addEventListener("click", e => {
      const a = e.target instanceof Element ? e.target.closest("a[href]") : null
      if (a !== null && !e.defaultPrevented) open(a.getAttribute("href") ?? "/", e)
    }),
  tap: 44,
  words: { crumbs: "Pages", divider: "Resize the tiles" },
})

floor.watch()
window.addEventListener("popstate", () => void host.go(addressNow(), false, true))
await host.go(addressNow(), false, false)
