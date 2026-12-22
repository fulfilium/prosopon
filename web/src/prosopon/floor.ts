// The room the notices take at the foot of the page, published on the root for `components.css`: `--floor`, from the
// viewport's bottom to the top of the highest notice, which an open sheet and a page's main act stand on, and `--pinned`,
// the height of the line for writes kept on this device, which a toast stands on. It is measured, because the words of a
// notice wrap as the screen and the text size have it.
//
// While a sheet is open `--floor` rises and never falls: a new notice must not cover the sheet's last button, and a
// notice that leaves must not move a button under a tap. It is read afresh when the sheet closes.

export namespace floor {
  const LINE = ".pinned > *"
  const TOAST = ".toast"
  const SHEET = ".sheet-layer"

  export const watch = (): void => {
    const root = document.documentElement
    // Observing an element twice does nothing, and a new observation reports its first size.
    const sizes = new ResizeObserver(() => publish())
    const boxes = (selector: string): DOMRect[] =>
      [...document.querySelectorAll(selector)].map(e => (sizes.observe(e), e.getBoundingClientRect())).filter(box => box.height > 0)
    let floor = 0
    const publish = (): void => {
      // The line first: a toast stands on it, so its place is read once the line's height is set.
      const pinned = Math.max(0, ...boxes(LINE).map(box => box.height))
      root.style.setProperty("--pinned", `${pinned}px`)
      // The line counts by its height, not its place: on a short page it sits in the flow, above the foot.
      const now = Math.max(pinned, ...boxes(TOAST).map(box => root.clientHeight - box.top))
      floor = document.querySelector(SHEET) === null ? now : Math.max(floor, now)
      root.style.setProperty("--floor", `${floor}px`)
    }
    new MutationObserver(publish).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["hidden", "data-layer"] })
    publish()
  }
}
export default floor
