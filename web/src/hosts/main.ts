// The browser hosts of `web/src/prosopon` on a page of their own: a sheet and a page of details over the page, rows whose
// mark settles, a list that closes up under a finger, and a notice that offers to undo. The page is drawn here, by hand,
// to show what the hosts do; an application draws the same markup from Rust, and its wasm names its own layers.

import device from "../prosopon/device"
import writes from "../prosopon/writes"
import floor from "../prosopon/floor"
import layers from "../prosopon/layers"
import leaving from "../prosopon/leaving"
import names from "../prosopon/names"
import settled from "../prosopon/settled"
import still from "../prosopon/still"
import toast from "../prosopon/toast"
import tokens from "../prosopon/tokens"
import init, { Settling, Stacking } from "./hosts.js"

// What a device keeps draws nothing, so its scenes call it.
Object.assign(window, { device, writes })

await init({ module_or_path: new URL("./hosts_bg.wasm", import.meta.url) })

const root = document.getElementById("root")
const layered = document.getElementById("layers")
const box = document.querySelector<HTMLElement>(names.at(".toast"))
if (root === null || layered === null || box === null) throw new Error("the page lacks #root, #layers or .toast")

const el = <K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}, ...kids: (Node | string)[]): HTMLElementTagNameMap[K] => {
  const made = Object.assign(document.createElement(tag), props)
  made.append(...kids)
  return made
}

type Row = { readonly id: number; readonly title: string; share: number }
let next = 4
const rows: Row[] = [
  { id: 1, title: "Water the ferns", share: 0 },
  { id: 2, title: "Reply to Ada", share: 0 },
  { id: 3, title: "Book the Europe/London call", share: 0 },
]

const notices = toast.host({
  box: () => box,
  now: () => performance.now(),
  changed: () => undefined,
})

const pie: settled.Mark = { kind: "pie", paint: (mark, share) => (mark as HTMLElement).style.setProperty("--share", String(share)) }
const motion: settled.Motion = { type: "Settles", make: () => new Settling() }

const list = el("ul", { className: "rows" })
const note = el("input", { type: "text", placeholder: "A note" })
note.dataset["field"] = "note"

const rowNode = (row: Row): HTMLLIElement => {
  const mark = el("span", { className: "mark" })
  mark.dataset["row"] = String(row.id)
  settled.watch(mark, row.share, pie)
  pie.paint(mark, row.share)
  const done = el("button", { type: "button", className: "act", textContent: row.share === 1 ? "Reopen" : "Done" })
  done.dataset["intent"] = "toggle"
  const gone = el("button", { type: "button", className: "act", textContent: "Remove" })
  gone.dataset["intent"] = "remove"
  const li = el("li", {}, el("p", { className: "title", textContent: row.title }), mark, el("span", {}, done, gone))
  li.dataset["row"] = String(row.id)
  return li
}

// A row that stays is the same element, so what moved in the list is told from what came.
const nodes = new Map<number, HTMLLIElement>()
let last: still.Look | null = null
const look = (): void => {
  const now = still.look(document.documentElement, root, null, () => 0)
  still.noted(last, now)
  last = now
}
const draw = (): void => {
  // Before the first drawing there is nothing to compare: a look at the half-made page would take the rows for new.
  if (last !== null) look()
  for (const row of rows) if (!nodes.has(row.id)) nodes.set(row.id, rowNode(row))
  list.replaceChildren(...rows.flatMap(row => nodes.get(row.id) ?? []))
  look()
}

const setShare = (row: Row, share: number): void => {
  row.share = share
  const li = list.querySelector<HTMLElement>(`li[data-row="${row.id}"]`)
  const mark = li?.querySelector(".mark")
  if (li === null || li === undefined || mark === null || mark === undefined) return
  settled.retarget(mark, share, "pie", motion)
  const button = li.querySelector<HTMLElement>('[data-intent="toggle"]')
  if (button !== null) button.textContent = share === 1 ? "Reopen" : "Done"
}

const rowOf = (target: Element): Row | undefined => {
  const id = target.closest<HTMLElement>("li[data-row]")?.dataset["row"]
  return rows.find(r => String(r.id) === id)
}

list.addEventListener("click", event => {
  const control = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-intent]") : null
  const row = control === null ? undefined : rowOf(control)
  if (control === null || row === undefined) return
  if (control.dataset["intent"] === "toggle") {
    const was = row.share
    setShare(row, was === 1 ? 0 : 1)
    notices.act(was === 1 ? `Reopened “${row.title}”` : `Finished “${row.title}”`, { label: "Undo", lasts: tokens.ms("--m-toast"), onClick: () => setShare(row, was) })
  } else {
    const at = rows.indexOf(row)
    rows.splice(at, 1)
    draw()
    notices.act(`Removed “${row.title}”`, {
      label: "Undo",
      lasts: tokens.ms("--m-toast"),
      onClick: () => (rows.splice(at, 0, row), draw()),
    })
  }
})

const sheet = (): HTMLElement => {
  const close = el("button", { type: "button", textContent: "Close", ariaExpanded: "true" })
  close.dataset["dismisses"] = "sheet"
  const text = el("input", { type: "text", placeholder: "New row" })
  const add = el("button", { type: "button", textContent: "Add row" })
  add.addEventListener("click", () => {
    const title = text.value.trim()
    if (title === "") return
    rows.push({ id: next++, title, share: 0 })
    draw()
    notices.act(`Added “${title}”`)
    close.click()
  })
  const panel = el("div", { className: names.of("sheet"), role: "dialog" }, el("div", { className: names.of("grabber") }), el("div", { className: "sheet-body" }, el("strong", { textContent: "Add a row" }), text, add, close))
  panel.dataset["foot"] = "sheet"
  const layer = el(
    "div",
    { className: names.of("sheet-layer") },
    el("div", { className: names.of("scrim") }),
    panel,
  )
  layer.dataset["layer"] = "sheet"
  layer.dataset["opener"] = "note"
  return layer
}

const detail = (): HTMLElement => {
  const back = el("button", { type: "button", textContent: "Back" })
  back.dataset["dismisses"] = "detail"
  const layer = el("section", { className: "detail", role: "dialog" }, back, el("h1", { textContent: "Details" }), el("p", { textContent: "A page over the page. Back, or Escape, shuts it." }))
  layer.dataset["layer"] = "detail"
  return layer
}

const open = (name: string, make: () => HTMLElement): void => {
  if (layered.querySelector(`[data-layer="${name}"]`) === null) layered.append(make())
}
const shut = (name: string): void => {
  const layer = layered.querySelector<HTMLElement>(`[data-layer="${name}"]`)
  if (layer !== null) leaving.leave(layer)
}

const addNote = el("button", { type: "button", textContent: "Add a row" })
addNote.addEventListener("click", () => (note.focus(), open("sheet", sheet)))
const showDetails = el("button", { type: "button", textContent: "Details" })
showDetails.addEventListener("click", () => open("detail", detail))

// What the person put in the field stays through a redraw of the list: the field is not part of it.
root.append(el("h1", { textContent: "Hosts" }), el("div", { className: "bar" }, note, addNote, showDetails), list)
draw()

layers.install(new Stacking(), { claims: () => false })
floor.watch()

// A layer's own close button is its dismiss control; this removes the layer from the page once it is pressed.
document.addEventListener("click", event => {
  const control = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-dismisses]") : null
  if (control?.dataset["dismisses"] !== undefined) shut(control.dataset["dismisses"])
})
