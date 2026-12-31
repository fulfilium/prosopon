// The browser host of tiles (`crates/tiles`, drawn by `crates/tileshost`). `draw` makes the DOM equal to the application's
// drawing, writing a style or a row's crumbs only where they differ. The host reads only the room the tiles stand in.
// Every act on the desk goes through the application's circuit: a link followed in a tile and its page's request are
// requests from that tile, which the circuit answers with an address to go to (`go`), and a divider's drag, tap and keys
// pull its line. No address holds a line, so a pull moves no address and Back moves no line.
//
// A page keeps running while the desk holds its leaf, drawn or behind (`Drawing.behind`): hidden, its element is out of the
// document (`placing`), keeping what was typed in it, and where its scroller stood is put back when it is drawn again. The
// host lets a page go when its leaf leaves the desk, or when more than the drawing's bound are hidden, the one drawn
// longest ago first (`tiles::kept`); opened again, it is mounted again from its leaf.
//
// What the application supplies is `Spec`: how to start its circuit, how to load a page into a tile, how to write a row's
// crumbs, and how a link in a tile is followed. The host names no page, route or store.

import type { App, Area, Closes, Crumbs, Drawing, Drawn, Line, Opens, Pull } from "../wire/generated/tileshost"
import names from "./names"
import placing from "./placing"
import scroll from "./scroll"
import soon from "./soon"

export namespace tiles {
  export type Shown = "Drawn" | "Hidden"
  export type Navigate = { readonly type: "Push" | "Replace"; readonly url: string }

  // The room the tiles stand in, in pixels at the 16px root.
  export type Room = { readonly w: number; readonly h: number }

  // The application's program, as the host steps it. Each call that moves the drawing is answered by `drawing`.
  export type Circuit<L> = {
    // The address moved to `url`.
    readonly changed: (url: string) => void
    readonly room: (room: Room) => void
    // The drawing while a person holds the divider between the tiles keyed `before` and `after` where `by` takes it: nothing
    // is kept. Then it is let go there, and `pull` keeps it.
    readonly pulling: (before: number, after: number, by: Pull) => Drawing<L>
    readonly pull: (before: number, after: number, by: Pull) => void
    // A request to move the address, from the tile keyed `from`, or from outside every tile where there is none.
    readonly requested: (from: number | null, to: Navigate) => void
    readonly drawing: () => Drawing<L>
  }

  // A page mounted in a tile.
  export type Mounted = { readonly destroy: () => void }

  // Where a page stands in its tile, which its application says to it: how its leaf opens other pages, what closes the
  // pane it is at the head of, whether it is drawn, and when any of these may have moved.
  export type Place<L> = {
    readonly opens: () => Opens
    readonly closes: () => Closes<L> | null
    readonly shown: () => Shown
    readonly hear: (moved: () => void) => () => void
    readonly request: (to: Navigate) => void
  }

  // What a page is given to mount: the element that scrolls it, its place, and its part of the window's layer, where it
  // draws what it marks as the window's.
  export type Mount<L> = { readonly box: () => Element; readonly place: Place<L>; readonly layer: HTMLElement }

  export type Spec<L, M extends Circuit<L>> = {
    // The circuit, made once, at the first address.
    readonly start: (url: string, room: Room) => Promise<M>
    // The address was read: the application takes what it needs of the circuit (its bar, its focused page).
    readonly arrived: (circuit: M) => void
    // The tiles moved or were drawn again.
    readonly moved: () => void
    // `tiles::running_kept`, in and out as JSON.
    readonly kept: (json: string) => string
    // A page's loader: answers how to draw it once it is loaded. Every page of a drawing is loaded before any is mounted.
    readonly load: (leaf: L, mount: Mount<L>) => Promise<(root: HTMLElement) => Mounted> | ((root: HTMLElement) => Mounted)
    // The elements of a row's crumbs.
    readonly crumbs: (row: Crumbs<L>) => readonly HTMLElement[]
    // `open(href, e)` is called for each link followed in `on` (a tile or its layer).
    readonly links: (on: HTMLElement, open: (href: string, e: Event) => void) => void
    // The side of a tap target in px, which a divider's handle is.
    readonly tap: number
    readonly words: { readonly crumbs: string; readonly divider: string }
  }

