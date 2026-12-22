// The room the notices take at the foot of the page, published on the root for `components.css`: `--floor`, from the
// viewport's bottom to the top of the highest notice, which an open sheet stands on, and `--pinned`, the height of the
// line for writes kept on this device, which a toast stands on. It is measured, because the words of a notice wrap as
// the screen and the text size have it.

export namespace floor {
  const LINE = ".pinned > *"
  const NOTICES = `.toast, ${LINE}`

  export const watch = (): void => {
    const root = document.documentElement
    // Observing an element twice does nothing, and a new observation reports its first size.
    const sizes = new ResizeObserver(() => publish())
    const boxes = (selector: string): DOMRect[] =>
      [...document.querySelectorAll(selector)].map(e => (sizes.observe(e), e.getBoundingClientRect())).filter(box => box.height > 0)
    const publish = (): void => {
      // The line first: a toast stands on it, so its place is read once the line's height is set.
      root.style.setProperty("--pinned", `${Math.max(0, ...boxes(LINE).map(box => box.height))}px`)
      root.style.setProperty("--floor", `${Math.max(0, ...boxes(NOTICES).map(box => root.clientHeight - box.top))}px`)
    }
    new MutationObserver(publish).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["hidden", "data-layer"] })
    publish()
  }
}
export default floor
