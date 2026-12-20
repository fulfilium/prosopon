// The listeners of the sources of `prosopon::Sub` that the browser makes the same way for any application. The
// application turns each other source into its listener itself, since those name its readings and its locals.

import type { Input } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import effects from "./effects"
import stream from "./stream"

export namespace sources {
  type Send = (input: effects.Answering) => void
  type Heard = Extract<Input<never, Handle, Handle, Handle>, { readonly type: "Opened" | "Lost" | "Heard" }>

  // A call of `k` at an instant (epoch ms), and how to cancel it: the application's clock.
  export type Wake = (instant: number, k: () => void) => () => void

  // `At` answers with the instant at the earliest, so a timer that fires a moment early still reaches it.
  export const at = (wake: Wake, ask: Handle, instant: number, send: Send): (() => void) =>
    wake(instant, () => send({ type: "Answered", ask, answer: effects.done(Math.max(Date.now(), instant)) }))

  // A stream the box keeps open (`stream.ts`): told when it opens, for each frame, and when it gives up.
  export const open = (path: string, ask: Handle, send: (input: Heard) => void): (() => void) =>
    stream.open(stream.of(path), { opened: () => send({ type: "Opened", ask }), gaveUp: () => send({ type: "Lost", ask }), frame: frame => send({ type: "Heard", ask, frame, at: null }) }, stream.browser)

  // A `Keys` source: each press of a key named in `names`, as `KeyboardEvent.key` spells it, is heard with that name as its
  // frame and is kept from the browser's own use of it (a space scrolls). A press with ctrl, meta or alt is a shortcut of
  // the browser's and is left to it.
  export const keys = (names: readonly string[], ask: Handle, send: (input: Heard) => void): (() => void) => {
    const wanted = new Set(names)
    const press = (e: KeyboardEvent): void => {
      if (e.ctrlKey || e.metaKey || e.altKey || !wanted.has(e.key)) return
      e.preventDefault()
      send({ type: "Heard", ask, frame: e.key, at: null })
    }
    document.addEventListener("keydown", press)
    return () => document.removeEventListener("keydown", press)
  }

  // The address's fragment moved: `moved` is called at each `hashchange`, and the returned function stops it. This is a source
  // of a page's surroundings (`plain.mount`'s `hear`), not of a program's `Sub`.
  export const hashchange = (moved: () => void): (() => void) => {
    addEventListener("hashchange", moved)
    return () => removeEventListener("hashchange", moved)
  }

  // How much of the layout viewport's foot the on-screen keyboard covers, in CSS pixels, as the visual viewport leaves it:
  // what a page puts in its surroundings' input as the sheet's `Inset`. The page's edge sends it as it is; the program makes
  // it once (`Inset`), so a viewport that is taller than the window counts as none.
  export const inset = (): number => {
    const v = window.visualViewport
    return v === null ? 0 : window.innerHeight - v.height - v.offsetTop
  }

  // The visual viewport moved or changed size, as it does when the keyboard opens or the page is pinched: `moved` is called
  // at each, and the returned function stops it. Like `hashchange`, a source of a page's surroundings.
  export const viewport = (moved: () => void): (() => void) => {
    const v = window.visualViewport
    if (v === null) return () => {}
    v.addEventListener("resize", moved)
    v.addEventListener("scroll", moved)
    return () => (v.removeEventListener("resize", moved), v.removeEventListener("scroll", moved))
  }

  // Calls `then` with the instant (epoch ms) once the browser has painted what the program's last step drew: after two
  // frames, since the first only schedules the paint. A sheet's motion starts here and not at its flip, because a first
  // Typst compile holds the main thread for up to 0.6 s and a motion begun before it would be over when the sheet appeared.
  export const painted = (then: (instant: number) => void): (() => void) => {
    let f = requestAnimationFrame(() => {
      f = requestAnimationFrame(() => then(Date.now()))
    })
    return () => cancelAnimationFrame(f)
  }

  // The next frame is asked before this one is answered: the answer may end the source, which cancels the next.
  export const frames = (ask: Handle, send: Send): (() => void) => {
    let f = requestAnimationFrame(function tick() {
      f = requestAnimationFrame(tick)
      send({ type: "Answered", ask, answer: effects.done(null) })
    })
    return () => cancelAnimationFrame(f)
  }
}
export default sources