  export type Host<L> = {
    // The address moved. `fresh` mounts every page again (a switch of what they show); `again` (Back, Forward, a
    // resize) leaves a page drawn alone where the log puts it rather than at its top. Answers the pages drawn anew.
    readonly go: (to: string, fresh: boolean, again: boolean) => Promise<readonly HTMLElement[]>
    // Once no move of the address is in flight, `tell` the circuit something, and draw what it answers.
    readonly settle: (tell: () => void) => Promise<void>
    // Resolves once no move of the address is in flight: a press reads the drawing it acts on after it.
    readonly idle: () => Promise<void>
    // How many gos have begun: a caller that waited for its own sees whether another began since.
    readonly goes: () => number
    // The applications, as the drawing on screen has them; none before the first.
    readonly apps: () => readonly App<L>[]
    readonly drawn: () => readonly L[]
    // Lets go the hidden pages of the leaves `of` names: a page drawn again would show what it was made from.
    readonly forget: (of: (leaf: L) => boolean) => void
    // A link followed or an open asked outside every tile.
    readonly request: (to: Navigate) => void
    // Where a page drawn over the tiles stands: it opens over them, is always drawn, and is let go by nobody.
    readonly over: Place<L>
    // `said` alone, until the address moves.
    readonly failed: (said: HTMLElement) => void
    readonly destroy: () => void
  }

  // A tile on screen. `key` is the arrangement's id of the leaf it draws now: an address read again mints new ids,
  // and a live tile drawing the same leaf is kept under the new.
  type Tile<L> = {
    key: number
    leaf: L
    opens: Opens
    closes: Closes<L> | null
    shown: Shown
    // When it was last drawn, by the host's count of drawings; where its page stood as it was hidden, and what in
    // it had the keyboard.
    seen: number
    y: scroll.Stood
    focused: Element | null
    // The tile's element, which its page draws into, and its part of the window's layer: never inside the tile, which is
    // a query container, and older engines make such an element the containing block of its fixed children.
    readonly root: HTMLElement
    readonly layer: HTMLElement
    readonly heard: Set<() => void>
    // Made and waiting for its turn to mount, or mounted; a page whose turn was overtaken is never mounted.
    mounted: { readonly type: "Waiting" } | { readonly type: "Mounted"; readonly page: Mounted }
    placed: placing.Style
    // What the person last pressed in it: a click or a tap, which focuses nothing in every browser.
    pressed: Element | null
  }

  // An element of the lines' layer, and what it lets go of as it is removed.
  type Made = { readonly root: HTMLElement; readonly gone: () => void }
  type Mark = Made & { placed: placing.Style; drew: string }
  // A mark the drawing names: `drew` is what `fill` writes, compared before it is written again.
  type Want = { readonly key: string; readonly rect: Area; readonly drew: string; readonly make: () => Made; readonly fill: (e: HTMLElement) => void }

  // Nothing drawn yet; the tiles of an address; or a page that could not load, drawn alone until the address moves.
  type State<M> = { readonly type: "Waiting" } | { readonly type: "Tiles"; readonly address: string; readonly circuit: M } | { readonly type: "Failed" }

  // What the host tells `tiles::running_kept` of a page it runs, and what it gets back, as in `crates/tiles/src/running.rs`.
  type Running = { readonly type: "Waiting" } | { readonly type: "Mounted"; readonly key: number; readonly page: string; readonly seen: number }
  type Fate = { readonly type: "Drawn" | "Hidden"; readonly at: number } | { readonly type: "Gone" }
  type Held<T, W> = ReadonlyMap<number, { readonly tile: T; readonly leaf: W }>
  type Kept<T, L> = { readonly drawn: Held<T, Drawn<L>>; readonly hidden: Held<T, { readonly key: number; readonly leaf: L }>; readonly gone: readonly T[] }

