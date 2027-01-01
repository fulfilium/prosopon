// The browser host of a desktop of windows (`crates/tiles`), which `crates/tileshost` draws. `draw` makes the DOM equal to
// the drawing, writing a style or a window's names only where they differ. The host measures the room the windows stand
// in, hears presses, fingers and keys, and keeps the browser's history; what each of them means the application's circuit
// answers (`tileshost::Stage`). What is drawn while a person drags a line is a drawing like any other.
//
// A page keeps running while it is open, drawn or not (`Drawing.out`): hidden, its element is out of the document
// (`placing`), keeping what was typed in it, and where its scroller stood is put back when it is drawn again. The host lets
// a page go when it is open no more, or when more than the drawing's bound are hidden, the one drawn longest ago first
// (`tiles::kept`); opened again, it is mounted again.
//
// Each entry of the browser's history has the desktop's address in its URL, and in its state the address of the entry
// before, which says where a window that is closed goes back to, and what is in front: Home over the windows is an entry of
// its own.
//
// What the application supplies is `Spec`: how to start its circuit, how to load a page, how a page and a desktop are
// written in a URL, and how a link in a page is followed. The host names no page, route or store.

import type { Answer, Area, Drawing, Drawn, Followed, Front, HomeStands, Line, Name, Point, Press, Step, Touch, Window as Shows } from "../wire/generated/tileshost"
import names from "./names"
import placing from "./placing"
import { fingers } from "./press"
import scroll from "./scroll"
import soon from "./soon"

export namespace tiles {
  export type Shown = "Drawn" | "Hidden"
  // The room the tiles stand in, in pixels at the 16px root, and where Home is for the person (`--home-stands`).
  export type Room = { readonly w: number; readonly h: number; readonly home: HomeStands }

  // The application's desktop on the screen (`tileshost::Stage`), as the host steps it.
  export type Circuit<L> = {
    // The history is at `address` with `front` in front, and `before` is that of the entry before. Answers the address
    // the entry takes.
    readonly arrives: (address: string, before: string | null, front: Front) => string
    readonly room: (room: Room) => void
    readonly pressed: (press: Press) => Step | null
    // `written` is the fragment of a link in the page `from`.
    readonly followed: (from: string, written: string) => Followed
    readonly touched: (touch: Touch) => Answer
    readonly drawing: () => Drawing<L>
  }

  // A page mounted in a tile.
  export type Mounted = { readonly destroy: () => void }

  // What a page is told of where it stands: which page of its text it is now, whether it is drawn, and when either may
  // have moved. `go` is a press in it on something that leads to the page `to`.
  export type Place<L> = {
    // The page's address in the desktop, and its leaf.
    readonly page: () => string
    readonly leaf: () => L
    readonly shown: () => Shown
    readonly hear: (moved: () => void) => () => void
    readonly go: (to: string) => void
  }

  // What a page is given to mount: the element that scrolls it, its place, and its part of the window's layer, where it
  // draws what it marks as the window's.
  export type Mount<L> = { readonly box: () => Element; readonly place: Place<L>; readonly layer: HTMLElement }

  export type Spec<L, M extends Circuit<L>> = {
    // The circuit, made once. The host tells it the room before anything else.
    readonly start: () => Promise<M>
    // Resolves when what the pages at the address need is there: the first drawing waits for it, whatever asks to draw.
    readonly ready?: () => Promise<unknown>
    // The windows moved or were drawn again.
    readonly moved: () => void
    // `tiles::running_kept`, in and out as JSON.
    readonly kept: (json: string) => string
    // A page's loader: answers how to draw it once it is loaded. Every page of a drawing is loaded before any is mounted.
    readonly load: (leaf: L, mount: Mount<L>) => Promise<(root: HTMLElement) => Mounted> | ((root: HTMLElement) => Mounted)
    // What stands in the tile of a page whose loader failed. A browser may keep a module's failed load for the life of
    // the document, so this may hold a button that reloads it.
    readonly unloaded: (leaf: L, page: string) => HTMLElement | Promise<HTMLElement>
    // What a page is called over its window.
    readonly name: (leaf: L, page: string) => string
    // The address in the URL, and the URL of one.
    readonly address: () => string
    readonly url: (address: string) => string
    // The fragment of a link, as text.
    readonly fragment: (hash: string) => string
    readonly words: { readonly names: string; readonly close: (name: string) => string; readonly line: string }
  }

  export type Host<L> = {
    // Draws the desktop of the URL: the first one, or, with `fresh`, every page mounted again (a switch of what they show).
    // With `fresh` the host does not move the document; any other page mounted to be drawn alone opens at its top.
    // Answers the pages drawn anew.
    readonly arrive: (fresh: boolean) => Promise<readonly HTMLElement[]>
    // Steps the circuit, enters in the history what it answers, and draws. A page in focus after it that had failed to
    // load is loaded again.
    readonly step: (did: () => Step | null) => Promise<void>
    // A press outside the windows, such as one on Home's button.
    readonly press: (p: Press) => void
    // A press outside the windows on what opens `page`.
    readonly open: (page: string) => void
    // Resolves once no drawing waits for its pages to load.
    readonly idle: () => Promise<void>
    // How many drawings have begun: a caller that waited for its own sees whether another began since.
    readonly goes: () => number
    // Every page that is open, as the drawing on the screen has it; none before the first.
    readonly pages: () => readonly Name<L>[]
    // Writes each window's names again where what a page is called has changed.
    readonly named: () => void
    // Lets go the hidden pages of the leaves `of` names: a page drawn again would show what it was made from.
    readonly forget: (of: (leaf: L) => boolean) => void
    readonly destroy: () => void
  }

