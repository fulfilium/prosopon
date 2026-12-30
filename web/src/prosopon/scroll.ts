// A page's scroll box as the runtime keeps it: who last moved it and where the reader is (`Local::Scroll`), the moves a
// page asks for (`Effect::Scroll`), the room beneath the end that a page reserves (`data-room`), and the end of the talk
// that a page shows (`role="log"`).
//
// A reader holds one place on the page, and only the reader moves it. With the end of a talk in view, that end is the
// place, so a message that comes there comes into view. Otherwise the place is what `still.ts` and the browser's anchoring
// keep, and a message that comes is told as news.

import type { Scroll } from "../wire/generated/viewtree"
import names from "./names"

export namespace scroll {
  export type Place = "bottom" | "above"
  export type Mover = "reader" | "page"
  export type Scrolled = { readonly by: Mover; readonly at: Place }

  // Who moved the box is read from the reader's input, never from the scroll: the box also moves when a page places
  // something, when its content shrinks, and when the browser anchors it. A scroll within READER_FRAMES drawn frames of a
  // wheel, touch, scroll key or press on the scrollbar is the reader's, and so is every scroll following one without a
  // pause (a fling). Frames, not milliseconds: a busy page hears the wheel and the scroll it made long apart in time and
  // one frame apart in frames.
  const READER_FRAMES = 36
  const KEYS = new Set(["PageUp", "PageDown", "ArrowUp", "ArrowDown", "Home", "End", " "])

  // The page's last move, when it was to a node's top: kept while the room is held and no reader's input came after `at`,
  // and while the body is `resized`; `y` is where on the box the node stood when last placed. Or the end of the talk
  // `log`, `y` above the end of what the box shows: held from when the reader has it in view until they scroll it away.
  type Placed =
    | { readonly type: "Elsewhere" }
    | { readonly type: "Top"; readonly root: Element; readonly field: string; readonly at: number; readonly y: number }
    | { readonly type: "End"; readonly log: Element; readonly y: number }
  const ELSEWHERE: Placed = { type: "Elsewhere" }

  type Box = {
    readonly box: Element
    readerAt: number
    readerFrames: number
    readerToken: number
    room: number
    last: Scrolled
    placed: Placed
    readonly resized: ResizeObserver
    readonly ears: Set<() => void>
  }

  const boxes = new WeakMap<Element, Box>()

  const heard = (b: Box): void => {
    const token = ++b.readerToken
    b.readerAt = performance.now()
    b.readerFrames = READER_FRAMES
    const count = (): void => void (b.readerToken === token && --b.readerFrames > 0 && requestAnimationFrame(count))
    requestAnimationFrame(count)
  }

  const forgotten = (b: Box): void => {
    b.readerToken++
    b.readerAt = Number.NEGATIVE_INFINITY
    b.readerFrames = 0
  }

  const page = (box: Element): boolean => box === document.scrollingElement
  const target = (box: Element): EventTarget => (page(box) ? window : box)
  const within = (box: Element): ParentNode => (page(box) ? document : box)
  export const TILE = names.at(".tiled > .tile")
  export const tileOf = (e: Element): HTMLElement | null => e.closest<HTMLElement>(TILE)
  // A box holds what scrolls with it: what stands in a tile is the tile's, and the page's box holds the rest. Only the
  // page's box can see past its own: a hidden tile is out of the document, matches no selector and keeps what it holds.
  const own = (box: Element, what: string): readonly HTMLElement[] => {
    const found = [...within(box).querySelectorAll<HTMLElement>(what)]
    return page(box) ? found.filter(e => tileOf(e) === null) : found
  }
  const roomOf = (box: Element): HTMLElement | null => own(box, "[data-room]")[0] ?? null
  const top = (box: Element): number => (page(box) ? 0 : box.getBoundingClientRect().top)
  // A part of the screen, in the viewport's points.
  export type View = { readonly top: number; readonly bottom: number }
  // The window's height without the on-screen keyboard's, as the higher of its two readings: with the address bar gone Chrome
  // leaves its height out of `clientHeight`, and Safari may take the keyboard off `innerHeight`.
  export const tall = (): number => Math.max(window.innerHeight, document.documentElement.clientHeight)
  // Where the box is.
  export const view = (box: Element): View => (page(box) ? { top: 0, bottom: tall() } : box.getBoundingClientRect())
  const shownAt = (b: Element, n: Element): number => n.getBoundingClientRect().top - top(b)
  const offsetOf = (b: Element, n: Element): number => shownAt(b, n) + b.scrollTop
  // How far the page is scrolled, less the room at its head (`floor.ts`), which is scrolled away as it comes. So a page at
  // its top is at 0, with a sentence over it or without.
  export const at = (box: Element): number => box.scrollTop - published(box, "--head-room")
  // Where a page stood as the reader left it: how far its own top was above the top of its scroll box. So what stands over
  // the page (an application's notice) may come or go while the reader is away, and the line they read is where it was.
  // `Top` is a box at its top, which is put back so: a number there would be less than nothing by what stands over the
  // page, and would scroll past what has come there since.
  export type Stood = "Top" | number
  // A box that is its own page is above its content by what it has scrolled.
  const risen = (page: Element, box: Element): number => (page === box ? box.scrollTop : -shownAt(box, page)) - published(box, "--head-room")
  export const stood = (page: Element, box: Element): Stood => (at(box) <= 0 ? "Top" : risen(page, box))
  export const stand = (page: Element, box: Element, at: Stood): void =>
    box.scrollTo({ top: at === "Top" ? 0 : box.scrollTop + at - risen(page, box), behavior: "instant" })
  const nodeOf = (root: Element, field: string): Element | null => root.querySelector(`[data-field="${CSS.escape(field)}"]`)
  const published = (box: Element, name: "--head" | "--head-room" | "--floor"): number => (box instanceof HTMLElement ? parseFloat(box.style.getPropertyValue(name)) || 0 : 0)
  // How far down the box is covered from its top: by its head (`floor.ts`), and on the page's own box by a header of the
  // application's, as far as that one still shows.
  const covered = (box: Element): number => {
    const header = page(box) ? document.querySelector("body > header")?.getBoundingClientRect().bottom : undefined
    return Math.max(published(box, "--head"), header ?? 0)
  }

