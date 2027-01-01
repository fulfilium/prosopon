// What both pages of the tiles example do with their desk: the host of `prosopon/tiles.ts`, the desktop's address in the
// URL's fragment, the desktop kept on the device, and each page a program in an element of its own.

import effects from "../prosopon/effects"
import type host from "../prosopon/host"
import plain from "../prosopon/plain"
import tiles from "../prosopon/tiles"
import type program from "../prosopon/program"
import { BarPage } from "./tiles.js"
import type { Does } from "./tiles.js"

// Every link is a fragment, and so is the address of a desktop.
export const address = (hash: string): string => decodeURIComponent(hash.slice(1)) || "/"
export const url = (address: string): string => `#${encodeURIComponent(address)}`

// The methods that both desks of the module have.
export type Desk = {
  kept(): string
  arrives(address: string, before: string | undefined, front: string): string
  room(w: number, h: number, stands: string): void
  pressed(press: string): string
  followed(from: string, written: string): string
  touched(touch: string): string
  drawing(): string
  name(address: string): string
  around_todo(address: string): string
}

// The program of the page at `address`, the desktop's address of it, and what it is told of what is around it.
export type Program = {
  readonly Page: new (flags: string) => program.Program
  readonly flags: unknown
  readonly around: () => object
} & Pick<plain.Spec<host.Input, never>, "device" | "listen" | "ports">

const text = (tag: string, words: string): HTMLElement => Object.assign(document.createElement(tag), { textContent: words })

// A page's code comes with the document, so none can fail to load but one that a scene names here, as if the page had to
// be fetched with the connection gone.
const unreachable = (address: string): boolean => {
  const away: unknown = Reflect.get(globalThis, "unreachable")
  return Array.isArray(away) && away.includes(address)
}

// Draws the desktop of `desk`, kept on this device under `key`, and arrives at the address in the URL.
export const desktop = async <L>(of: {
  readonly desk: Desk
  readonly key: string
  readonly running_kept: (asked: string) => string
  readonly program: (leaf: L, address: string) => Program
}) => {
  const { desk } = of
  const view = document.getElementById("view")
  const layers = document.getElementById("layers")
  if (view === null || layers === null) throw new Error("the page has no #view or #layers")

  // The windows were drawn again, or a page's words changed: each page reads what is around it again.
  const heard = new Set<() => void>()
  const hear = (moved: () => void): (() => void) => (heard.add(moved), () => heard.delete(moved))
  const changed = (): void => {
    localStorage.setItem(of.key, desk.kept())
    heard.forEach(moved => moved())
  }

  const page = (leaf: L, { box, place }: tiles.Mount<L>) => (root: HTMLElement): tiles.Mounted => {
    const body = document.createElement("div")
    root.append(body)
    const { Page, flags, around, ...rest } = of.program(leaf, place.page())
    const mounted = plain.mount({
      page: "tiles",
      root: body,
      make: flags => new Page(flags),
      flags: () => JSON.stringify(flags),
      surroundings: { input: () => ({ type: "Context", ...around() }), hear: [place.hear, hear] },
      box,
      ...rest,
    })
    return {
      destroy: () => {
        mounted.destroy()
        body.remove()
      },
    }
  }

  // What stands in the tile of a page that could not be loaded. The link leads to the page itself, which loads it again.
  const unloaded = (_: L, page: string): HTMLElement => {
    const said = Object.assign(document.createElement("div"), { className: "unloaded" })
    const again = Object.assign(text("a", "Try again"), { href: url(page) })
    said.append(text("h1", desk.name(page)), text("p", "This page could not be loaded."), again)
    return said
  }

  const host = tiles.install<L, tiles.Circuit<L>>(view, layers, {
    // The room first: the address is read on it.
    start: async ({ w, h, home }) => (desk.room(w, h, JSON.stringify(home)), {
      arrives: (address, before, front) => desk.arrives(address, before ?? undefined, JSON.stringify(front)),
      room: ({ w, h, home }) => desk.room(w, h, JSON.stringify(home)),
      pressed: press => JSON.parse(desk.pressed(JSON.stringify(press))),
      followed: (from, written) => JSON.parse(desk.followed(from, written)),
      touched: touch => JSON.parse(desk.touched(JSON.stringify(touch))),
      drawing: () => JSON.parse(desk.drawing()),
    }),
    moved: changed,
    kept: of.running_kept,
    load: (leaf, mount) =>
      unreachable(mount.place.page()) ? Promise.reject(new Error(`${mount.place.page()} is unreachable`)) : page(leaf, mount),
    unloaded,
    name: (_, page) => desk.name(page),
    address: () => address(location.hash),
    url,
    fragment: address,
    words: { names: "Where this is", close: name => `Close ${name}`, line: "Resize the windows" },
  })
  // The line at the bottom, and Home where there are applications to choose among: a program of its own in `#bar`.
  // `asks` performs what the application itself can do with the page in focus. A press on the desktop is the host's.
  const bar = (desk: { beside(): string }, asks: (does: Exclude<Does, { readonly type: "Press" }>) => Promise<void> | void): HTMLElement => {
    const root = document.getElementById("bar")
    if (root === null) throw new Error("the page has no #bar")
    plain.mount({
      page: "bar",
      root,
      make: flags => new BarPage(flags),
      flags: () => desk.beside(),
      surroundings: { input: () => ({ type: "Context", ...JSON.parse(desk.beside()) }), hear: [hear] },
      ports: {
        post: async (_, body) => {
          const does = body as Does
          if (does.type === "Press") host.press(does.press)
          else {
            await asks(does)
            changed()
          }
          return effects.done(null)
        },
      },
    })
    return root
  }
  return { host, changed, hear, bar, arrive: () => host.arrive(false) }
}
