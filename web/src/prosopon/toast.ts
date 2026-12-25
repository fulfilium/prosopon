import floor from "./floor"
import names from "./names"
import tokens from "./tokens"

// One line over the foot of where the person is: the answer to their act (a refusal in the server's words, an Undo for as
// long as the action lasts), or an aside about what moved without them. It is fixed, so it moves no content.

export namespace toast {
  export type Action = {
    readonly label: string
    readonly onClick: () => void
    // How long the button stays, in ms.
    readonly lasts: number
  }

  // An aside never replaces an act's notice while it dwells: it waits, the newest alone, until that notice ends. An act's
  // notice is shown at once.
  export type Notice =
    | { readonly type: "Act"; readonly message: string; readonly action?: Action; readonly within?: Element }
    | { readonly type: "Aside"; readonly message: string }
  export type Act = Extract<Notice, { type: "Act" }>

  export type T =
    | { readonly type: "Hidden" }
    | { readonly type: "Shown"; readonly notice: Notice; readonly until: number }
    | { readonly type: "Holding"; readonly notice: Act; readonly until: number; readonly aside: string }

  // `Ended`: the dwell ran out, or the person used the button. `Withdrawn`: what the notice says no longer holds.
  export type Event =
    | { readonly type: "Offered"; readonly notice: Notice; readonly at: number }
    | { readonly type: "Withdrawn"; readonly notice: Notice; readonly at: number }
    | { readonly type: "Ended"; readonly at: number }

  export const HIDDEN: T = { type: "Hidden" }

  // A notice with a button lasts as long as the button; any other lasts `dwell` (`--m-toast`).
  const lasts = (n: Notice, dwell: number): number => (n.type === "Act" && n.action !== undefined ? n.action.lasts : dwell)
  const shownFor = (n: Notice, at: number, dwell: number): T => ({ type: "Shown", notice: n, until: at + lasts(n, dwell) })

  const ended = (t: T, at: number, dwell: number): T => {
    switch (t.type) {
      case "Hidden":
      case "Shown":
        return HIDDEN
      case "Holding":
        return shownFor({ type: "Aside", message: t.aside }, at, dwell)
    }
  }

  export const step = (t: T, e: Event, dwell: number): T => {
    if (e.type === "Ended") return ended(t, e.at, dwell)
    if (e.type === "Withdrawn") return shown(t) === e.notice ? ended(t, e.at, dwell) : t
    const now = t.type !== "Hidden" && e.at >= t.until ? ended(t, t.until, dwell) : t
    const n = e.notice
    switch (now.type) {
      case "Hidden":
        return shownFor(n, e.at, dwell)
      case "Shown":
        if (n.type === "Aside" && now.notice.type === "Act") return { type: "Holding", notice: now.notice, until: now.until, aside: n.message }
        return shownFor(n, e.at, dwell)
      case "Holding":
        return n.type === "Aside" ? { ...now, aside: n.message } : { type: "Holding", notice: n, until: e.at + lasts(n, dwell), aside: now.aside }
    }
  }

  export const shown = (t: T): Notice | null => (t.type === "Hidden" ? null : t.notice)

  export type Spec = {
    // The element the notice is drawn in, which stays in the document and is hidden while there is none.
    readonly box: () => HTMLElement
    readonly now: () => number
    // After the box shows another notice, or none.
    readonly changed: () => void
  }

  export type Host = {
    // The answer to what the person just did, in `within` when it came from there. The function it gives withdraws that
    // notice, and does nothing once another is shown.
    readonly act: (message: string, action?: Action, within?: Element) => () => void
    // What moved without the person.
    readonly aside: (message: string) => void
  }

  export const host = (spec: Spec): Host => {
    let state: T = HIDDEN
    let clearing = 0

    const drawn = (n: Notice, until: number): (string | HTMLElement)[] => {
      if (n.type === "Aside" || n.action === undefined) return [n.message]
      const action = n.action
      const button = document.createElement("button")
      button.type = "button"
      button.className = names.of("toastact")
      button.textContent = action.label
      button.addEventListener("click", () => {
        // A click that raced the timeout by a tick fires nothing.
        if (spec.now() >= until) return
        settle({ type: "Ended", at: spec.now() })
        action.onClick()
      })
      return [n.message, button]
    }

    // Redrawn only when the notice changes, so a button stays the one the person sees.
    const settle = (e: Event): void => {
      const was = shown(state)
      state = step(state, e, tokens.ms("--m-toast"))
      const now = shown(state)
      const box = spec.box()
      if (now !== was && now !== null && state.type !== "Hidden") (floor.answer(box, now.type === "Act" ? now.within : undefined), box.replaceChildren(...drawn(now, state.until)))
      box.hidden = now === null
      // It fades for a moment yet, and its button hears no key in that moment.
      box.inert = now === null
      if (now !== was) spec.changed()
      window.clearTimeout(clearing)
      if (state.type !== "Hidden") clearing = window.setTimeout(() => settle({ type: "Ended", at: spec.now() }), Math.max(0, state.until - spec.now()))
    }

    return {
      act: (message, action, within) => {
        const notice: Act = { type: "Act", message, ...(action === undefined ? {} : { action }), ...(within === undefined ? {} : { within }) }
        settle({ type: "Offered", notice, at: spec.now() })
        return () => settle({ type: "Withdrawn", notice, at: spec.now() })
      },
      aside: message => settle({ type: "Offered", notice: { type: "Aside", message }, at: spec.now() }),
    }
  }
}
export default toast
