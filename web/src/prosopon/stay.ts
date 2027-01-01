// Since when a thing stands where it stands. What moved and what came are both new there, and a press on what is new was
// aimed at what stood there before, so it is no press. Until a control has stood in the document there was nothing to aim
// at, so nothing is new: the first drawing takes a press at once. A keyboard's press always counts: focus does not move
// under a finger.
// The time of a press is that of the control that takes it, so two presses on one control at one moment have one answer,
// wherever in it they land and whatever in it is new. Where no control takes it, it is that of what is under the finger.

import control from "./control"

export namespace stay {
  export const WINDOW_MS = 500

  // When each thing took its place. Who draws or moves a thing says it; a thing that nobody spoke of stands as long as the
  // nearest one around it.
  const known = new WeakMap<Element, number>()

  export const since = (e: Element): number => {
    for (let n: Element | null = e; n !== null; n = n.parentElement) {
      const at = known.get(n)
      if (at !== undefined) return at
    }
    return Number.NEGATIVE_INFINITY
  }

  let stood = false
  export const stands = (e: Element, from: number = performance.now()): void => {
    listen()
    known.set(e, stood ? from : Number.NEGATIVE_INFINITY)
  }

  // Whether a press at `at` on `e` would be on what has only just come to stand there.
  const fresh = (e: Element, at: number): boolean => at - since(control.takes(e)) < WINDOW_MS

  // Who has read a page says what of it was in view. It counts from the next task on, so that all the pages of one document
  // that are first read in one frame, as two programs side by side, are its first drawing.
  export const looked = (seen: readonly Element[]): void => {
    if (!stood && seen.some(e => e.matches(control.CONTROL))) setTimeout(() => (stood = true))
  }

  // Who reads the page once a frame reads it before a press is judged, too: the press may come between a patch and its frame.
  const readers = new Set<() => void>()
  export const reads = (read: () => void): (() => void) => (readers.add(read), () => void readers.delete(read))

  // A press is judged where and when it goes down, and its click goes with it. The window hears it before the document does,
  // and who hears the window's fingers calls `listen` before it does, so nothing on the page acts on one that is dropped.
  let listening = false
  export const listen = (): void => {
    if (listening) return
    listening = true
    let dropped = false
    const drop = (ev: Event): void => (ev.preventDefault(), ev.stopImmediatePropagation())
    window.addEventListener(
      "pointerdown",
      ev => {
        for (const read of readers) read()
        const now = ev.target instanceof Element && fresh(ev.target, ev.timeStamp)
        if (ev.isPrimary) dropped = now
        if (now) drop(ev)
      },
      { capture: true },
    )
    window.addEventListener("click", ev => void (ev.isTrusted && ev.detail !== 0 && dropped && drop(ev)), { capture: true })
  }
}
export default stay