  // Where a tile's scroller stood: `at`, its anchor, was `top` on the screen, in a box whose top was `edge`.
  type Stood = { readonly at: Element; readonly top: number; readonly edge: number; readonly scrolled: number }
  // Where a hidden page stands again: how far its scroller was, or, where a line was dragged over it, also what stood
  // still at the press, for the scroller was read at a width it does not come back to.
  type Left = { readonly type: "Scrolled"; readonly y: scroll.Stood } | { readonly type: "Held"; readonly y: scroll.Stood; readonly stood: Stood }

  type Loaded = { readonly type: "Loaded"; readonly draw: (root: HTMLElement) => Mounted } | { readonly type: "Unloaded" }

  // A page's tile, and the text the page is a part of: another page of one text goes on in it.
  type Tile<L> = {
    page: string
    text: string
    leaf: L
    shown: Shown
    // When it was last drawn, by the host's count of drawings; where its page stood as it was hidden, and what in
    // it had the keyboard.
    seen: number
    left: Left
    focused: Element | null
    // The tile's element, which its page draws into, and its part of the window's layer: never inside the tile, which is
    // a query container, and older engines make such an element the containing block of its fixed children.
    readonly root: HTMLElement
    readonly layer: HTMLElement
    readonly heard: Set<() => void>
    // Waiting for its code and its turn to mount, mounted and running, or without the code it could not load. Only a
    // mounted page runs on while it is not drawn (`tiles::kept`); the others stay while they are drawn.
    mounted: { readonly type: "Waiting"; readonly load: Promise<Loaded> } | { readonly type: "Mounted"; readonly page: Mounted } | { readonly type: "Failed" }
    placed: placing.Style
    // What the person last pressed in it: a click or a tap, which focuses nothing in every browser.
    pressed: Element | null
  }

  // An element of the lines' layer.
  type Mark = { readonly root: HTMLElement; placed: placing.Style; drew: string }
  // A mark the drawing names: `drew` is what `fill` writes, compared before it is written again.
  type Want = { readonly key: string; readonly rect: Area; readonly drew: string; readonly make: () => HTMLElement; readonly fill: (e: HTMLElement) => void }

  // Nothing drawn yet, or a desktop with its address.
  type State<M> = { readonly type: "Waiting" } | { readonly type: "Tiles"; readonly address: string; readonly circuit: M }

  // What the host tells `tiles::running_kept` of a page it runs, and what it gets back, as in `crates/tiles/src/running.rs`.
  type Running = { readonly type: "Waiting" } | { readonly type: "Mounted"; readonly page: string; readonly text: string; readonly seen: number }
  type Fate = { readonly type: "Drawn" | "Hidden"; readonly at: number } | { readonly type: "Gone" }
  type Open<L> = { readonly page: string; readonly text: string; readonly leaf: L }
  type Kept<T, L> = { readonly stays: ReadonlyMap<T, Open<L>>; readonly gone: readonly T[] }

  const element = (tag: string, attributes: Readonly<Record<string, string>>): HTMLElement => {
    const e = document.createElement(tag)
    for (const [name, value] of Object.entries(attributes)) e.setAttribute(name, value)
    return e
  }

  const drawnIn = <L>(x: Drawing<L>): readonly Drawn<L>[] => x.windows.flatMap(w => w.pages)

  // What this host wrote in an entry's state: the address of the entry before, null where another wrote the entry, and
  // what is in front.
  const BEFORE = "before"
  const FRONT = "front"
  const HOME: Front = "Home"
  // How far an arrow scrolls a tile, which is what a browser scrolls a document.
  const ARROW = 40
  const beforeOf = (state: unknown): string | null => {
    const before: unknown = typeof state === "object" && state !== null && BEFORE in state ? state[BEFORE] : null
    return typeof before === "string" ? before : null
  }
  const frontOf = (state: unknown): Front => (typeof state === "object" && state !== null && FRONT in state && state[FRONT] === HOME ? HOME : "Windows")

  const restyle = (e: HTMLElement, was: placing.Style, style: placing.Style): placing.Style => {
    // An element that stops being placed, hidden or alone, keeps nothing that was written on it for that place.
    const leaves = was.left !== "" && style.left === ""
    if (leaves) e.removeAttribute("style")
    const had = leaves ? placing.UNPLACED : was
    for (const name of placing.PLACING) if (style[name] !== had[name]) e.style.setProperty(name, style[name])
    return style
  }

  const rem = (): number => parseFloat(getComputedStyle(document.documentElement).fontSize)

  // Whether a link was pressed to be followed elsewhere, in a new tab or window: that press is the browser's.
  export const elsewhere = (e: Event): boolean => e instanceof MouseEvent && (e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey)

