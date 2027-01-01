// Six applications on one desktop (`prosopon/desktop.ts`): the desk of `crates/prosopon-tiles`, each page a program of that
// crate. The address is kept in the URL's fragment, so a reload of this static page opens the same desktop. It reaches the
// framework alone.

import desktop from "../prosopon/desktop"
import names from "../prosopon/names"
import device from "../prosopon/device"
import toast from "../prosopon/toast"
import type { Question } from "../wire/generated/tileshost"
import init, { BarPage, CalendarPage, Desk, InboxPage, MailPage, SecretaryPage, SettingsPage, TodosPage, running_kept } from "./tiles.js"
import type { Leaf } from "./tiles.js"

// What a person typed and did not send is kept on this device as the pages' own facts.
const [kept] = await Promise.all([device.open("prosopon-tiles"), init({ module_or_path: new URL("./tiles_bg.wasm", import.meta.url) })])

// One notice box for the page, drawn outside the tiles: a notice that answers an act in a note stands in that note's tile.
const box = Object.assign(document.createElement("div"), { className: names.of("toast"), hidden: true })
box.dataset["foot"] = "notice"
document.body.append(box)
const notices = toast.host({ box: () => box, now: () => performance.now(), changed: () => {} })
window.addEventListener("online", () => notices.aside("Back online."))

// A page's code comes with the document, so none can fail to load but one that a scene names here, as if the page had to
// be fetched with the connection gone.
const unreachable = (address: string): boolean => {
  const away: unknown = Reflect.get(globalThis, "unreachable")
  return Array.isArray(away) && away.includes(address)
}

// No name in the example changes while its page is open but one that a scene gives here, as if it came from data that
// had just been fetched.
class Renamable implements desktop.Door {
  readonly #desk: Desk
  constructor(kept: string | undefined, address: string) {
    this.#desk = new Desk(kept, address)
  }
  ask(question: string): string {
    const asked = JSON.parse(question) as Question<unknown, unknown>
    const renamed: unknown = Reflect.get(globalThis, "renamed")
    if (asked.type === "Name" && typeof renamed === "object" && renamed !== null && asked.address in renamed)
      return JSON.stringify((renamed as Readonly<Record<string, string>>)[asked.address])
    return this.#desk.ask(question)
  }
}

// The program of each application's pages.
const APPLICATIONS = {
  Todos: TodosPage,
  Inbox: InboxPage,
  Mail: MailPage,
  Calendar: CalendarPage,
  Secretary: SecretaryPage,
  Settings: SettingsPage,
} as const

// The desktop is kept on this device with what its pages say, so a reload has both.
const desk = await desktop.mount<Leaf>({
  Door: Renamable,
  Bar: BarPage,
  running_kept,
  key: "prosopon-tiles",
  page: (leaf, page) => {
    if (unreachable(page)) return Promise.reject(new Error(`${page} is unreachable`))
    // The page's own address: the desktop's without the application's name.
    const own = page.slice(leaf.type.length + 1)
    return {
      Page: APPLICATIONS[leaf.type],
      // The todos' page is told its address; the others, which may be written in, what the device held too.
      flags: leaf.type === "Todos" ? own : [own, kept.held],
      device: kept,
      // The one source that a page listens to is the device's (`Sub::Device`, of a talk).
      listen: (slot, _, send) => kept.listen(slot, send),
    }
  },
})

// No page of the example has a button that leads elsewhere; a scene makes one, and it leads through this.
Reflect.set(globalThis, "desk", desk)
