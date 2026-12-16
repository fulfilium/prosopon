// The one place a field of lines grows: to its content, up to the `most` lines its part names in `data-most`, and then it
// scrolls. The part draws a textarea one line high; the host fits it after each paint, on each input, and when the window
// is resized (a new width wraps the words again).

export namespace grow {
  const FIELD = "textarea[data-most]"

  const px = (value: string): number => parseFloat(value)

  // A field that is shown, whose lines are as high as its stylesheet says (a number, so the computed value is in px).
  export const fit = (field: HTMLTextAreaElement): void => {
    const style = getComputedStyle(field)
    const frame = px(style.paddingTop) + px(style.paddingBottom) + px(style.borderTopWidth) + px(style.borderBottomWidth)
    const most = px(field.dataset["most"] ?? "1") * px(style.lineHeight) + frame
    // Measuring needs `height: auto`, which shortens the page for that moment; a page scrolled to its foot would be clamped
    // upward. The parent holds its own height until the new one is set.
    const holder = field.parentElement
    if (holder !== null) holder.style.minHeight = `${holder.offsetHeight}px`
    field.style.height = "auto"
    const content = field.scrollHeight + px(style.borderTopWidth) + px(style.borderBottomWidth)
    const clipped = content > most
    field.style.height = `${clipped ? most : content}px`
    field.style.overflowY = clipped ? "auto" : "hidden"
    if (holder !== null) holder.style.minHeight = ""
    // A field being typed in keeps its caret in view by itself; one that was filled (a restored draft) shows its end.
    if (clipped && document.activeElement !== field) field.scrollTop = field.scrollHeight
  }

  export const all = (root: ParentNode): void => root.querySelectorAll<HTMLTextAreaElement>(FIELD).forEach(fit)

  // Fits the fields under `root` as they are typed in and as the window is resized; the answer stops it.
  export const watch = (root: HTMLElement): (() => void) => {
    const typed = (e: Event): void => (e.target instanceof HTMLTextAreaElement && e.target.matches(FIELD) ? fit(e.target) : undefined)
    const resized = (): void => all(root)
    root.addEventListener("input", typed)
    window.addEventListener("resize", resized)
    return () => (root.removeEventListener("input", typed), window.removeEventListener("resize", resized))
  }
}
export default grow
