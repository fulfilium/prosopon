// The edges of the window. At the foot: what stands there, how high each thing is, and which layer it is in. A page says it where it
// draws the thing, `data-foot="bar|dock|line|sheet|notice"`, and everything else is read off that set. The layers run
// from the bottom up. The phone's keyboard is the lowest, and no page draws it. A thing stands on the layers under its
// own; a sheet covers them instead, so nothing that stands under it lifts it, and a notice stands on the sheet or on what
// it covers, whichever reaches higher.
//
// `watch` publishes seven readings. `--stand`, on each thing, is where its bottom edge is. `--floor`, on the root and on
// each tile that scrolls itself, is the top of what stands there: a row that lies behind it is not in view (`scroll.ts`).
// `--room` is the room the page ends in, so that its last row scrolls clear of the foot. `--foot` is the top of what stays
// at the foot, which is `--floor` without the notice: a sheet at the head ends there (`components.css`).
//
// The head is the same at the top edge: what stays there says `data-head`, and `--head`, on the root and on each tile, is
// how far down the heads reach: their height with their margins, and for one that sticks, where it sticks. A row behind one
// is not in view. `--head-edge` is the same without the margin under the head: a sheet at the head begins there, so no line
// of the page shows between the two.
//
// A head drawn in another head hangs under it and over the page's first lines, such as a sentence that comes by itself.
// `--head-room` is the room the page begins with for it, so that a scroll can answer it: the scroller is scrolled by as
// much as the room changes, so no line of the page moves in the window as it comes or goes, and at the page's top one
// scroll up shows the lines it covers. A scroller that does not scroll gets no room, and what hangs covers the first
// lines while it is there. That is the document of a tiled page, where each tile scrolls itself.
//
// The browser is told both edges by `scroll-padding` (`components.css`) and scrolls a control that takes the focus clear of
// them.
//
// What a reader holds of a page keeps its place above the foot as that changes (`scroll.refit`).
//
// On a tiled page each tile scrolls itself and has its own foot: the things drawn in it, the things outside every tile
// where the tile reaches the window's bottom, and the sheets. The window's foot is every thing, so that what stands
// outside the tiles never covers what stands in one: there a thing of a tile counts as high as it reaches above the
// window's bottom.
//
// A thing drawn outside the tiles can answer something inside one: `answer` says so, and it then stands in that tile.

import names from "./names"
import scroll from "./scroll"
import sources from "./sources"

export namespace floor {
  export const LAYERS = ["keyboard", "bar", "dock", "line", "sheet", "notice"] as const
  export type Layer = (typeof LAYERS)[number]

  const STANDS: Readonly<Record<Layer, "On" | "Over">> = { keyboard: "On", bar: "On", dock: "On", line: "On", sheet: "Over", notice: "On" }

  export type Thing = { readonly layer: Layer; readonly height: number }
  // The height of each layer: its tallest thing, since the things of one layer stand in one place.
  export type Foot = Readonly<Record<Layer, number>>

  export const EMPTY: Foot = { keyboard: 0, bar: 0, dock: 0, line: 0, sheet: 0, notice: 0 }

  export const foot = (things: readonly Thing[]): Foot =>
    things.reduce<Foot>((all, t) => ({ ...all, [t.layer]: Math.max(all[t.layer], t.height) }), EMPTY)

  // The top after one more layer: one that stands on the others adds its height, one that stands over them reaches as far
  // as it is high.
  const on = (top: number, layer: Layer, height: number): number => (STANDS[layer] === "On" ? top + height : Math.max(top, height))

  const reach = (heights: Foot, layers: readonly Layer[]): number => layers.reduce((top, l) => on(top, l, heights[l]), 0)

  // Where a thing of `layer` has its bottom edge.
  export const stand = (heights: Foot, layer: Layer): number =>
    STANDS[layer] === "Over" ? 0 : reach(heights, LAYERS.slice(0, LAYERS.indexOf(layer)))

  // The top of what stands on the page. A sheet is not counted: it lies over the page and ends no part of it.
  export const top = (heights: Foot): number => reach(heights, LAYERS.filter(l => STANDS[l] === "On"))

  // The top of what stays there. A notice comes and goes.
  export const stays = (heights: Foot): number => top({ ...heights, notice: 0 })

