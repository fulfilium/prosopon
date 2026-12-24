// A button's act with its time: the instant the finger or the key went down, which the click that follows no longer says.
// `press` acts at the click, as any button; `down` acts as the finger comes down.

export type PressOn = "press" | "down"

const activates = (ev: KeyboardEvent): boolean => ev.key === "Enter" || ev.key === " "
const main = (ev: PointerEvent): boolean => ev.isPrimary && ev.button === 0

// The wall clock's milliseconds at an event, from how long ago it was: `timeStamp` alone counts from the page's start on
// a clock that a sleeping device may stop.
const moment = (stamp: number): number => Math.round(Date.now() - (performance.now() - stamp))

/** Says each press of `e` to `say` with its moment, until the returned function is called. */
export function pressed(e: Element, on: PressOn, say: (moment: number) => void): () => void {
  const until = new AbortController()
  const hear = <K extends keyof HTMLElementEventMap>(name: K, f: (ev: HTMLElementEventMap[K]) => void): void =>
    e.addEventListener(name, f as EventListener, { signal: until.signal })

  if (on === "down") {
    hear("pointerdown", ev => {
      if (!main(ev) || e.matches(":disabled")) return
      // Tells the scene harness that the press has landed, before the act can move or replace the button.
      e.dispatchEvent(new Event("prosopon:taken", { bubbles: true }))
      say(moment(ev.timeStamp))
    })
    // The browser would make a click of the key, later: the press has acted already.
    hear("keydown", ev => {
      if (!activates(ev)) return
      ev.preventDefault()
      if (!ev.repeat) say(moment(ev.timeStamp))
    })
    hear("keyup", ev => void (activates(ev) && ev.preventDefault()))
    // A click that no pointer and no key made is a screen reader's.
    hear("click", ev => void (ev.detail === 0 && say(moment(ev.timeStamp))))
  } else {
    // A click says by its `detail` whether a pointer made it. A screen reader's click has neither, and is its own moment.
    let finger: number | null = null
    let key: number | null = null
    hear("pointerdown", ev => void (main(ev) && (finger = ev.timeStamp)))
    hear("keydown", ev => void (activates(ev) && !ev.repeat && (key = ev.timeStamp)))
    hear("blur", () => (key = null))
    hear("click", ev => {
      say(moment((ev.detail > 0 ? finger : key) ?? ev.timeStamp))
      finger = key = null
    })
  }
  return () => until.abort()
}
