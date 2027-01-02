// A slider of the view (`Listener::Slide`): an `input[type=range]`, whose knob a finger or a key moves.

/** Says each move of the knob of `e`, and where it rests, to `say` as `Slid::read` reads it, until the returned function is
 *  called. A knob that rests stands where the program then has it, so one that refuses a number, or takes another, shows it. */
export function slid(e: HTMLInputElement, say: (words: string) => void): () => void {
  const until = new AbortController()
  const moves = (): void => say(`Moves\0${e.value}`)
  const rests = (): void => {
    say(`Rests\0${e.value}`)
    e.value = e.defaultValue
  }
  e.addEventListener("input", moves, until)
  e.addEventListener("change", rests, until)
  passed(e, () => {
    const found = e.value
    return () => {
      if (e.value === found) return
      e.value = found
      moves()
      rests()
    }
  }, until)
  return () => until.abort()
}

/** A finger that lands on the slider `e` and then scrolls the page has asked nothing of it, but the browser moves the knob
 *  to it as it lands. So `landed` is called before that, and what it answers puts all back when the finger scrolls. */
export function passed(e: HTMLInputElement, landed: () => () => void, until: { readonly signal?: AbortSignal } = {}): void {
  const nothing = (): void => {}
  let back = nothing
  const on = (name: "pointerdown" | "pointerup" | "pointercancel", act: () => void): void =>
    // A second finger on the slider is not heard.
    e.addEventListener(name, ev => ev.isPrimary && act(), until)
  on("pointerdown", () => void (back = landed()))
  on("pointerup", () => void (back = nothing))
  on("pointercancel", () => (back(), void (back = nothing)))
}
