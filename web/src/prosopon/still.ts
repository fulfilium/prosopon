// What a scroll box shows, as the runtime's Still gate asks to hear it: the painted elements that intersect the viewport,
// outermost first in document order, and a way to give one of them back its place after patches.

import scroll from "./scroll"

export namespace still {
  // `offset` is where the element stands on the box's content, which only a patch moves; `top` is where it shows.
  export type Seen = { readonly node: Element; readonly top: number; readonly offset: number }

  // Only an element the painter drew has an id; foreign parts and the host's own notices have none.
  export const seen = (box: Element, root: Element, idOf: (n: Node) => number | undefined): Seen[] => {
    const view = scroll.view(box)
    const out: Seen[] = []
    const walk = (parent: Element): void => {
      for (const node of parent.children) {
        const r = node.getBoundingClientRect()
        if (r.bottom <= view.top || r.top >= view.bottom || idOf(node) === undefined) continue
        out.push({ node, top: r.top, offset: r.top + box.scrollTop })
        walk(node)
      }
    }
    walk(root)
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

  // The first element seen that is still drawn and holds nothing seen after it (a row's own content, never the list around
  // it, whose top stays where rows are added above) goes back to the top it had.
  export const keep = (box: Element, shown: readonly Seen[]): void => {
    const first = shown.find((s, i) => s.node.isConnected && !s.node.contains(shown[i + 1]?.node ?? null) && moves(s.node, box))
    if (first === undefined) return
    const by = first.node.getBoundingClientRect().top - first.top
    if (by !== 0) box.scrollTop += by
  }

  // The first element in view that a patch moved on the content, and when: a press on a control at or below its top is
  // dropped for MOVED ms. One register for each box, written by the frame that sees the move.
  const MOVED = 500
  type Moved = { readonly line: number; readonly at: number }
  const moved = new WeakMap<Element, Moved>()

  export const noted = (box: Element, before: readonly Seen[], now: readonly Seen[]): void => {
    const was = new Map(before.map(s => [s.node, s.offset]))
    const first = now.find(s => Math.abs((was.get(s.node) ?? s.offset) - s.offset) >= 1)
    if (first !== undefined) moved.set(box, { line: first.top, at: performance.now() })
  }

  // A press never becomes a message when its control moved a moment ago; a key is never held back.
  export const guarded = (box: Element, control: Element): boolean => {
    const m = moved.get(box)
    return m !== undefined && performance.now() - m.at < MOVED && control.getBoundingClientRect().top >= m.line
  }
}
export default still

