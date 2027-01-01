// A desktop of windows in a browser: the host of `tiles.ts` over a desk (`tileshost::Desk`, exported by
// `tileshost::door!`), each page a program in an element of its own, and the line at the bottom in `#bar`. A program says
// what its pages are and which program draws each. Its HTML links `tokens.css` and `components.css` and has, as children
// of `body`, `#view`, `#layers` and `#bar`, a `nav` with a label for a screen reader (`crates/tiles/README.md`).

import type { Does, Question, Step } from "../wire/generated/tileshost"
import effects from "./effects"
import type host from "./host"
import names from "./names"
import plain from "./plain"
import type program from "./program"
import tiles from "./tiles"

export namespace desktop {
  // The class that `tileshost::door!` exports: a `tileshost::Question` as JSON in, its answer out.
  export type Door = { readonly ask: (question: string) => string }

  // How the desktop's address is written in the URL's fragment. `address` reads the fragment of the URL, `url` writes it,
  // and `link` is the text of a link's fragment, which a page wrote and the desk reads (`Stage::followed`).
  export type Fragments = {
    readonly address: (hash: string) => string
    readonly url: (address: string) => string
    readonly link: (hash: string) => string
  }

  export const fragments: { readonly escaped: Fragments; readonly path: Fragments } = {
    // `#%2Ftodos%2F1` is `/todos/1`.
    escaped: {
      address: hash => decodeURIComponent(hash.slice(1)) || "/",
      url: address => `#${encodeURIComponent(address)}`,
      link: hash => decodeURIComponent(hash.slice(1)) || "/",
    },
    // `#todos/1` is `/todos/1`: for addresses that a person reads and types.
    path: {
      address: hash => `/${hash.slice(1).replace(/^\//, "")}`,
      url: address => `#${address.slice(1)}`,
      link: hash => hash.slice(1),
    },
  }

  // The program of a page. `flags` is what it is made from, and left out it is what the page is told (`Desk::told`).
  export type Page = { readonly Page: new (flags: string) => program.Program; readonly flags?: unknown } & Pick<
    plain.Spec<host.Input, never>,
    "ports" | "device" | "listen"
  >

  export type Spec<L, D extends Door> = {
    readonly Door: new (kept: string | undefined, address: string) => D
    // `tileshost::Bar` as exported by `viewtree::export_element!`.
    readonly Bar: new (flags: string) => program.Program
    // `tiles::running_kept`, exported by the module.
    readonly running_kept: (json: string) => string
    // The program of the page at `address`. A promise that rejects leaves the tile with a link that loads it again.
    readonly page: (leaf: L, address: string) => Page | Promise<Page>
    // The name under which the desktop is kept on the device (`Desk::kept`); left out, the address holds all of it.
    readonly key?: string
    // `fragments.escaped` where left out.
    readonly fragments?: Fragments
    // What the desk needs fetched now and has not begun to fetch: the first drawing waits for all that is on its way,
    // and every page is told when each has come. Asked again after every change, so what was asked for and failed is not answered again.
    readonly wants?: (door: D) => readonly Promise<unknown>[]
  }

  export type Desktop<L, D> = {
    readonly door: D
    readonly host: tiles.Host<L>
    // The desk's data changed: the desktop is kept, the names over the windows and the line are written again, and the
    // pages in view are told.
    readonly changed: () => void
    // Hears that the windows were drawn again or the data changed, for what a program draws beside them.
    readonly hear: (moved: () => void) => () => void
  }

  const text = (tag: string, words: string): HTMLElement => Object.assign(document.createElement(tag), { textContent: words })