  // Where the box shows what it scrolls: under its head, and above what stands at its foot (`floor.ts`).
  export const open = (box: Element): View => {
    const { top, bottom } = view(box)
    return { top: top + covered(box), bottom: bottom - published(box, "--floor") }
  }

  // Measured against the end of what the box shows, never the room, which goes as soon as the hold does.
  const placed = (b: Box): Place => {
    const { scrollTop, scrollHeight, clientHeight } = b.box
    return Math.max(0, scrollHeight - b.room - clientHeight - scrollTop) <= clientHeight ? "bottom" : "above"
  }

  // What stays of a room of height `had`, let go while `seen` of it, from its top to the view's bottom, is in view. So
  // letting a room go never leaves the box shorter than the view and never pulls the reader down.
  export const kept = (had: number, seen: number): number => Math.min(had, Math.max(0, seen))

  // A write that changes nothing is no write, since `floor.ts` reads the page again after each one it hears. A `height`
  // reads back as written while it is whole: a long fraction comes back shorter. `toggleAttribute` keeps the rule itself.
  // Answers whether it wrote.
  export const set = (e: HTMLElement, name: string, px: number): boolean => {
    const changed = e.style.getPropertyValue(name) !== `${px}px`
    if (changed) e.style.setProperty(name, `${px}px`)
    return changed
  }
  const sized = (room: HTMLElement, px: number): void => (set(room, "height", px), void room.toggleAttribute("hidden", px === 0))

  // A window's height while a page reserves it; otherwise what is `kept`.
  // A room not held only shrinks, so one already gone stays gone without reading the layout: a step's patches are then
  // laid out once, by the browser's frame, and not forced by this.
  const reserve = (b: Box): void => {
    const room = roomOf(b.box)
    if (room === null) return void (b.placed.type === "Top" && elsewhere(b), (b.room = 0))
    const held = room.dataset["room"] === "held"
    // A place outlives neither its room nor its page: a root out of the document is a page left, or a tile hidden, whose
    // page is put back where it stood when it is drawn again, not placed.
    if (held ? b.placed.type === "Top" && !b.placed.root.isConnected : b.placed.type === "Top") elsewhere(b)
    if (!held && b.room === 0) return sized(room, 0)
    const height = b.box.clientHeight
    const shown = room.hidden ? 0 : offsetOf(b.box, room)
    const next = held ? height : Math.ceil(kept(b.room, b.box.scrollTop + height - shown))
    b.room = next
    sized(room, next)
    // Anchoring misses a sticky header that grows, and a node above that leaves as the anchor is drawn again.
    const p = b.placed
    if (held && p.type === "Top" && b.readerAt < p.at) toTop(b, p.root, p.field, p.at)
  }

  const elsewhere = (b: Box): void => {
    b.resized.disconnect()
    b.placed = ELSEWHERE
  }

  // Writes only a box away from its place, so the same layout changes nothing; the box scrolls by whole pixels.
  const toTop = (b: Box, root: Element, field: string, at: number): void => {
    const node = nodeOf(root, field)
    if (node === null) return
    if (b.placed.type === "End") elsewhere(b)
    if (b.placed.type === "Elsewhere" && page(b.box)) b.resized.observe(document.body)
    const shown = shownAt(b.box, node)
    const from = b.box.scrollTop
    if (Math.abs(shown - covered(b.box)) >= 1) b.box.scrollTop += shown - covered(b.box)
    b.placed = { type: "Top", root, field, at, y: shown - (b.box.scrollTop - from) }
  }

