// What a scroll box shows, as the runtime's Still gate asks to hear it: the painted elements in view, outermost first in
// document order, less those that what stands at the head or the foot covers whole; a way to give one of them back its place
// after patches; and what is new in its place since the look before (`stay.ts`).

import scroll from "./scroll"
import stay from "./stay"

export namespace still {
  // `offset` is where the element stands on the content it scrolls with, less the room at its head (`scroll.at`): only a
  // patch moves it, except where it sticks to an edge. `top` is where it shows.
  export type Seen = { readonly node: Element; readonly top: number; readonly bottom: number; readonly offset: number }

  type Id = (n: Node) => number | undefined

  // Only an element the painter drew has an id; foreign parts and the host's own notices have none.
  export const seen = (box: Element, root: Element, idOf: Id): Seen[] => {
    const out: Seen[] = []
    const walk = (parent: Element, among: scroll.View, by: number): void => {
      for (const node of parent.children) {
        // What stands at the head or the foot covers the rows, and not itself.
        const view = node.matches("[data-head], [data-foot]") ? scroll.view(box) : among
        const r = node.getBoundingClientRect()
        if (r.bottom <= view.top || r.top >= view.bottom || idOf(node) === undefined) continue
        out.push({ node, top: r.top, bottom: r.bottom, offset: r.top + by })
        walk(node, view, by + node.scrollTop)
      }
    }
    walk(root, scroll.open(box), scroll.at(box))
    return out
  }

  // The same of the layers over the page, whole, also where one shows only a part of itself. A layer slides in and out and
  // is pulled, and nothing in it moves by that.
  const layered = (over: Element, idOf: Id): Seen[] => {
    const out: Seen[] = []
    const walk = (parent: Element, by: number): void => {
      for (const node of parent.children) {
        if (idOf(node) === undefined) continue
        const { top, bottom } = node.getBoundingClientRect()
        const slid = node instanceof HTMLElement && parent.matches("[data-layer]") ? top - parent.getBoundingClientRect().top - node.offsetTop : 0
        out.push({ node, top, bottom, offset: top + by - slid })
        walk(node, by - slid + node.scrollTop)
      }
    }
    walk(over, 0)
    return out
  }

  // One look at a page: how far it was scrolled, where it shows its rows, what of it was in view, and its layers.
  export type Look = { readonly at: number; readonly view: scroll.View; readonly shown: readonly Seen[]; readonly layers: readonly Seen[] }
  export const look = (box: Element, root: Element, layer: Element | null, idOf: Id): Look => ({
    at: scroll.at(box),
    view: scroll.open(box),
    shown: seen(box, root, idOf),
    layers: layer === null ? [] : layered(layer, idOf),
  })

  // Whether it went from `was` to `now` on its content and in the window, so not what the reader scrolled nor a bar that
  // stays. A move takes the top and the middle along; what is drawn smaller or larger about its own middle, as a button
  // that draws in while it is held, keeps its middle, and what grows downward keeps its top.
  const moved = (was: Seen, now: Seen): boolean => {
    const far = (by: number): boolean => Math.abs(by) >= 1
    const grown = (now.bottom - now.top - (was.bottom - was.top)) / 2
    const onContent = now.offset - was.offset
    const inWindow = now.top - was.top
    return far(onContent) && far(inWindow) && far(onContent + grown) && far(inWindow + grown)
  }

  // Of what is seen now, what took its place since the look before: what moved; and what was not seen then, unless the
  // scroll brought it: `out` says of an element that it would be out of view without the scroll.
  export const news = (before: readonly Seen[], now: readonly Seen[], out: (s: Seen) => boolean): Element[] => {
    const was = new Map(before.map(s => [s.node, s]))
    return now.flatMap(s => {
      const old = was.get(s.node)
      return (old === undefined ? !out(s) : moved(old, s)) ? [s.node] : []
    })
  }

  // Whether an element would be out of view on the page of `now` with the scroll `at`.
  export const beyond = (now: Pick<Look, "at" | "view">, at: number) => ({ top, bottom }: Seen): boolean => {
    const by = now.at - at
    return bottom + by <= now.view.top || top + by >= now.view.bottom
  }

  // Says so to `stay`. What did not move keeps its time also when the thing around it moved, as a bar that grows upwards does
  // around its button.
  export const noted = (before: Look | null, now: Look): void => {
    for (const { node } of [...now.shown, ...now.layers]) stay.stands(node, stay.since(node))
    const moved = [...news(before?.shown ?? [], now.shown, beyond(now, before?.at ?? now.at)), ...news(before?.layers ?? [], now.layers, () => false)]
    for (const node of moved) stay.stands(node)
    stay.looked([...now.shown, ...now.layers].map(s => s.node))
  }

  export const ids = (shown: readonly Seen[], idOf: Id): Uint32Array => Uint32Array.from(shown, s => idOf(s.node) ?? 0)

  // Something the page scrolls with: not a header that stays, which would hold its place whatever the rows did.
  const moves = (node: Element, box: Element): boolean => {
    for (let n: Element | null = node; n !== null && n !== box; n = n.parentElement) {
      const p = getComputedStyle(n).position
      if (p === "sticky" || p === "fixed") return false
    }
    return true
  }

  // The first element seen that is still drawn and holds nothing seen after it: a row's own content, never the list around
  // it, whose top stays where rows are added above.
  const first = (box: Element, shown: readonly Seen[]): Seen | undefined =>
    shown.find((s, i) => s.node.isConnected && !s.node.contains(shown[i + 1]?.node ?? null) && moves(s.node, box))

  // What the browser keeps in its place when something before it changes. It keeps nothing in a box that is not scrolled.
  export const anchor = (box: Element, shown: readonly Seen[], idOf: Id): number | undefined => {
    const kept = box.scrollTop > 0 ? first(box, shown) : undefined
    return kept === undefined ? undefined : idOf(kept.node)
  }

  // Gives the first element seen the top it had.
  export const keep = (box: Element, shown: readonly Seen[]): void => {
    const kept = first(box, shown)
    if (kept === undefined) return
    const by = kept.node.getBoundingClientRect().top - kept.top
    if (by !== 0) box.scrollTop += by
  }
}
export default still