  export const mount = async <L, D extends Door = Door>(spec: Spec<L, D>): Promise<Desktop<L, D>> => {
    const view = document.getElementById("view")
    const layers = document.getElementById("layers")
    const bar = document.getElementById("bar")
    if (view === null || layers === null || bar === null) throw new Error("the page has no #view, #layers or #bar")
    bar.classList.add(names.of("tilebar"))
    // What puts it at the foot of the window (`components.css`, `floor.ts`).
    bar.dataset["foot"] = "bar"

    const { address, url, link } = spec.fragments ?? fragments.escaped
    const { key } = spec
    const door = new spec.Door(key === undefined ? undefined : (localStorage.getItem(key) ?? undefined), address(location.hash))
    const ask = <A>(question: Question<unknown, unknown>): A => JSON.parse(door.ask(JSON.stringify(question))) as A

    // The windows were drawn again, or the desk's data changed: each page in view reads what it is told again.
    const heard = new Set<() => void>()
    const hear = (moved: () => void): (() => void) => (heard.add(moved), () => heard.delete(moved))
    const changed = (): void => {
      if (key !== undefined) {
        const kept = ask<string | null>({ type: "Kept" })
        if (kept !== null) localStorage.setItem(key, kept)
      }
      desk.named()
      heard.forEach(moved => moved())
      fetching()
    }
    const coming = new Set<Promise<void>>()
    const fetching = (): void => {
      for (const wanted of spec.wants?.(door) ?? []) {
        const come: Promise<void> = wanted.then(
          () => (coming.delete(come), changed()),
          () => void coming.delete(come),
        )
        coming.add(come)
      }
    }
    // What has come may name more to fetch.
    const ready = async (): Promise<void> => {
      fetching()
      while (coming.size > 0) await Promise.all(coming)
    }

    const drawn = ({ Page, flags, ...rest }: Page, { box, place }: tiles.Mount<L>) => (root: HTMLElement): tiles.Mounted => {
      const body = document.createElement("div")
      root.append(body)
      // The page's address is read at each telling: a tile turns from one page of a text to another.
      const told = (): object => ask({ type: "Told", address: place.page() })
      const mounted = plain.mount({
        page: "tiles",
        root: body,
        make: flags => new Page(flags),
        flags: () => JSON.stringify(flags === undefined ? told() : flags),
        // A page out of view is not told. The host tells it when it comes back (`place.hear`), and it reads then.
        surroundings: {
          input: () => ({ type: "Context", ...told() }),
          hear: [place.hear, hear].map(source => (moved: () => void) => source(() => void (place.shown() === "Drawn" && moved()))),
        },
        box,
        ...rest,
        ports: {
          post: async (_, posted) => {
            ask({ type: "Posted", posted })
            changed()
            return effects.done(null)
          },
          ...rest.ports,
        },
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
      const said = Object.assign(document.createElement("div"), { className: `unloaded ${names.of("unloaded")}` })
      const again = Object.assign(text("a", "Try again"), { href: url(page) })
      said.append(text("h1", ask({ type: "Name", address: page })), text("p", "This page could not be loaded."), again)
      return said
    }

    const desk = tiles.install<L, tiles.Circuit<L>>(view, layers, {
      start: async () => ({
        arrives: (address, before, front) => ask({ type: "Arrives", address, before, front }),
        room: ({ w, h, home }) => ask({ type: "Room", w, h, home }),
        pressed: press => ask({ type: "Pressed", press }),
        followed: (from, written) => ask({ type: "Followed", from, written }),
        touched: touch => ask({ type: "Touched", touch }),
        drawing: () => ask({ type: "Drawing" }),
      }),
      ready,
      moved: changed,
      kept: spec.running_kept,
      load: async (leaf, at) => drawn(await spec.page(leaf, at.place.page()), at),
      unloaded,
      name: (_, page) => ask({ type: "Name", address: page }),
      address: () => address(location.hash),
      url,
      fragment: link,
      words: { names: "Where this is", close: name => `Close ${name}`, line: "Resize the windows" },
    })

    // The line at the bottom, and Home where there are applications to choose among: a program of its own.
    const line = (): object => ask({ type: "Beside" })
    plain.mount({
      page: "bar",
      root: bar,
      make: flags => new spec.Bar(flags),
      flags: () => JSON.stringify(line()),
      surroundings: { input: () => ({ type: "Context", ...line() }), hear: [hear] },
      ports: {
        post: async (_, body) => {
          const does = body as Does<unknown>
          if (does.type === "Press") desk.press(does.press)
          else {
            const step = ask<Step | null>({ type: "Does", act: does.act })
            if (step !== null) await desk.step(() => step)
            changed()
          }
          return effects.done(null)
        },
      },
    })
    bar.addEventListener("click", e => {
      const a = e.target instanceof Element ? e.target.closest<HTMLAnchorElement>("a[href]") : null
      if (a === null || e.defaultPrevented || tiles.elsewhere(e)) return
      e.preventDefault()
      desk.open(address(a.hash))
    })

    await desk.arrive(false)
    return { door, host: desk, changed, hear }
  }
}

export default desktop
