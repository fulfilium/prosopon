// Six applications on one desktop: that of `crates/prosopon-tiles` in the host of `prosopon/tiles.ts` (`desktop.ts`), each
// page a program of that crate, and so is the bar. The address is kept in the URL's fragment, so a reload of this static
// page opens the same desktop. It reaches the framework alone.

import names from "../prosopon/names"
import device from "../prosopon/device"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import tiles from "../prosopon/tiles"
import toast from "../prosopon/toast"
import { address, desktop } from "./desktop"
import init, { BarPage, CalendarPage, Desk, InboxPage, MailPage, SecretaryPage, SettingsPage, TodosPage, running_kept } from "./tiles.js"
import type { Does, Leaf } from "./tiles.js"

// What a person typed and did not send is kept on this device as the pages' own facts.
const [kept] = await Promise.all([device.open("prosopon-tiles"), init({ module_or_path: new URL("./tiles_bg.wasm", import.meta.url) })])

const bar = document.getElementById("bar")
if (bar === null) throw new Error("the page has no #bar")

// `open(page, e)` for each link followed in `on`.
const links = (on: HTMLElement, open: (page: string, e: Event) => void): void =>
  on.addEventListener("click", e => {
    const a = e.target instanceof Element ? e.target.closest<HTMLAnchorElement>("a[href]") : null
    if (a !== null && !e.defaultPrevented) open(address(a.hash), e)
  })

// One notice box for the page, drawn outside the tiles: a notice that answers an act in a note stands in that note's tile.
const box = Object.assign(document.createElement("div"), { className: names.of("toast"), hidden: true })
box.dataset["foot"] = "notice"
document.body.append(box)
const notices = toast.host({ box: () => box, now: () => performance.now(), changed: () => {} })
window.addEventListener("online", () => notices.aside("Back online."))

// The desktop is kept on this device with what its pages say, so a reload has both.
const KEPT = "prosopon-tiles"
const desk = new Desk(localStorage.getItem(KEPT) ?? undefined)

// The press on Home's button, and Escape while Home is over the windows.
const home = (): Promise<void> => host.step(() => JSON.parse(desk.pressed(JSON.stringify({ type: "Home" }))))
const over = (): boolean => (JSON.parse(desk.beside()) as { front: string }).front === "Home"
// On a screen wider than high Home is the column, and nothing stands over the windows: Home's entry goes.
const wide = matchMedia("(orientation: landscape)")
const shutWhereBeside = (): void => {
  if (wide.matches && over()) void home()
}

// A press on a button of a page or of the bar, which the desk performs.
const post = async (path: string, body: unknown): Promise<ReturnType<typeof effects.done>> => {
  if (path === "/story") desk.asked(JSON.stringify(body))
  else {
    const does = body as Does
    if (does.type === "Done") desk.done(does.todo)
    else if (does.type === "Home") await home()
    else await host.step(() => JSON.parse(does.type === "Ask" ? desk.ask() : desk.take_out()))
  }
  changed()
  return effects.done(null)
}

// The program of each application's pages, and what it is told of what is around it.
const beside = (): object => JSON.parse(desk.around())
const APPLICATIONS = {
  Todos: { Page: TodosPage, around: (page: string): object => JSON.parse(desk.around_todo(page)) },
  Inbox: { Page: InboxPage, around: beside },
  Mail: { Page: MailPage, around: beside },
  Calendar: { Page: CalendarPage, around: beside },
  Secretary: { Page: SecretaryPage, around: beside },
  Settings: { Page: SettingsPage, around: beside },
} as const

const { host, changed, hear, arrive } = await desktop<Leaf>({
  desk,
  key: KEPT,
  running_kept,
  program: (leaf, page) => {
    const { Page, around } = APPLICATIONS[leaf.type]
    // The page's own address: the desktop's without the application's name.
    const own = page.slice(leaf.type.length + 1)
    return {
      Page,
      // The todos' page is told its address; the others, which may be written in, what the device held too.
      flags: leaf.type === "Todos" ? own : [own, kept.held],
      around: () => around(page),
      ports: { post },
      device: kept,
      // The one source that a page listens to is the device's (`Sub::Device`, of a talk).
      listen: (slot, _, send) => kept.listen(slot, send),
    }
  },
})

plain.mount({
  page: "bar",
  root: bar,
  make: flags => new BarPage(flags),
  flags: () => desk.beside(),
  surroundings: { input: () => ({ type: "Context", ...JSON.parse(desk.beside()) }), hear: [hear] },
  ports: { post },
})
links(bar, (page, e) => {
  if (tiles.elsewhere(e)) return
  e.preventDefault()
  host.open(page)
})

window.addEventListener("keydown", k => {
  if (k.key === "Escape" && !k.defaultPrevented && over()) void home()
})
wide.addEventListener("change", shutWhereBeside)

await arrive()
shutWhereBeside()