  // A tile's things, and how far above the window's bottom it ends.
  export type Tile = { readonly gap: number; readonly things: readonly Thing[] }

  // The keyboard and the sheets lie over the window, whatever tile is under them.
  const covers = (layer: Layer): boolean => layer === "keyboard" || STANDS[layer] === "Over"

  // A tile's own foot, read from the tile's bottom. `outside` are the things that stand outside every tile, the sheets and
  // the keyboard. A tile that reaches the window's bottom holds them all; a tile that ends above it holds only what covers
  // it, which counts for what of it reaches above the gap.
  export const inTile = (outside: readonly Thing[], { gap, things }: Tile): Foot =>
    foot([
      ...things,
      ...outside.flatMap(t =>
        covers(t.layer) ? [{ layer: t.layer, height: Math.max(0, t.height - gap) }] : gap < 1 ? [t] : [],
      ),
    ])

  // The window's foot: `outside` as for `inTile`. After each layer the top is the higher of the window's own things on
  // the top so far and, for each tile whose foot has a thing in that layer, the upper edge of that thing. With no tile it
  // is `foot(outside)`.
  export const across = (outside: readonly Thing[], tiles: readonly Tile[]): Foot => {
    const own = foot(outside)
    const feet = tiles.map(tile => ({ gap: tile.gap, heights: inTile(outside, tile) }))
    let top = 0
    const heights = { ...EMPTY }
    for (const [i, layer] of LAYERS.entries()) {
      const through = LAYERS.slice(0, i + 1)
      const next = Math.max(on(top, layer, own[layer]), ...feet.filter(f => f.heights[layer] > 0).map(f => f.gap + reach(f.heights, through)))
      heights[layer] = STANDS[layer] === "On" ? next - top : own[layer]
      top = next
    }
    return heights
  }

  // While a sheet is open no layer gets lower, so a thing that leaves moves nothing under a finger.
  export const held = (before: Foot, now: Foot): Foot => (now.sheet === 0 ? now : foot(LAYERS.flatMap(layer => [before, now].map(f => ({ layer, height: f[layer] })))))

  const answered = new WeakMap<Element, Element>()
  const ANSWERED = "prosopon:answered"
  const ASKED = "prosopon:asked"

  // Reads the foot now. The observers may not have run since a patch, and a focus given then would scroll clear of a foot
  // that has gone.
  export const read = (): void => void document.dispatchEvent(new Event(ASKED))

  // `thing` answers `within`, or nothing: it stands in the tile that draws `within`, for as long as that tile draws it.
  export const answer = (thing: Element, within: Element | undefined): void => {
    if (within === undefined) answered.delete(thing)
    else answered.set(thing, within)
    document.dispatchEvent(new Event(ANSWERED))
  }

  const tileOf = (thing: Element): HTMLElement | null => {
    const by = answered.get(thing)
    const tile = by === undefined ? null : scroll.tileOf(by)
    // A tile that is not drawn has no foot to stand in.
    return tile !== null && tile.getClientRects().length > 0 ? tile : scroll.tileOf(thing)
  }

  // `page` is what stands under the head that `room` was given for.
  type Over = { readonly page: Element | null; readonly height: number; readonly room: number }

  type Place = { held: Foot; room: number; over: Over }

  // How far a scroller is scrolled, or that it does not scroll.
  export type At = number | "Still"

  // The room at the head for what is `height` high there, of a page scrolled by `at`. It goes once all that goes of it is
  // out of view. Another page begins with its own.
  export const above = (had: Over, page: Element | null, height: number, at: At): Over => ({
    page,
    height,
    room: at === "Still" ? 0 : had.page === page && at < had.room - height ? had.room : height,
  })

  const layerOf = (e: Element): Layer | undefined => LAYERS.find(l => l !== "keyboard" && l === e.getAttribute("data-foot"))

  // A page pinched larger shows less of itself too, so no height is read off it then.
  const keyboard = (): Thing => ({ layer: "keyboard", height: (window.visualViewport?.scale ?? 1) > 1 ? 0 : Math.max(0, sources.inset()) })

