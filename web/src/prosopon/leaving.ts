// A layer that the page took away leaves as a picture: for the hand, the focus and the page it is gone at once, and what
// is left of it is drawn until the transitions of `leaving` in `components.css` end, which under reduced motion is at once.

import names from "./names"

export namespace leaving {
  // What finds an element for a page or for another host. A picture is none of it.
  const NAMES = ["id", "data-layer", "data-opener", "data-dismisses", "data-field", "data-foot", "data-key", "aria-keyshortcuts"]

  // Where the window's edges stood for it (`floor.ts`). The page that comes in its place can have others.
  const EDGES = ["--head-edge", "--foot"]

  export const leave = (layer: HTMLElement): void => {
    const stood = getComputedStyle(layer)
    for (const edge of EDGES) layer.style.setProperty(edge, stood.getPropertyValue(edge))
    const at = document.activeElement
    if (at instanceof HTMLElement && layer.contains(at)) at.blur()
    for (const e of [layer, ...layer.querySelectorAll("*")]) for (const name of NAMES) e.removeAttribute(name)
    layer.setAttribute("inert", "")
    // A press under way can still submit a form here, which has stopped hearing: the browser would leave the page.
    layer.addEventListener("submit", e => e.preventDefault())
    layer.classList.add(names.of("leaving"))
    const last = layer.getAnimations({ subtree: true }).filter(a => a instanceof CSSTransition)
    if (last.length === 0) return layer.remove()
    void Promise.allSettled(last.map(a => a.finished)).then(() => layer.remove())
  }
}
export default leaving