  // The talk a box shows. One that shows several, as a page of examples does, has no end of its own; nor has one that
  // reserves a room, since its page says itself what stands where.
  const talkOf = (box: Element): Element | undefined => {
    const logs = own(box, '[role="log"]')
    return logs.length === 1 && roomOf(box)?.dataset["room"] !== "held" ? logs[0] : undefined
  }

  // The messages a talk had when it was last measured: its first and last, how high the last was and how high all of them
  // were, and how many of them are the reader's own.
  type Said = { readonly first: Element; readonly last: Element; readonly height: number; readonly all: number; readonly mine: number }
  const saids = new WeakMap<Element, Said>()
  const saidOf = (log: Element): Said | undefined => {
    const rows = log.querySelector(":scope > ul")
    const [first, last] = [rows?.firstElementChild, rows?.lastElementChild]
    if (!first || !last) return undefined
    const [height, all] = [last, log].map(e => e.getBoundingClientRect().height) as [number, number]
    return { first, last, height, all, mine: log.getElementsByClassName(names.of("mine")).length }
  }

  // How far the box may go down after a held end: until the message that came, or the last one that grew, begins at the
  // top. A reader who is past the beginning of the one that grows reads at its end, and goes on with it.
  const reachOf = (box: Element, had: Said | undefined, now: Said | undefined): number => {
    const grew = had !== undefined && had.last === now?.last && now.height > had.height
    const came = grew ? had.last : (had?.last.nextElementSibling ?? null)
    if (came === null) return Number.POSITIVE_INFINITY
    const begins = came.getBoundingClientRect().top - open(box).top
    return grew && begins <= -1 ? Number.POSITIVE_INFINITY : Math.max(0, begins)
  }

  // How far the talk's end is above the end of what the box shows.
  const above = (box: Element, log: Element): number => open(box).bottom - log.getBoundingClientRect().bottom

  const drawn = (log: Element): boolean => log.getClientRects().length > 0

  // The end of the talk the box shows, or else the end of the box.
  const toEnd = (b: Box): void => {
    forgotten(b)
    elsewhere(b)
    const log = talkOf(b.box)
    if (log === undefined || !drawn(log)) b.box.scrollTop = b.box.scrollHeight
    else b.box.scrollTop -= above(b.box, log) - parseFloat(getComputedStyle(log).scrollMarginBottom)
  }

  // Puts a held end back where it stood, as far as `reachOf` lets it, and takes hold of one that is in view. A talk seen
  // for the first time opens at its end.
  const hold = (b: Box): void => {
    if (b.placed.type === "Top") return
    const log = talkOf(b.box)
    if (b.placed.type === "End" && b.placed.log !== log) elsewhere(b)
    if (log === undefined || !drawn(log)) return
    const said = saidOf(log)
    if (b.placed.type === "End") {
      const by = Math.min(b.placed.y - above(b.box, log), reachOf(b.box, saids.get(log), said))
      if (Math.abs(by) >= 1) b.box.scrollTop += by
    }
    if (said !== undefined && !saids.has(log)) toEnd(b)
    if (said === undefined) saids.delete(log)
    else saids.set(log, said)
    const y = above(b.box, log)
    const { top, bottom } = open(b.box)
    const inView = said !== undefined && y > -1 && y < bottom - top
    if (!inView) return elsewhere(b)
    if (b.placed.type === "End") return
    b.resized.observe(log)
    b.placed = { type: "End", log, y }
  }

  const fit = (b: Box): void => (reserve(b), hold(b))

  // One listener for every box, so none on `window` holds a box after its page is gone; a scroll key moves the box
  // around the key's target, or the document's.
  let listening = false
  const keyed = (): void => {
    if (listening) return
    listening = true
    window.addEventListener("keydown", e => {
      const t = e.target
      if (!KEYS.has(e.key) || (t instanceof HTMLElement && t.closest("input, textarea, select, [contenteditable]") !== null)) return
      for (let n = t instanceof Element ? t : null; n !== null; n = n.parentElement) {
        const b = boxes.get(n)
        if (b !== undefined) heard(b)
      }
      const doc = document.scrollingElement
      const b = doc === null ? undefined : boxes.get(doc)
      if (b !== undefined) heard(b)
    })
  }

