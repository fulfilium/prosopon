// Since when a thing stands where it stands. What moved and what came are both new there, and a press on what is new was
// aimed at what stood there before, so it is no press. A keyboard's press always counts: focus does not move under a finger.

export namespace stay {
  export const WINDOW_MS = 500

  // Whether a press at `at` came too early for what stands in its place since `since`.
  export const early = (since: number, at: number): boolean => at - since < WINDOW_MS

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

  export const stands = (e: Element, from: number = performance.now()): void => {
    listen()
    known.set(e, from)
  }

  // Who reads the page once a frame reads it before a press is judged, too: the press may come between a patch and its frame.
  const readers = new Set<() => void>()
  export const reads = (read: () => void): (() => void) => (readers.add(read), () => void readers.delete(read))

  // A press is judged where and when it goes down, and its click goes with it. The window hears it before the document does,
  // so nothing on the page acts on one that is dropped.
  let listening = false
  const listen = (): void => {
    if (listening) return
    listening = true
    let dropped = false
    const drop = (ev: Event): void => (ev.preventDefault(), ev.stopImmediatePropagation())
    window.addEventListener(
      "pointerdown",
      ev => {
        for (const read of readers) read()
        const now = ev.target instanceof Element && early(since(ev.target), ev.timeStamp)
        if (ev.isPrimary) dropped = now
        if (now) drop(ev)
      },
      { capture: true },
    )
    window.addEventListener("click", ev => void (ev.detail !== 0 && dropped && drop(ev)), { capture: true })
  }
}
export default stay
