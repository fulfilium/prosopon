// A layer that the page took away leaves as a picture: for the hand, the focus and the page it is gone at once, and what
// is left of it is drawn until its `leaving` animations in `components.css` end, which under reduced motion is at once.

export namespace leaving {
  // What finds an element for a page or for another host. A picture is none of it.
  const NAMES = ["id", "data-layer", "data-opener", "data-dismisses", "data-field", "data-foot", "data-gesture", "data-key"]

  export const leave = (layer: Element): void => {
    const at = document.activeElement
    if (at instanceof HTMLElement && layer.contains(at)) at.blur()
    for (const e of [layer, ...layer.querySelectorAll("*")]) for (const name of NAMES) e.removeAttribute(name)
    layer.setAttribute("inert", "")
    layer.classList.add("leaving")
    const last = layer.getAnimations({ subtree: true }).filter(a => a instanceof CSSAnimation && a.animationName.startsWith("leave-"))
    if (last.length === 0) return layer.remove()
    void Promise.allSettled(last.map(a => a.finished)).then(() => layer.remove())
  }
}
export default leaving