  const of_ = (box: Element): Box => {
    const known = boxes.get(box)
    if (known !== undefined) return known
    const b: Box = {
      box,
      readerAt: Number.NEGATIVE_INFINITY,
      readerFrames: 0,
      readerToken: 0,
      room: 0,
      last: { by: "page", at: "bottom" },
      placed: ELSEWHERE,
      resized: new ResizeObserver(() => fit(b)),
      ears: new Set(),
    }
    const read = (): void => heard(b)
    const on = target(box)
    on.addEventListener("wheel", read, { passive: true })
    on.addEventListener("touchmove", read, { passive: true })
    on.addEventListener("pointerdown", e => (e.target === box ? read() : undefined), { passive: true })
    keyed()
    on.addEventListener("scroll", () => {
      const by: Mover = b.readerFrames > 0 ? "reader" : "page"
      if (by === "reader") read()
      // A scroll that leaves the node where it stood on the box is the browser anchoring it; one that moves it is the
      // reader's, a focus's or a find's, and ends the hold. What anchoring misses moves the node without a scroll.
      const p = b.placed
      const node = p.type === "Top" ? nodeOf(p.root, p.field) : null
      if (p.type === "Top" && node !== null && Math.abs(shownAt(box, node) - p.y) >= 1) elsewhere(b)
      if (p.type === "End" && drawn(p.log) && Math.abs(above(box, p.log) - p.y) >= 1) elsewhere(b)
      fit(b)
      b.last = { by, at: placed(b) }
      b.ears.forEach(f => f())
    }, { passive: true })
    boxes.set(box, b)
    return b
  }

  // Where the reader is, and a way to hear it move.
  export type Watched = { readonly now: () => Scrolled; readonly hear: (moved: () => void) => () => void }
  export const of = (box: Element): Watched => {
    const b = of_(box)
    return { now: () => b.last, hear: f => (b.ears.add(f), () => void b.ears.delete(f)) }
  }

  // Whose a step is: a press or a word typed on the page, or what the page was told.
  export type Cause = "Press" | "Told"

  // After a step's patches. A message the reader sends shows the end. One that comes to a held end or grows there comes
  // into view, up to its beginning when it is higher than the box. What a press opens or shuts in a message leaves the
  // page where it is. Answers whether the reader sent one: they have then left the place that rows waited for.
  export const settle = (box: Element, cause: Cause): boolean => {
    const b = of_(box)
    reserve(b)
    const log = talkOf(box)
    const had = log === undefined ? undefined : saids.get(log)
    const now = log === undefined ? undefined : saidOf(log)
    if (b.placed.type === "Top" || log === undefined || had === undefined || now === undefined) return (hold(b), false)
    if (!log.contains(had.first) && !log.contains(had.last)) return (saids.delete(log), hold(b), false) // another talk
    // Earlier messages that a press brings stand before the first.
    if (cause === "Press" && now.first === had.first && now.mine > had.mine) return (toEnd(b), hold(b), true)
    if (cause === "Press" && now.first === had.first && now.last === had.last && Math.abs(now.all - had.all) >= 1) elsewhere(b)
    hold(b)
    return false
  }

  // After what stands at the box's foot, or the box itself, changed its height.
  export const refit = (box: Element): void => fit(of_(box))

  // Whether the reader holds the end of a talk.
  export const ended = (box: Element): boolean => of_(box).placed.type === "End"

  // Whether the box holds its end or a field, so that its own hold places it after patches.
  export const holds = (box: Element): boolean => of_(box).placed.type !== "Elsewhere"

  // Read before a step's patches; `keep` restores it after them.
  export type Anchor = { readonly box: Element; readonly fromEnd: number }
  export const anchor = (box: Element): Anchor => ({ box, fromEnd: box.scrollHeight - box.scrollTop })

  // A page's move is the page's: it ends the run of scrolls counted as the reader's for following one.
  export const keep = (p: Anchor): void => {
    forgotten(of_(p.box))
    p.box.scrollTop = p.box.scrollHeight - p.fromEnd
  }

  // Puts a node in view for a press that asked for it; one that is wholly in view moves nothing.
  export const reach = (box: Element, node: Element): void => {
    const [seen, at] = [open(box), node.getBoundingClientRect()]
    if (at.top >= seen.top && at.bottom <= seen.bottom) return
    const b = of_(box)
    forgotten(b)
    elsewhere(b)
    node.scrollIntoView({ block: "center" })
  }

  // Next frame, and only if the reader has not moved the box since: the compositor may be scrolling for a wheel the page
  // has not heard yet. `Keep` is `run.start`'s.
  export const move = (box: Element, root: Element, to: Exclude<Scroll, { readonly type: "Keep" }>): void => {
    const b = of_(box)
    const asked = performance.now()
    requestAnimationFrame(() => {
      if (b.readerAt >= asked) return
      forgotten(b)
      elsewhere(b)
      fit(b)
      switch (to.type) {
        case "End":
          return (toEnd(b), hold(b))
        case "Top":
          return toTop(b, root, to.field, performance.now())
        case "Into":
          return nodeOf(root, to.field)?.scrollIntoView({ block: "center" })
      }
    })
  }
}
export default scroll