  const element = (tag: string, attributes: Readonly<Record<string, string>>): HTMLElement => {
    const e = document.createElement(tag)
    for (const [name, value] of Object.entries(attributes)) e.setAttribute(name, value)
    return e
  }

  // A leaf's identity for the pages the host keeps: leaves are data, so the same data is the same page.
  const pageOf = <L>(leaf: L): string => JSON.stringify(leaf)

  // The pages a drawing draws, which a drawing of the same pages need not mount.
  const pagesOf = <L>(x: Drawing<L> | null): string => JSON.stringify(x?.tiles.map(t => [t.key, t.leaf]) ?? [])

  const restyle = (e: HTMLElement, was: placing.Style, style: placing.Style): placing.Style => {
    // An element that stops being placed, hidden or alone, keeps nothing that was written on it for that place.
    const leaves = was.left !== "" && style.left === ""
    if (leaves) e.removeAttribute("style")
    const had = leaves ? placing.UNPLACED : was
    for (const name of placing.PLACING) if (style[name] !== had[name]) e.style.setProperty(name, style[name])
    return style
  }

  // What each key does with the divider that has the keyboard.
  const KEYS: Readonly<Record<string, Pull>> = {
    ArrowLeft: { type: "Back" },
    ArrowUp: { type: "Back" },
    ArrowRight: { type: "On" },
    ArrowDown: { type: "On" },
    Home: { type: "Start" },
    End: { type: "End" },
  }

  const rem = (): number => parseFloat(getComputedStyle(document.documentElement).fontSize)