  // A document has one foot, and each program that is mounted asks for it. A second watcher would hold the heights it saw
  // for itself while a sheet is open, and the two would write over each other without an end.
  let watching = false
  export const watch = (): void => {
    if (watching) return
    watching = true
    const root = document.documentElement
    // Observing an element twice does nothing, and a new observation reports its first size.
    const sizes = new ResizeObserver(() => publish())
    const changes = new MutationObserver(() => publish())
    const places = new WeakMap<Element, Place>()
    const placeOf = (e: Element): Place => {
      const known = places.get(e) ?? { held: EMPTY, room: 0, over: { page: null, height: 0, room: 0 } }
      places.set(e, known)
      return known
    }

    // What of the room the page would scroll back without. At the top it cannot scroll back, so all of it may go.
    const seen = (at: HTMLElement, room: number): number => (at.scrollTop === 0 ? 0 : room - (at.scrollHeight - at.clientHeight - at.scrollTop))

    // How far a page scrolled by `from` is scrolled on as the room at its head changes. Another page that opens at its top
    // stays there, with its first lines under what hangs over it.
    const headroom = (at: HTMLElement, page: Element | null, height: number, from: At): number => {
      const place = placeOf(at)
      const had = place.over
      place.over = above(had, page, height, from)
      return from !== "Still" && (had.page === page || from > 0) ? place.over.room - had.room : 0
    }

    // A thing's height with its margins; a sheet's, from the window's bottom to its top, which its slide does not move.
    const measure = (e: HTMLElement, stands: "On" | "Over"): number => {
      sizes.observe(e, { box: "border-box" })
      if (e.hidden || e.offsetHeight === 0) return 0
      const style = getComputedStyle(e)
      if (stands === "Over") return parseFloat(style.bottom) + e.offsetHeight
      return e.offsetHeight + parseFloat(style.marginTop) + parseFloat(style.marginBottom)
    }

    // How far down its box a head reaches with the margin under it, and without. `top` says where only a head that
    // sticks stays: a static one does not move by it, and a relative one scrolls away with its offset.
    const reaches = (e: HTMLElement): { readonly clear: number; readonly edge: number } => {
      const height = measure(e, "On")
      if (height === 0) return { clear: 0, edge: 0 }
      const { position, top, marginBottom } = getComputedStyle(e)
      const clear = position === "sticky" || position === "fixed" ? height + (parseFloat(top) || 0) : height
      return { clear, edge: clear - parseFloat(marginBottom) }
    }

    // A head with what hangs under it, and the page they stand over.
    type Head = { readonly tile: HTMLElement | null; readonly page: Element | null; readonly clear: number; readonly edge: number; readonly hangs: number }
    const head = (e: HTMLElement): Head => {
      const own = reaches(e)
      const hangs = [...e.querySelectorAll<HTMLElement>("[data-head]")].reduce((sum, h) => sum + measure(h, "On"), 0)
      const under = hangs === 0 ? own : { clear: own.edge + hangs, edge: own.edge + hangs }
      return { tile: scroll.tileOf(e), page: e.nextElementSibling, ...under, hangs }
    }

    // How far above the window's bottom a box ends.
    const under = (box: DOMRect): number => Math.max(0, root.clientHeight - box.bottom)

    // The window and every tile are read before any of them is written, so the browser lays the page out once for all of
    // them and not once for each. Two readings need a write first, and each is one round for all: the headroom moves the
    // scroll, and the room is read off the page as the things and the head leave it.
    const publish = (): void => {
      // A tile that no longer scrolls itself reads the window's foot again.
      for (const alone of document.querySelectorAll<HTMLElement>(names.at(":not(.tiled) > .tile")))
        for (const name of ["--head", "--head-edge", "--head-room", "--floor", "--foot", "--room"]) alone.style.removeProperty(name)

      const things = [...document.querySelectorAll<HTMLElement>("[data-foot]")].flatMap(e => {
        const layer = layerOf(e)
        return layer === undefined ? [] : [{ e, layer, tile: tileOf(e), height: measure(e, STANDS[layer]) }]
      })
      const tiles = [...document.querySelectorAll<HTMLElement>(scroll.TILE)]
      const heads = [...document.querySelectorAll<HTMLElement>("[data-head]")].filter(e => e.parentElement?.closest("[data-head]") === null).map(head)
      const outside = [keyboard(), ...things.filter(t => t.tile === null || STANDS[t.layer] === "Over")]
      const tileAt = (at: HTMLElement): Tile => ({ gap: under(at.getBoundingClientRect()), things: things.filter(t => t.tile === at && STANDS[t.layer] === "On") })
      const width = root.clientWidth
      const read = [null, ...tiles].map(at => {
        if (at !== null) sizes.observe(at, { box: "border-box" })
        const box = at?.getBoundingClientRect() ?? new DOMRect(0, 0, width, root.clientHeight)
        const now = at === null ? across(outside, tiles.map(tileAt)) : inTile(outside, tileAt(at))
        const scroller = at ?? root
        const from: At = at === null && tiles.length > 0 ? "Still" : scroller.scrollTop
        return { at, scroller, box, gap: under(box), now, from }
      })

      let moved = false
      const written = read.map(({ at, scroller, box, gap, now, from }) => {
        // Each thing is placed by one foot: its tile's, or the window's.
        for (const t of things.filter(t => t.tile === at && STANDS[t.layer] === "On")) {
          moved = scroll.set(t.e, "--stand", gap + stand(now, t.layer)) || moved
          scroll.set(t.e, "--foot-left", box.left)
          scroll.set(t.e, "--foot-right", Math.max(0, width - box.right))
        }
        const here = heads.filter(h => h.tile === at)
        scroll.set(scroller, "--head", Math.max(0, ...here.map(h => h.clear)))
        scroll.set(scroller, "--head-edge", Math.max(0, ...here.map(h => h.edge)))
        const hung = here.find(h => h.hangs > 0) ?? here[0]
        const by = headroom(scroller, hung?.page ?? null, hung?.hangs ?? 0, from)
        const place = placeOf(scroller)
        scroll.set(scroller, "--head-room", place.over.room)
        place.held = held(place.held, now)
        scroll.set(scroller, "--floor", top(place.held))
        scroll.set(scroller, "--foot", stays(place.held))
        return { scroller, place, wanted: top(now), from, by }
      })

      for (const { scroller, from, by } of written) if (from !== "Still" && by !== 0) scroller.scrollTop = from + by

      // What is kept of a room is never more than the room, so one no larger than what is wanted is not read.
      const rooms = written.map(({ scroller, place, wanted }) => ({ scroller, place, room: place.room <= wanted ? wanted : Math.max(wanted, scroll.kept(place.room, seen(scroller, place.room))) }))
      for (const { scroller, place, room } of rooms) {
        place.room = room
        scroll.set(scroller, "--room", room)
      }
      // Nothing else ran meanwhile, so what `changes` holds by now was read above or written here, and a size that a write
      // here changes is heard by `sizes`. A thing's margin can hang on where it stands (a notice's, `components.css`),
      // which is no size, so after one moved the page is read again. What `refit` writes below is heard as any other write.
      if (!moved) changes.takeRecords()
      for (const { scroller } of rooms) scroll.refit(scroller)
    }

    // A tile's scroll does not bubble, so it is heard on the way down.
    window.addEventListener(
      "scroll",
      e => {
        const at = e.target instanceof HTMLElement ? e.target : root
        const place = places.get(at)
        if (place !== undefined && (place.room > top(place.held) || place.over.room > place.over.height)) publish()
      },
      { passive: true, capture: true },
    )
    window.addEventListener("resize", publish)
    // The browser scrolls to what takes the focus by Tab, but of a box to write in it shows the caret alone, and a row
    // draws its ring around all of itself and not around its button: what wears the ring is brought into view whole.
    window.addEventListener("keyup", e => {
      if (e.key !== "Tab" || !(e.target instanceof Element)) return
      const row = e.target.matches(names.at(".item-open, .unfolds-title")) ? e.target.closest(names.at(".item, .unfolds-head")) : null
      const ringed = e.target instanceof HTMLTextAreaElement ? e.target : row
      ringed?.scrollIntoView({ block: "nearest" })
    })
    sources.viewport(publish)
    document.addEventListener(ASKED, publish)
    // Read once the caller has drawn what it says it about.
    document.addEventListener(ANSWERED, () => queueMicrotask(publish))
    changes.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["hidden", "data-head", "data-foot", "class", "style"] })
    publish()
  }
}
export default floor