  export const install = <L, M extends Circuit<L>>(view: HTMLElement, layers: HTMLElement, spec: Spec<L, M>): Host<L> => {
    const { moved, words } = spec
    let live: Tile<L>[] = []
    let drawing: Drawing<L> | null = null
    let room: Room = { w: 0, h: 0, home: "Over" }
    const opened: Promise<M> = Promise.resolve().then(async () => {
      const m = await spec.start()
      m.room(roomOf())
      return m
    })
    let state: State<M> = { type: "Waiting" }
    let latest = 0
    let drawings = 0
    const lines = element("div", { class: names.of("tilelines") })
    const marks = new Map<string, Mark>()
    const keys = new WeakMap<Element, string>()

    // Home is a column where the screen has room for it beside the windows, which the sheet decides (`--home-stands`),
    // and then nothing stands over them.
    const beside = (): boolean => getComputedStyle(document.body).getPropertyValue(`--${names.of("home-stands")}`).trim() === "beside"

    // The room in pixels at the 16px root, floored as a media query compares: a person's larger text moves the
    // arrangement the way `rem` moves CSS.
    // `view`'s box, read unrounded and multiplied before it is divided (at a zoom of 110% a room of 959.82 px is not 960),
    // as if the document had no classic scrollbar, and as high as the window less what stands over `view` and under it. One
    // page alone may scroll the document and pages together never do, so this is the room pages together get, and what a
    // window draws never hangs on whether its document scrolls.
    function roomOf(): Room {
      const bar = window.innerWidth - document.documentElement.clientWidth
      const taken = around.reduce((sum, e) => sum + (stands(e) ? e.offsetHeight : 0), 0)
      return { w: Math.floor(((view.getBoundingClientRect().width + bar) * 16) / rem()), h: Math.floor(((window.innerHeight - taken) * 16) / rem()), home: beside() ? "Beside" : "Over" }
    }
    // What of the elements beside `view` takes room from the windows: what flows, and the window's own bar.
    const around = [...(view.parentElement?.children ?? [])].filter((e): e is HTMLElement => e instanceof HTMLElement && e !== view)
    const stands = (e: HTMLElement): boolean => e.dataset["foot"] === "bar" || !["fixed", "absolute"].includes(getComputedStyle(e).position)

    // The count of pages running or on their way, drawn and kept, on `view`: written only when it moves, so a drawing that changes
    // nothing writes nothing.
    const counted = (): void => {
      const n = String(live.filter(t => t.mounted.type !== "Failed").length)
      if (view.dataset["running"] !== n) view.dataset["running"] = n
    }
    const lone = (): boolean => drawing?.scroll !== "Tiles"
    const page_ = (): Element => document.scrollingElement ?? document.documentElement
    const box = (t: Tile<L>) => (): Element => (lone() && t.shown === "Drawn" ? page_() : t.root)

    const at = (r: Area): placing.Style => (lone() ? placing.UNPLACED : placing.rectStyle(room, r))

    // A tile's place, and where its page stands inside it as padding in rem: none, for every page that flows.
    const tileOf = (d: Drawn<L>): placing.Tile => ({ id: d.page, rect: d.rect, fill: d.fill })
    const placeOf = (d: Drawn<L>): placing.Style => ({ ...at(d.rect), padding: placing.inset(tileOf(d), 16) })

    const mark = (want: readonly Want[]): void => {
      const named = new Set(want.map(w => w.key))
      for (const [k, m] of marks) if (!named.has(k)) (m.root.remove(), marks.delete(k))
      want.forEach(({ key, rect, drew, make, fill }, i) => {
        const m = marks.get(key) ?? { root: make(), placed: placing.UNPLACED, drew: "" }
        marks.set(key, m)
        keys.set(m.root, key)
        m.placed = restyle(m.root, m.placed, at(rect))
        if (m.drew !== drew) (fill(m.root), (m.drew = drew))
        if (lines.children[i] !== m.root) lines.insertBefore(m.root, lines.children[i] ?? null)
      })
    }

    // What stands still in a tile whose scroller changes, which the person sees: what they last pressed in it while it is
    // on screen (the row clicked), else the element crossing the top of what the tile shows, else its page. What stays at
    // the head (`data-head`) or stands at the foot (`floor`) does not move with the page, so it holds nothing still.
    const anchor = (t: Tile<L>): Element => {
      const box = t.root.getBoundingClientRect()
      const shown = (e: Element): boolean => {
        const r = e.getBoundingClientRect()
        return r.bottom > Math.max(box.top, 0) && r.top < Math.min(box.bottom, window.innerHeight)
      }
      const moves = (e: Element): boolean => e.isConnected && t.root.contains(e) && e.closest("[data-head], [data-foot]") === null
      if (t.pressed !== null && moves(t.pressed) && shown(t.pressed)) return t.pressed
      const top = document.elementsFromPoint(box.left + box.width / 2, Math.max(box.top, 0) + 1).find(e => e !== t.root && moves(e))
      return top ?? t.root.firstElementChild ?? t.root
    }

    // Whether it changed. Its page is told by `heard`: before the drawing for one going behind, after it for one coming back.
    const show = (t: Tile<L>, shown: Shown): boolean => {
      if (t.shown === shown) return false
      t.shown = shown
      t.layer.hidden = shown === "Hidden"
      return true
    }
    const heard = (t: Tile<L>): void => t.heard.forEach(f => f())

    // Where on the screen a tile's scroller stands: the window for the document's, else the tile's box.
    const edges = (t: Tile<L>, alone: boolean): { readonly top: number; readonly bottom: number } =>
      alone ? { top: 0, bottom: window.innerHeight } : t.root.getBoundingClientRect()

    const standing = (t: Tile<L>, alone: boolean): Stood => {
      const at = anchor(t)
      return { at, top: at.getBoundingClientRect().top, edge: edges(t, alone).top, scrolled: (alone ? page_() : t.root).scrollTop }
    }
    // A page at its top stays there. Any other keeps its anchor where it stood on the screen where the tile's new box
    // holds that place, and else as far from the top of the box as it was.
    const restore = (t: Tile<L>, was: Stood): void => {
      const scroller = box(t)()
      if (was.scrolled === 0) {
        scroller.scrollTop = 0
        return
      }
      const now = edges(t, lone())
      const to = was.top >= now.top && was.top < now.bottom ? was.top : now.top + was.top - was.edge
      scroller.scrollTop += was.at.getBoundingClientRect().top - to
    }

    // What stood still in each tile when a line was pressed. A drag, there and back or left with Escape, is read from it,
    // so it moves nothing that was read.
    const pressed = new Map<Tile<L>, Stood>()

    // Makes the DOM the drawing's. A kept tile whose scroller changes (alone, it scrolls the document; beside another, it
    // scrolls itself) or whose width does, as a line is dragged, is restored to where it stood, though the page reflows. A
    // tile hidden keeps where its scroller stood, and stands there again when it is drawn again.
    const draw = ([was, next]: readonly [Drawing<L>["scroll"], Drawing<L>]): void => {
      drawings += 1
      const turns = was !== next.scroll
      const drawn = (t: Tile<L>): Drawn<L> | undefined => drawnIn(next).find(x => x.page === t.page)
      const behind = (t: Tile<L>): boolean => next.out.some(x => x.page === t.page)
      const reflows = (t: Tile<L>): boolean => {
        const d = drawn(t)
        return t.root.isConnected && t.shown === "Drawn" && d !== undefined && (turns || placeOf(d).width !== t.placed.width)
      }
      const stood = new Map(live.filter(reflows).map(t => [t, pressed.get(t) ?? standing(t, was === "Document")]))
      // Those going behind are told first, before this drawing changes the layout.
      for (const t of live)
        if (behind(t)) {
          if (t.shown === "Drawn") {
            const y = scroll.stood(t.root, was === "Document" ? page_() : t.root)
            const stood = pressed.get(t)
            t.left = stood === undefined ? { type: "Scrolled", y } : { type: "Held", y, stood }
            t.focused = document.activeElement !== null && t.root.contains(document.activeElement) ? document.activeElement : null
          }
          if (show(t, "Hidden")) heard(t)
        }
      const back = live.filter(t => t.shown === "Hidden" && drawn(t) !== undefined)
      // What is not drawn next leaves the document before anything is styled: a tile without a place, for even a moment,
      // flows, and the browser measures all it holds.
      const stays = new Set<Element>(live.filter(t => drawn(t) !== undefined).map(t => t.root))
      for (const n of [...view.children]) if (n !== lines && !stays.has(n)) n.remove()
      view.classList.toggle(names.of("tiled"), !lone())
      for (const t of live) {
        const d = drawn(t)
        if (d === undefined) {
          if (behind(t)) t.placed = restyle(t.root, t.placed, placing.UNPLACED)
          continue
        }
        t.placed = restyle(t.root, t.placed, placeOf(d))
        t.seen = drawings
        show(t, "Drawn")
      }
      // The keys are the page's in focus (`press.ts`).
      for (const t of live) t.root.toggleAttribute("data-focus", t.page === inFocus())
      mark(marked(next))
      // The lines' layer stands after the tiles, above them, so a divider's handle is taken where it reaches over a tile's edge;
      // one tile alone flows, and its names stand above it. A hidden tile's element is out of the document, so nothing
      // that reads the document meets it.
      const roots = new Map(live.map(t => [t.page, t.root]))
      const attached = [...view.children].filter((n): n is HTMLElement => n instanceof HTMLElement && n !== lines)
      const inserts = placing.place(drawnIn(next).map(tileOf), roots, attached, lone() ? null : lines)
      if (lone() && view.firstElementChild !== lines) view.prepend(lines)
      if (!lone() && view.lastElementChild !== lines) view.appendChild(lines)
      for (const { e, before } of inserts) view.insertBefore(e, before)
      for (const [t, was] of stood) restore(t, was)
      for (const t of back)
        if (t.left.type === "Held" && t.root.contains(t.left.stood.at)) restore(t, t.left.stood)
        else scroll.stand(t.root, box(t)(), t.left.y)
      if (finger === null && !next.lines.some(l => l.held === "Held")) pressed.clear()
      // Told drawn once in the document, a page does what waited (a focus it asked for among it); then what had the
      // keyboard is put back, only where nothing on screen holds it.
      back.forEach(heard)
      for (const t of back) {
        const free = document.activeElement === null || document.activeElement === document.body
        if (free && t.focused instanceof HTMLElement && t.root.contains(t.focused)) t.focused.focus({ preventScroll: true })
      }
      counted()
    }

    // The names over a window: each leads to its page, and × closes the window. Where only the words have changed they are
    // written into the row that stands, which keeps the keyboard, its scroll and a press under way; a row made again gives
    // the keyboard back to the name that had it.
    function names_(w: Shows<L>): Want {
      return {
        key: `names ${w.key}`,
        rect: w.over,
        drew: JSON.stringify([w.names, w.names.map(n => spec.name(n.leaf, n.page)), w.close]),
        make: () => element("nav", { class: names.of("names"), "aria-label": words.names }),
        fill: e => {
          const closes = w.names.find(n => n.page === w.close)
          const shape = JSON.stringify([w.names.map(n => [n.page, n.at]), w.close])
          if (e.dataset["shape"] === shape) {
            e.querySelectorAll("a").forEach((a, i) => {
              const n = w.names[i]
              if (n !== undefined) a.textContent = spec.name(n.leaf, n.page)
            })
            if (closes !== undefined) e.querySelector("button")?.setAttribute("aria-label", words.close(spec.name(closes.leaf, closes.page)))
            return
          }
          e.dataset["shape"] = shape
          const way = element("div", { class: names.of("names-way") })
          const had = document.activeElement !== null && e.contains(document.activeElement) ? document.activeElement.getAttribute("href") : null
          for (const n of w.names) {
            const a = element("a", { href: spec.url(n.page), "data-at": n.at, ...(n.at === "Focus" ? { "aria-current": "page" } : {}) })
            a.textContent = spec.name(n.leaf, n.page)
            a.addEventListener("click", c => {
              if (elsewhere(c)) return
              c.preventDefault()
              lead({ type: "Go", from: w.key, to: n.page })
            })
            way.append(a)
          }
          e.replaceChildren(way)
          if (closes !== undefined) {
            const x = element("button", { type: "button", "aria-label": words.close(spec.name(closes.leaf, closes.page)) })
            x.addEventListener("click", () => press({ type: "Close", page: closes.page }))
            e.append(x)
          }
          if (had !== null) [...way.querySelectorAll("a")].find(a => a.getAttribute("href") === had)?.focus({ preventScroll: true })
          const focus = way.querySelector<HTMLElement>("[aria-current]")
          if (focus !== null) way.scrollLeft = Math.max(0, focus.offsetLeft + focus.offsetWidth - way.clientWidth)
        },
      }
    }

    const marked = (x: Drawing<L>): readonly Want[] => [...x.windows.map(names_), ...x.lines.map(line)]

    // A line, or the grey bar of one at its end. What is done with it, `touch` hears.
    function line(l: Line): Want {
      return {
        key: l.key,
        rect: l.rect,
        drew: JSON.stringify([l.axis, l.stands, l.held, l.at, l.from, l.to, l.told]),
        make: () => {
          const e = element("div", { class: names.of("tileline"), role: "separator", tabindex: "0", "aria-label": words.line })
          // A tap moves the line, and the click that would follow it lands on what has come under the finger.
          e.addEventListener("touchend", t => t.preventDefault())
          return e
        },
        fill: e => {
          e.setAttribute("data-axis", l.axis)
          e.setAttribute("data-stands", l.stands)
          e.classList.toggle(names.of("dragged"), l.held === "Held")
          e.setAttribute("aria-orientation", l.axis === "Across" ? "vertical" : "horizontal")
          e.setAttribute("aria-valuemin", String(l.from))
          e.setAttribute("aria-valuemax", String(l.to))
          e.setAttribute("aria-valuenow", String(l.at))
          e.setAttribute("aria-valuetext", l.told)
        },
      }
    }


    // The page in focus, as the drawing has it.
    const inFocus = (): string | undefined => drawing?.open.find(n => n.at === "Focus")?.page

    // Whether the key that is down is Tab: what it focuses, the keyboard entered.
    let tabbing = false
    window.addEventListener("keydown", k => void (tabbing = k.key === "Tab"), true)
    for (const over of ["keyup", "pointerdown"] as const) window.addEventListener(over, () => void (tabbing = false), true)

    const press = (p: Press): void => void step(m => m.pressed(p))
    // A press that leads to a page, which is loaded again if it had failed.
    const lead = (p: Press): void => void step(m => m.pressed(p), true)

    // What a page wrote in each of its links, and the `href` it was given then: a page writes its own link or a mention
    // (`tileshost::mention`), and one place here makes that the desktop's address. The link is read again at the press,
    // in the page its tile has by then: a tile turns from one page of a text to another.
    const wrote = new WeakMap<HTMLAnchorElement, { readonly href: string | null; readonly written: string | null }>()
    const circuit = (): M | undefined => (state.type === "Tiles" ? state.circuit : undefined)
    const address = (t: Tile<L>, on: Element): void => {
      if (t.mounted.type === "Failed") return
      for (const a of on.querySelectorAll<HTMLAnchorElement>("a[href]")) {
        const href = a.getAttribute("href")
        if (href?.startsWith("#") !== true || wrote.get(a)?.href === href) continue
        const written = spec.fragment(href)
        const said = circuit()?.followed(t.page, written)
        if (said === undefined) continue
        if (said.type === "Leads") a.setAttribute("href", spec.url(said.address))
        else a.removeAttribute("href")
        wrote.set(a, { href: a.getAttribute("href"), written: said.type === "Leads" ? written : null })
      }
    }
    // A link that was not read is the browser's, but for the one in the message of a page that failed, which is the
    // application's own and leads to an address of the desktop.
    const pressOf = (t: Tile<L>, a: HTMLAnchorElement): Press | null => {
      const written = wrote.get(a)?.written ?? null
      if (written !== null) {
        const said = circuit()?.followed(t.page, written)
        return said?.type === "Leads" ? said.press : null
      }
      if (t.mounted.type !== "Failed") return null
      // The link to the page itself is not read back: a URL's fragment need not be written as a page writes a link.
      return { type: "Go", from: t.page, to: a.getAttribute("href") === spec.url(t.page) ? t.page : spec.fragment(a.hash) }
    }
    const pressedLink = (t: Tile<L>, e: Event): void => {
      const a = e.target instanceof Element ? e.target.closest<HTMLAnchorElement>("a[href]") : null
      if (a === null || e.defaultPrevented || elsewhere(e)) return
      const press = pressOf(t, a)
      if (press === null) return
      e.preventDefault()
      lead(press)
    }

    const newTile = (d: Drawn<L>): Tile<L> => {
      const t: Tile<L> = {
        page: d.page,
        text: d.text,
        leaf: d.leaf,
        shown: "Drawn",
        seen: drawings,
        left: { type: "Scrolled", y: "Top" },
        focused: null,
        root: element("div", { class: names.of("tile") }),
        layer: element("div", { class: names.of("tilelayer") }),
        heard: new Set(),
        mounted: {
          type: "Waiting",
          // Asked a moment later, when `t` is there to be named; what throws there is a failed load too.
          load: Promise.resolve()
            .then(() => spec.load(t.leaf, { box: box(t), place: placeFor(t), layer: t.layer }))
            .then(
              (draw): Loaded => ({ type: "Loaded", draw }),
              (why: unknown): Loaded => (console.warn("a page did not load", t.page, why), { type: "Unloaded" }),
            ),
        },
        placed: placing.UNPLACED,
        pressed: null,
      }
      t.root.addEventListener("pointerdown", e => void (t.pressed = e.target instanceof Element ? e.target : null), { passive: true })
      for (const on of [t.root, t.layer]) {
        on.addEventListener("click", e => pressedLink(t, e))
        new MutationObserver(() => address(t, on)).observe(on, { subtree: true, childList: true, attributes: true, attributeFilter: ["href"] })
      }
      // A press in a page asks for its focus before the page hears the press, so that what the press leads to, asked for
      // after, keeps it: a click in the capture phase, and `prosopon:taken` of a press that acts as the finger comes down.
      // The keyboard entering the page by Tab asks too. A click while words of the page are selected, as the one that ends
      // a drag over them, does not.
      // Asked of the circuit: the drawing on the screen is behind it while pages load.
      const take = (): void => {
        const open = state.type === "Tiles" ? state.circuit.drawing().open : []
        if (open.some(n => n.page === t.page && n.at !== "Focus")) press({ type: "Go", from: t.page, to: t.page })
      }
      const selects = (): boolean => {
        const s = getSelection()
        return s !== null && !s.isCollapsed && t.root.contains(s.anchorNode)
      }
      t.root.addEventListener("click", () => void (!selects() && take()), true)
      t.root.addEventListener("prosopon:taken", take)
      t.root.addEventListener("focusin", () => void (tabbing && take()))
      layers.appendChild(t.layer)
      return t
    }

    const leave = (t: Tile<L>): void => {
      if (t.mounted.type === "Mounted") t.mounted.page.destroy()
      t.layer.remove()
    }

    // Mounts a page that has loaded, or has the application say in its tile that it could not. Nothing for a tile that
    // has left or was settled.
    const settle = (t: Tile<L>, loaded: Loaded): void => {
      if (t.mounted.type !== "Waiting" || !live.includes(t)) return
      if (loaded.type === "Loaded") {
        t.mounted = { type: "Mounted", page: loaded.draw(t.root) }
        return
      }
      t.mounted = { type: "Failed" }
      counted()
      void Promise.resolve(spec.unloaded(t.leaf, t.page)).then(said => void (live.includes(t) && t.root.replaceChildren(said)))
    }

    const drop = (tiles: readonly Tile<L>[]): void => {
      tiles.forEach(leave)
      live = live.filter(t => !tiles.includes(t))
    }

    // Lets go the tiles of failed pages that `wanted` names, so that they are made and loaded again; says whether there
    // were any.
    const retry = (wanted: (t: Tile<L>) => boolean): boolean => {
      const failed = live.filter(t => t.mounted.type === "Failed" && wanted(t))
      drop(failed)
      return failed.length > 0
    }

    const placeFor = (t: Tile<L>): Place<L> => ({
      page: () => t.page,
      leaf: () => t.leaf,
      shown: () => t.shown,
      hear: moved => (t.heard.add(moved), () => void t.heard.delete(moved)),
      go: to => {
        const said = circuit()?.followed(t.page, to)
        if (said?.type === "Leads") lead(said.press)
      },
    })

    // The place of `p` in the frame of the drawing.
    const placeAt = (p: Pick<MouseEvent, "clientX" | "clientY">): Point => {
      const box = view.getBoundingClientRect()
      const px = (at: number): number => Math.round((at * 16) / rem())
      return { x: px(p.clientX - box.left), y: px(p.clientY - box.top) }
    }

    // Tells the circuit what a person did at a line, and draws what it answers. Whether it was the circuit's to hear.
    const touch = (t: Touch): boolean => {
      // Until the browser has gone back its history is not at the entry of what is drawn.
      if (state.type !== "Tiles" || coming !== null) return false
      const did = state.circuit.touched(t)
      if (did.type === "Steps") void step(() => did.step)
      // While pages load for another desktop, the one on the screen is that of before.
      else if (did.type === "Draws" && !going) follow(arrange(state.circuit, room))
      return did.type !== "Passes"
    }

    // Draws what a held or released line shows, and loads the pages it has come to while the line goes on. No running page
    // is let go while a line is held.
    const follow = (a: Arranged): void => {
      // A held line may leave the drawing, where a grey bar takes its place, while the finger is still on it.
      const holds = finger !== null || a.drawing.lines.some(l => l.held === "Held")
      const tiles = tilesFor(a.drawing, false, holds ? live.length : a.drawing.keep)
      const turned = take(tiles)
      draw(commit(a))
      turned.forEach(heard)
      tiles.made.forEach(arrives)
    }

    // Settles the tile's page when it has come.
    const arrives = (t: Tile<L>): void => {
      if (t.mounted.type === "Waiting") void t.mounted.load.then(loaded => settle(t, loaded))
    }

    // The finger that holds a line. The layer has it and not the line, whose element may go while it is dragged.
    let finger: number | null = null
    const lineAt = (e: Event): string | undefined => {
      const at = e.target instanceof Element ? e.target.closest(names.at(".tileline")) : null
      return at === null ? undefined : keys.get(at)
    }
    const escape = (k: KeyboardEvent): void => {
      if (!touch({ type: "Key", on: null, key: k.key })) return
      k.preventDefault()
      k.stopPropagation()
      free()
    }
    const free = (): void => {
      finger = null
      window.removeEventListener("keydown", escape, true)
    }
    const unheard = fingers(target => (lines.contains(target) ? lines : null), landed => {
      const on = lineAt(landed.event)
      if (finger !== null || on === undefined || !touch({ type: "Down", on, at: placeAt(landed) })) return null
      // No text is selected while the line is dragged.
      landed.event.preventDefault()
      finger = landed.id
      for (const t of live) if (t.shown === "Drawn") pressed.set(t, standing(t, lone()))
      window.addEventListener("keydown", escape, true)
      // Escape gives the line up with the finger still down.
      return {
        move: at => void (finger === landed.id && touch({ type: "Move", at: placeAt(at) })),
        end: how => {
          if (finger !== landed.id) return
          free()
          touch({ type: how === "Lifted" ? "Up" : "Lost" })
        },
      }
    })
    lines.addEventListener("keydown", k => {
      const on = lineAt(k)
      if (on === undefined || k.ctrlKey || k.metaKey || k.altKey) return
      if (touch({ type: "Key", on, key: k.key })) k.preventDefault()
    })

    type Arranged = { readonly room: Room; readonly drawing: Drawing<L> }
    const arrange = (m: M, at: Room): Arranged => {
      m.room(at)
      return { room: at, drawing: m.drawing() }
    }
    // The drawing the DOM is made to; answers the scroller it had.
    const commit = (a: Arranged): readonly [Drawing<L>["scroll"], Drawing<L>] => {
      const was = drawing?.scroll ?? "Document"
      room = a.room
      drawing = a.drawing
      return [was, a.drawing]
    }

    const unmount = (): void => {
      live.forEach(leave)
      live = []
      counted()
      marks.forEach(m => m.root.remove())
      marks.clear()
    }

    // Which of the pages running are kept (`tiles::running_kept`): each of `drawn` and the `keep` drawn last of `out`, as
    // the page each is now; the rest are let go.
    const kept = (running: readonly Tile<L>[], drawn: readonly Open<L>[], out: readonly Open<L>[], keep: number): Kept<Tile<L>, L> => {
      const named = ({ page, text }: Open<L>) => ({ page, text })
      const of = (t: Tile<L>): Running => (t.mounted.type === "Mounted" ? { type: "Mounted", page: t.page, text: t.text, seen: t.seen } : { type: "Waiting" })
      const fates: readonly Fate[] = JSON.parse(spec.kept(JSON.stringify({ running: running.map(of), drawn: drawn.map(named), out: out.map(named), keep })))
      const stays = new Map<Tile<L>, Open<L>>()
      const gone: Tile<L>[] = []
      running.forEach((tile, i) => {
        const f = fates[i]
        const to = f?.type === "Drawn" ? drawn[f.at] : f?.type === "Hidden" ? out[f.at] : undefined
        if (to === undefined) gone.push(tile)
        else stays.set(tile, to)
      })
      return { stays, gone }
    }

    // The tiles for `next`: those that run on (`kept`); `held`, drawn and not running, whose page waits or has failed;
    // and `made`, one for each drawn page that has neither. The rest leave.
    const tilesFor = (next: Drawing<L>, fresh: boolean, keep: number) => {
      const here = drawnIn(next)
      const held = fresh ? [] : live.filter(t => t.mounted.type !== "Mounted" && here.some(d => d.page === t.page))
      const free = (d: Drawn<L>): boolean => !held.some(t => t.page === d.page)
      const { stays, gone } = kept(fresh ? [] : live.filter(t => !held.includes(t)), here.filter(free), next.out, keep)
      const runs = new Set([...stays.values()].map(to => to.page))
      const made = here.filter(d => free(d) && !runs.has(d.page)).map(newTile)
      return { stays, leaves: fresh ? live : gone, held, made }
    }

    // Makes `live` the tiles of a drawing. Answers those whose page is now another of its text, which are told.
    const take = ({ stays, leaves, made }: ReturnType<typeof tilesFor>): readonly Tile<L>[] => {
      const turned = [...stays].filter(([t, to]) => t.page !== to.page).map(([t]) => t)
      for (const [t, { page, text, leaf }] of stays) Object.assign(t, { page, text, leaf })
      leaves.forEach(leave)
      live = [...live.filter(t => !leaves.includes(t)), ...made]
      return turned
    }

    // Whether the latest drawing waits for its pages, and who waits for it. One a later one took over is waited for by
    // nobody.
    let goes = 0
    let going = false
    let ended: (() => void)[] = []
    const idle = (): Promise<void> => (going ? new Promise<void>(done => void ended.push(done)) : Promise.resolve())

    // The step back that the browser was asked for and has not made: `popstate` says that it has.
    let coming: { readonly popped: Promise<void>; readonly pop: () => void } | null = null

    const enter = (how: "pushState" | "replaceState", before: string | null, front: Front, address: string): void =>
      history[how]({ [BEFORE]: before, [FRONT]: front }, "", spec.url(address))

    // Enters a step in the history.
    const entered = (m: M, was: string, { entry, address, front }: Step): void => {
      state = { type: "Tiles", address, circuit: m }
      if (entry === "Push") return enter("pushState", was, front, address)
      if (entry === "Replace") return enter("replaceState", beforeOf(history.state), front, address)
      let pop = (): void => {}
      const popped = new Promise<void>(done => (pop = done))
      coming = { popped, pop }
      history.back()
    }

    const step = async (did: (m: M) => Step | null, leads = false): Promise<void> => {
      await coming?.popped
      const m = await opened
      if (state.type === "Waiting") return
      const stepped = did(m)
      if (stepped !== null) entered(m, spec.address(), stepped)
      // After the entry is made, so that the step out of it follows it.
      if (stepped?.front === HOME) putRight()
      // Where a press leads is the page in focus after it, also where the desktop stays as it was.
      const focus = leads ? m.drawing().open.find(n => n.at === "Focus")?.page : undefined
      const again = retry(t => t.page === focus)
      if (stepped === null && !again) return
      await go(false)
      const blinks = live.find(t => t.page === stepped?.blinks && t.shown === "Drawn")
      if (blinks !== undefined) blink(blinks.root)
    }

    // What was open already and has come is lit once.
    const blink = (e: HTMLElement): void => {
      e.classList.remove(names.of("blinks"))
      // Read, so that a page lit twice begins again.
      void e.offsetWidth
      e.classList.add(names.of("blinks"))
      e.addEventListener("animationend", a => void (a.target === e && e.classList.remove(names.of("blinks"))), { once: true })
    }

    // The browser is at an entry: the first, one it went to, or one that it or a person made of an address.
    const arrive = async (fresh: boolean): Promise<readonly HTMLElement[]> => {
      const m = await opened
      const here = history.state
      const before = here === null && state.type === "Tiles" ? state.address : beforeOf(here)
      const front = frontOf(here)
      const address = m.arrives(spec.address(), before, front)
      retry(() => true)
      state = { type: "Tiles", address, circuit: m }
      // The entry is written once the first drawing can be made, unless a press or a move of the history wrote another.
      const asked = location.href
      if (drawing === null) await spec.ready?.()
      if (location.href === asked) enter("replaceState", before, front, address)
      const made = go(fresh)
      putRight()
      return made
    }

    // Home over the windows is taken away by Escape, and where Home comes to stand beside them nothing stays over them.
    const shut = (): Promise<void> => step(m => (frontOf(history.state) === HOME ? m.pressed({ type: "Home" }) : null))
    const putRight = (): void => void (beside() && shut())
    window.addEventListener("keydown", k => {
      if (k.key === "Escape" && !k.defaultPrevented) void shut()
    })
    // ↑ and ↓ that no action took scroll the page in focus also while the keyboard is outside its tile, on nothing or on the
    // line, where a browser would scroll nothing. One page alone is the document's scroll, which is the browser's.
    window.addEventListener("keydown", k => {
      const down = k.key === "ArrowDown"
      if ((!down && k.key !== "ArrowUp") || k.defaultPrevented || k.ctrlKey || k.metaKey || k.altKey || k.shiftKey) return
      const at = document.activeElement
      if (at !== document.body && at?.closest(`.${names.of("bottom")}`) == null) return
      const t = live.find(t => t.page === inFocus())
      if (t === undefined || lone() || frontOf(history.state) === HOME) return
      k.preventDefault()
      t.root.scrollBy({ top: down ? ARROW : -ARROW })
    })
    // The host puts each page that it still holds back where it stood, and one that Back or Forward mounts again opens at its top. The
    // browser's own restoration comes after the host's, and would undo the room that a page makes at its head for a
    // sentence (`floor.ts`).
    history.scrollRestoration = "manual"
    window.addEventListener("popstate", () => {
      if (coming === null) return void arrive(false)
      const { pop } = coming
      coming = null
      if (state.type === "Tiles") {
        const before = beforeOf(history.state)
        const front = frontOf(history.state)
        enter("replaceState", before, front, state.circuit.arrives(state.address, before, front))
      }
      pop()
    })

    // Draws what the circuit says now. `fresh` mounts every page again, and the host does not move the document. Any other
    // page mounted to be drawn alone opens at its top, whatever step led to it. Answers the pages drawn anew.
    const go = async (fresh: boolean): Promise<readonly HTMLElement[]> => {
      const mine = ++goes
      going = true
      try {
        return await went(fresh)
      } finally {
        if (mine === goes) {
          going = false
          for (const done of ended.splice(0)) done()
        }
      }
    }

    const went = async (fresh: boolean): Promise<readonly HTMLElement[]> => {
      // Here, where a press, a move of the history and a room that moved draw too: none of them draws before the first.
      if (drawing === null) await spec.ready?.()
      const turn = ++latest
      if (state.type !== "Tiles") return []
      const m = state.circuit
      const next = arrange(m, roomOf())
      const tiles = tilesFor(next.drawing, fresh, next.drawing.keep)
      const { held, made } = tiles
      // The pages to draw are loaded first, so a page left keeps its place until the next can draw. What is loaded already
      // is drawn before the browser draws again. A tile that is on the screen already has no page left to keep, so its
      // page is not waited for: a line let go is let go at once.
      held.forEach(arrives)
      const waiting = made.flatMap(t => (t.mounted.type === "Waiting" ? [{ t, load: t.mounted.load }] : []))
      const loaded = waiting.length === 0 ? [] : await Promise.all(waiting.map(async ({ t, load }) => ({ t, loaded: await load })))
      if (turn !== latest) {
        made.forEach(t => t.layer.remove())
        return []
      }
      const turned = take(tiles)
      // Arranged again as it is drawn, for the room its pages were chosen for: a room that moved meanwhile is the observer's
      // to draw.
      draw(commit(arrange(m, next.room)))
      turned.forEach(heard)
      // Freeing the pages left is a long task of its own; each page drawn takes a task of its own after it.
      for (const { t, loaded: page } of loaded) {
        await new Promise<void>(done => soon.run(done))
        if (turn !== latest) return []
        settle(t, page)
      }
      if (!fresh && lone() && made.length > 0) window.scrollTo(0, 0)
      moved()
      return made.map(t => t.root)
    }

    // The room moved: the window, the open panel, the gutters.
    const resized = async (): Promise<void> => {
      if (state.type !== "Tiles") return
      const now = roomOf()
      if (now.w !== room.w || now.h !== room.h || now.home !== room.home) await go(false)
    }

    let sizing = 0
    const resize = (): void => {
      if (sizing !== 0) return
      sizing = requestAnimationFrame(() => {
        sizing = 0
        void resized()
      })
    }
    const sizes = new ResizeObserver(resize)
    for (const e of [view, ...around]) sizes.observe(e)
    window.addEventListener("resize", resize)
    window.addEventListener("resize", putRight)

    return {
      arrive,
      step: did => step(did, true),
      press: lead,
      open: page => lead({ type: "Open", page }),
      idle,
      goes: () => goes,
      pages: () => (state.type === "Tiles" ? (drawing?.open ?? []) : []),
      named: () => void (drawing !== null && mark(marked(drawing))),
      forget: of => {
        drop(live.filter(t => t.shown === "Hidden" && of(t.leaf)))
        counted()
      },
      destroy: () => {
        unheard()
        latest += 1
        state = { type: "Waiting" }
        unmount()
        view.replaceChildren()
      },
    }
  }
}
export default tiles