  export const install = <L, M extends Circuit<L>>(view: HTMLElement, layers: HTMLElement, spec: Spec<L, M>): Host<L> => {
    const { moved, links, words } = spec
    let live: Tile<L>[] = []
    let drawing: Drawing<L> | null = null
    // The pages of the last drawing kept. One drawn while a divider is held may have others; they are mounted when it is
    // let go.
    let pages = pagesOf(null)
    let room: Room = { w: 0, h: 0 }
    // The circuit, made at the first address, which every other act on it follows.
    let opening: (url: string) => void = () => {}
    const opened: Promise<M> = new Promise<string>(done => (opening = done)).then(url => spec.start(url, roomOf()))
    let state: State<M> = { type: "Waiting" }
    let latest = 0
    let drawings = 0
    const lines = element("div", { class: names.of("tilelines") })
    const marks = new Map<string, Mark>()
    // Each divider's element's line now, which its drag, tap and keys read.
    const dividers = new Map<HTMLElement, Line>()

    // The room in pixels at the 16px root, floored as a media query compares: a person's larger text moves the
    // arrangement the way `rem` moves CSS.
    // `view`'s box, read unrounded and multiplied before it is divided (at a zoom of 110% a room of 959.82 px is not 960),
    // as if the document had no classic scrollbar. One tile alone may scroll the document and tiles together never do,
    // so this is the room tiles together get, and the tiles a window draws never hang on whether its document scrolls.
    function roomOf(): Room {
      const bar = window.innerWidth - document.documentElement.clientWidth
      return { w: Math.floor(((view.getBoundingClientRect().width + bar) * 16) / rem()), h: Math.floor((window.innerHeight * 16) / rem()) }
    }

    // The count of pages running, drawn and kept, on `view`: written only when it moves, so a drawing that changes
    // nothing writes nothing.
    const counted = (): void => {
      const n = String(live.length)
      if (view.dataset["running"] !== n) view.dataset["running"] = n
    }
    const lone = (): boolean => drawing?.scroll !== "Tiles"
    const page_ = (): Element => document.scrollingElement ?? document.documentElement
    const box = (t: Tile<L>) => (): Element => (lone() && t.shown === "Drawn" ? page_() : t.root)

    const tell = (t: Tile<L>, { opens, closes }: Drawn<L>): void => {
      if (t.opens === opens && JSON.stringify(t.closes) === JSON.stringify(closes)) return
      t.opens = opens
      t.closes = closes
      t.heard.forEach(f => f())
    }

    const at = (r: Area): placing.Style => (lone() ? placing.UNPLACED : placing.rectStyle(room, r))

    // A tile's place, and where its page stands inside it as padding in rem: none, for every page that flows.
    const tileOf = (d: Drawn<L>): placing.Tile => ({ id: d.key, rect: d.rect, fill: d.fill })
    const placeOf = (d: Drawn<L>): placing.Style => ({ ...at(d.rect), padding: placing.inset(tileOf(d), 16) })

    const unmark = (m: Mark): void => (m.root.remove(), m.gone())
    const mark = (want: readonly Want[]): void => {
      const named = new Set(want.map(w => w.key))
      for (const [k, m] of marks) if (!named.has(k)) (unmark(m), marks.delete(k))
      want.forEach(({ key, rect, drew, make, fill }, i) => {
        const m = marks.get(key) ?? { ...make(), placed: placing.UNPLACED, drew: "" }
        marks.set(key, m)
        m.placed = restyle(m.root, m.placed, at(rect))
        if (m.drew !== drew) (fill(m.root), (m.drew = drew))
        if (lines.children[i] !== m.root) lines.insertBefore(m.root, lines.children[i] ?? null)
      })
    }

    // What stands still in a tile whose scroller changes, which the person sees: what they last pressed in it while it is
    // on screen (the row clicked), else the element crossing the top of what the tile shows, else its page. What stands at
    // the foot (`floor`) does not move with the page, so it holds nothing still.
    const anchor = (t: Tile<L>): Element => {
      const box = t.root.getBoundingClientRect()
      const shown = (e: Element): boolean => {
        const r = e.getBoundingClientRect()
        return r.bottom > Math.max(box.top, 0) && r.top < Math.min(box.bottom, window.innerHeight)
      }
      const moves = (e: Element): boolean => e.isConnected && t.root.contains(e) && e.closest("[data-foot]") === null
      if (t.pressed !== null && moves(t.pressed) && shown(t.pressed)) return t.pressed
      const top = document.elementsFromPoint(box.left + box.width / 2, Math.max(box.top, 0) + 1).find(e => e !== t.root && t.root.contains(e))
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

    type Stood = { readonly at: Element; readonly top: number; readonly edge: number; readonly scrolled: number }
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

    // Makes the DOM the drawing's. A kept tile whose scroller changes (alone, it scrolls the document; beside another, it
    // scrolls itself) is restored to where it stood, though the page reflows to its new width. A tile hidden keeps where
    // its scroller stood, and stands there again when it is drawn again.
    const draw = ([was, next]: readonly [Drawing<L>["scroll"], Drawing<L>]): void => {
      drawings += 1
      const turns = was !== next.scroll
      const drawn = (t: Tile<L>): Drawn<L> | undefined => next.tiles.find(x => x.key === t.key)
      const behind = (t: Tile<L>): boolean => next.behind.some(x => x.key === t.key)
      const stood = new Map(turns ? live.filter(t => t.root.isConnected && t.shown === "Drawn" && drawn(t) !== undefined).map(t => [t, standing(t, was === "Document")]) : [])
      // Those going behind are told first, before this drawing changes the layout.
      for (const t of live)
        if (behind(t)) {
          if (t.shown === "Drawn") {
            t.y = scroll.stood(t.root, was === "Document" ? page_() : t.root)
            t.focused = document.activeElement !== null && t.root.contains(document.activeElement) ? document.activeElement : null
          }
          if (show(t, "Hidden")) heard(t)
        }
      const back = live.filter(t => t.shown === "Hidden" && drawn(t) !== undefined)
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
        tell(t, d)
      }
      mark([
        ...next.rows.map(
          (r: Crumbs<L>): Want => ({
            key: `row ${r.node.join(".")}`,
            rect: r.rect,
            drew: JSON.stringify(r.crumbs),
            make: () => ({ root: element("nav", { class: names.of("crumbs"), "aria-label": words.crumbs }), gone: () => {} }),
            fill: e => e.replaceChildren(...spec.crumbs(r)),
          }),
        ),
        ...next.dividers.map(
          (l: Line): Want => ({
            key: `line ${l.node.join(".")} ${l.before}`,
            rect: l.rect,
            drew: `${l.axis} ${l.at} ${l.from} ${l.to} ${l.told}`,
            make: divider,
            fill: e => {
              dividers.set(e, l)
              e.setAttribute("data-axis", l.axis)
              e.setAttribute("aria-orientation", l.axis === "Across" ? "vertical" : "horizontal")
              e.setAttribute("aria-valuemin", String(l.from))
              e.setAttribute("aria-valuemax", String(l.to))
              e.setAttribute("aria-valuenow", String(l.at))
              e.setAttribute("aria-valuetext", l.told)
              e.toggleAttribute("data-fixed", l.from === l.to)
            },
          }),
        ),
      ])
      for (const [e, l] of dividers) {
        const now = next.dividers.find(x => x.node.join(".") === l.node.join(".") && x.before === l.before)
        if (now === undefined) dividers.delete(e)
        else dividers.set(e, now)
      }
      // The lines' layer stands after the tiles, above them, so a divider's handle is taken where it reaches over a tile's edge;
      // one tile alone flows, and its crumb row stands above it. A hidden tile's element is out of the document, so nothing
      // that reads the document meets it.
      const roots = new Map(live.map(t => [t.key, t.root]))
      const mine = new Set<Element>(roots.values())
      for (const n of [...view.children]) if (n !== lines && !mine.has(n)) n.remove()
      const attached = [...view.children].filter((n): n is HTMLElement => n instanceof HTMLElement && mine.has(n))
      const { edits } = placing.place(next.tiles.map(tileOf), roots, attached, lone() ? null : lines)
      // The removes come first, so the lines' layer is placed among the tiles that stay and is never moved by a hidden one.
      for (const e of edits) if (e.type === "Remove") e.e.remove()
      if (lone() && view.firstElementChild !== lines) view.prepend(lines)
      if (!lone() && view.lastElementChild !== lines) view.appendChild(lines)
      for (const e of edits) if (e.type === "Insert") view.insertBefore(e.e, e.before)
      for (const [t, was] of stood) restore(t, was)
      for (const t of back) scroll.stand(t.root, box(t)(), t.y)
      // Told drawn once in the document, a page does what waited (a focus it asked for among it); then what had the
      // keyboard is put back, only where nothing on screen holds it.
      back.forEach(heard)
      for (const t of back) {
        const free = document.activeElement === null || document.activeElement === document.body
        if (free && t.focused instanceof HTMLElement && t.root.contains(t.focused)) t.focused.focus({ preventScroll: true })
      }
      counted()
    }

    const request = async (from: number | null, to: Navigate): Promise<void> => (await opened).requested(from, to)

    const newTile = (d: Drawn<L>): Tile<L> => {
      const t: Tile<L> = {
        key: d.key,
        leaf: d.leaf,
        opens: d.opens,
        closes: d.closes,
        shown: "Drawn",
        seen: drawings,
        y: "Top",
        focused: null,
        root: element("div", { class: names.of("tile") }),
        layer: element("div", { class: names.of("tilelayer") }),
        heard: new Set(),
        mounted: { type: "Waiting" },
        placed: placing.UNPLACED,
        pressed: null,
      }
      t.root.addEventListener("pointerdown", e => void (t.pressed = e.target instanceof Element ? e.target : null), { passive: true })
      for (const on of [t.root, t.layer])
        links(on, (href, e) => {
          e.preventDefault()
          void request(t.key, { type: "Push", url: href })
        })
      layers.appendChild(t.layer)
      return t
    }

    const leave = (t: Tile<L>): void => {
      if (t.mounted.type === "Mounted") t.mounted.page.destroy()
      t.layer.remove()
    }

    const placeFor = (t: Tile<L>): Place<L> => ({
      opens: () => t.opens,
      closes: () => t.closes,
      shown: () => t.shown,
      hear: moved => (t.heard.add(moved), () => void t.heard.delete(moved)),
      request: to => void request(t.key, to),
    })

    const pull = (l: Line, by: Pull): void =>
      void settle(() => {
        if (state.type === "Tiles") state.circuit.pull(l.before, l.after, by)
      })

    // A divider. Dragged, its line moves as far as the pointer does, from where it was drawn as the press began; it is
    // kept where it is let go, and Escape, a press the browser takes away or a drawing without the line puts it back. A
    // tap on the handle and the keys step it. Where a line may stop is `tiles::Divider::pulled`'s to say.
    function divider(): Made {
      const e = element("div", { class: names.of("tileline"), role: "separator", tabindex: "0", "aria-label": words.divider })
      // No press; a press not yet moved past a tap's slop, by its pointer, from where it went down, on which line, and
      // whether it went down on the handle; or a drag of the line by its pointer, now `at`. A second finger is not the press.
      type Press =
        | { readonly type: "Up" }
        | { readonly type: "Down"; readonly id: number; readonly x: number; readonly y: number; readonly line: Line; readonly handle: boolean }
        | { readonly type: "Dragging"; readonly id: number; readonly x: number; readonly y: number; readonly line: Line; readonly at: number }
      let press: Press = { type: "Up" }
      const letGo = (): void => {
        press = { type: "Up" }
        e.classList.remove(names.of("dragged"))
        window.removeEventListener("keydown", escape, true)
      }
      const putBack = (): void => {
        const dragging = press.type === "Dragging"
        letGo()
        if (dragging) void settle(() => {})
      }
      const escape = (k: KeyboardEvent): void => {
        if (k.key !== "Escape") return
        k.preventDefault()
        k.stopPropagation()
        putBack()
      }
      // Within the handle, the tap target at the divider's middle.
      const onHandle = (p: PointerEvent): boolean => {
        const r = e.getBoundingClientRect()
        const reach = (rem() * (spec.tap / 16)) / 2
        return Math.abs(p.clientX - (r.left + r.width / 2)) <= reach && Math.abs(p.clientY - (r.top + r.height / 2)) <= reach
      }
      e.addEventListener("pointerdown", p => {
        const line = dividers.get(e)
        if (p.button !== 0 || press.type !== "Up" || line === undefined || line.from === line.to) return
        // No text is selected while the divider is dragged.
        p.preventDefault()
        e.setPointerCapture(p.pointerId)
        press = { type: "Down", id: p.pointerId, x: p.clientX, y: p.clientY, line, handle: onHandle(p) }
        e.classList.add(names.of("dragged"))
        window.addEventListener("keydown", escape, true)
      })
      e.addEventListener("pointermove", p => {
        if (press.type === "Up" || p.pointerId !== press.id) return
        if (press.type === "Down" && Math.hypot(p.clientX - press.x, p.clientY - press.y) <= 4) return
        const { id, x, y, line } = press
        const moved = line.axis === "Across" ? p.clientX - x : p.clientY - y
        const at = Math.round(line.at + (moved * 16) / rem())
        if (press.type === "Dragging" && press.at === at) return
        press = { type: "Dragging", id, x, y, line, at }
        // While pages load for a new address, the drawing on screen is of the desk before it.
        if (going || state.type !== "Tiles") return
        const held = state.circuit.pulling(line.before, line.after, { type: "To", at })
        const was = drawing?.scroll ?? "Document"
        drawing = held
        draw([was, held])
      })
      e.addEventListener("pointerup", p => {
        if (press.type === "Up" || p.pointerId !== press.id) return
        const was = press
        letGo()
        if (was.type === "Dragging") pull(was.line, { type: "To", at: was.at })
        else if (was.handle) pull(was.line, { type: "Round" })
      })
      for (const lost of ["pointercancel", "lostpointercapture"] as const)
        e.addEventListener(lost, p => (press.type !== "Up" && p.pointerId === press.id ? putBack() : undefined))
      e.addEventListener("keydown", k => {
        const l = dividers.get(e)
        const by = KEYS[k.key]
        if (l === undefined || by === undefined) return
        k.preventDefault()
        pull(l, by)
      })
      return { root: e, gone: putBack }
    }

    type Arranged = { readonly room: Room; readonly drawing: Drawing<L> }
    const arrange = (m: M, at: Room): Arranged => {
      m.room(at)
      return { room: at, drawing: m.drawing() }
    }
    // The drawing the DOM is made to, and the address it is of; answers the scroller it had.
    const commit = (a: Arranged): readonly [Drawing<L>["scroll"], Drawing<L>] => {
      const was = drawing?.scroll ?? "Document"
      room = a.room
      drawing = a.drawing
      pages = pagesOf(a.drawing)
      return [was, a.drawing]
    }

    const unmount = (): void => {
      live.forEach(leave)
      live = []
      counted()
      marks.forEach(unmark)
      marks.clear()
      dividers.clear()
    }

    // Which of the pages running `at` keeps (`tiles::running_kept`): each it draws and the `keep` drawn last of those behind,
    // under the leaf each takes; the rest are let go.
    const kept = (running: readonly Tile<L>[], at: Drawing<L>): Kept<Tile<L>, L> => {
      const named = (w: { readonly key: number; readonly leaf: L }) => ({ key: w.key, page: pageOf(w.leaf) })
      const of = (t: Tile<L>): Running => (t.mounted.type === "Mounted" ? { type: "Mounted", key: t.key, page: pageOf(t.leaf), seen: t.seen } : t.mounted)
      const fates: readonly Fate[] = JSON.parse(spec.kept(JSON.stringify({ running: running.map(of), tiles: at.tiles.map(named), behind: at.behind.map(named), keep: at.keep })))
      const drawn = new Map<number, { tile: Tile<L>; leaf: Drawn<L> }>()
      const hidden = new Map<number, { tile: Tile<L>; leaf: { key: number; leaf: L } }>()
      const gone: Tile<L>[] = []
      running.forEach((tile, i) => {
        const f = fates[i]
        const w = f?.type === "Drawn" ? at.tiles[f.at] : undefined
        const b = f?.type === "Hidden" ? at.behind[f.at] : undefined
        if (w !== undefined) drawn.set(w.key, { tile, leaf: w })
        else if (b !== undefined) hidden.set(b.key, { tile, leaf: b })
        else gone.push(tile)
      })
      return { drawn, hidden, gone }
    }

    // Whether the latest go is in flight, and who waits for it to end: the circuit is told only between gos, so a go
    // commits the desk it arranged. A go a later one took over is waited for by nobody.
    let goes = 0
    let going = false
    let ended: (() => void)[] = []
    const idle = (): Promise<void> => (going ? new Promise<void>(done => void ended.push(done)) : Promise.resolve())

    const go = async (to: string, fresh: boolean, again: boolean): Promise<readonly HTMLElement[]> => {
      const mine = ++goes
      going = true
      try {
        return await went(to, fresh, again)
      } finally {
        if (mine === goes) {
          going = false
          for (const done of ended.splice(0)) done()
        }
      }
    }

    // The circuit was told something: once no go is in flight, the same pages are drawn again in place, or the address is
    // shown drawn anew where a page comes or goes.
    const settle = async (told: () => void): Promise<void> => {
      await idle()
      const m = await opened
      // Before the first address the first go reads what is told; a go begun meanwhile is waited for again.
      if (state.type !== "Tiles") return
      if (going) return settle(told)
      told()
      const next = arrange(m, roomOf())
      if (pagesOf(next.drawing) !== pages) void go(state.address, false, true)
      else if (JSON.stringify(next.drawing) !== JSON.stringify(drawing)) {
        draw(commit(next))
        moved()
      }
    }

    const went = async (url: string, fresh: boolean, again: boolean): Promise<readonly HTMLElement[]> => {
      const turn = ++latest
      opening(url)
      const m = await opened
      if (turn !== latest) return []
      if (state.type === "Failed") view.replaceChildren()
      m.changed(url)
      if (turn !== latest) return []
      state = { type: "Tiles", address: url, circuit: m }
      m.room(roomOf())
      spec.arrived(m)
      moved()
      const next = arrange(m, roomOf())
      const k = kept(fresh ? [] : live, next.drawing)
      for (const [key, { tile, leaf }] of [...k.drawn, ...k.hidden]) {
        tile.key = key
        tile.leaf = leaf.leaf
      }
      const made = next.drawing.tiles.filter(w => !k.drawn.has(w.key)).map(newTile)
      const gone = fresh ? live : k.gone
      // The pages to draw are loaded first, so a page left keeps its place until the next can draw.
      const loads = made.map(t => Promise.resolve(spec.load(t.leaf, { box: box(t), place: placeFor(t), layer: t.layer })))
      const draws = await Promise.all(loads)
      if (turn !== latest) {
        made.forEach(t => t.layer.remove())
        return []
      }
      gone.forEach(leave)
      live = [...live.filter(t => !gone.includes(t)), ...made]
      // Arranged again as it is drawn, for the room its tiles were chosen for: a room that moved meanwhile is the observer's
      // to draw.
      draw(commit(arrange(m, next.room)))
      // Freeing the pages left is a long task of its own; each page drawn takes a task of its own after it.
      for (const [i, t] of made.entries()) {
        await new Promise<void>(done => soon.run(done))
        if (turn !== latest) return []
        const mount = draws[i]
        if (mount !== undefined) t.mounted = { type: "Mounted", page: mount(t.root) }
      }
      if (!again && lone() && made.length > 0) window.scrollTo(0, 0)
      moved()
      return made.map(t => t.root)
    }

    // The room moved: the window, the open panel, the gutters. A tile that comes or goes is a page mounted or left,
    // just like a move of the address; otherwise the same tiles are placed again.
    const resized = async (): Promise<void> => {
      // A page that could not load draws no tiles, but the chrome beside it still reads the window.
      if (state.type !== "Tiles") return moved()
      const now = roomOf()
      if (now.w === room.w && now.h === room.h) return
      const next = arrange(await opened, now)
      if (pagesOf(next.drawing) === pages) draw(commit(next))
      else await go(state.address, false, true)
      moved()
    }

    let sizing = 0
    const resize = (): void => {
      if (sizing !== 0) return
      sizing = requestAnimationFrame(() => {
        sizing = 0
        void resized()
      })
    }
    new ResizeObserver(resize).observe(view)
    window.addEventListener("resize", resize)

    return {
      go,
      settle,
      idle,
      goes: () => goes,
      apps: () => (state.type === "Tiles" ? (drawing?.apps ?? []) : []),
      drawn: () => live.filter(t => t.shown === "Drawn").map(t => t.leaf),
      forget: of => {
        const gone = live.filter(t => t.shown === "Hidden" && of(t.leaf))
        gone.forEach(leave)
        live = live.filter(t => !gone.includes(t))
        counted()
      },
      request: to => void request(null, to),
      over: { opens: () => "Over", closes: () => null, shown: () => "Drawn", hear: () => () => {}, request: to => void request(null, to) },
      failed: said => {
        latest += 1
        state = { type: "Failed" }
        unmount()
        view.classList.remove(names.of("tiled"))
        view.replaceChildren(said)
      },
      destroy: () => {
        latest += 1
        state = { type: "Waiting" }
        unmount()
        view.replaceChildren()
      },
    }
  }
}
export default tiles
