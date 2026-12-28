// What a scroll box shows, as the runtime's Still gate asks to hear it: the painted elements in view, outermost first in
// document order, less those that what stands at the head or the foot covers whole; and a way to give one of them back
// its place after patches.

import scroll from "./scroll"
import stay from "./stay"

export namespace still {
  // `offset` is where the element stands on the box's content, which only a patch moves, except where it sticks to an edge; `top` is where it shows.
  export type Seen = { readonly node: Element; readonly top: number; readonly offset: number }

  // Only an element the painter drew has an id; foreign parts and the host's own notices have none.
  export const seen = (box: Element, root: Element, idOf: (n: Node) => number | undefined): Seen[] => {
    const out: Seen[] = []
    const walk = (parent: Element, among: scroll.View): void => {
      for (const node of parent.children) {
        // What stands at the head or the foot covers the rows, and not itself.
        const view = node.matches("[data-head], [data-foot]") ? scroll.view(box) : among
        const r = node.getBoundingClientRect()
        if (r.bottom <= view.top || r.top >= view.bottom || idOf(node) === undefined) continue
        out.push({ node, top: r.top, offset: r.top + box.scrollTop })
        walk(node, view)
      }
    }
    walk(root, scroll.open(box))
    return out
  }

  export const ids = (shown: readonly Seen[], idOf: (n: Node) => number | undefined): Uint32Array => Uint32Array.from(shown, s => idOf(s.node) ?? 0)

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
  export const anchor = (box: Element, shown: readonly Seen[], idOf: (n: Node) => number | undefined): number | undefined => {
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

  // The first element in view that moved, and when: a press on a control at or below its top is dropped for
  // `stay.WINDOW_MS`. A row that the reader scrolls keeps its place on the content, and a bar that stays keeps its place in
  // the window, so neither has moved. One register for each box, written by the frame that sees the move.
  const moved = new WeakMap<Element, stay.Moved>()

  export const noted = (box: Element, before: readonly Seen[], now: readonly Seen[]): void => {
    const was = new Map(before.map(s => [s.node, s]))
    const first = now.find(s => {
      const old = was.get(s.node) ?? s
      return Math.abs(old.offset - s.offset) >= 1 && Math.abs(old.top - s.top) >= 1
    })
    if (first !== undefined) moved.set(box, { top: first.top, at: performance.now() })
  }

  // A press never becomes a message when its control moved a moment ago; a key is never held back.
  export const guarded = (box: Element, control: Element): boolean => {
    return stay.drops(moved.get(box) ?? null, { at: performance.now(), top: control.getBoundingClientRect().top })
  }
}
export default still

