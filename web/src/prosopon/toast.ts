import floor from "./floor"
import names from "./names"
import stay from "./stay"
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
  // notice is shown at once. A notice with a button that it covers comes back when it ends, for the time that is left.
  export type Notice =
    | { readonly type: "Act"; readonly message: string; readonly action?: Action; readonly within?: Element }
    | { readonly type: "Aside"; readonly message: string }
  export type Act = Extract<Notice, { type: "Act" }>
  type Aside = Extract<Notice, { type: "Aside" }>

  type Standing<N> = { readonly notice: N; readonly until: number }

  // `under`: the notices with a button that the shown one covers, the newest first. `asides`: the one that waits, or none.
  export type T =
    | { readonly type: "Hidden" }
    | { readonly type: "Aside"; readonly shown: Standing<Aside> }
    | { readonly type: "Act"; readonly shown: Standing<Act>; readonly under: readonly Standing<Act>[]; readonly asides: readonly [] | readonly [Aside] }

  // `Ended`: the dwell ran out, or the person used the button. `Withdrawn`: what the notice says no longer holds.
  export type Event =
    | { readonly type: "Offered"; readonly notice: Notice; readonly at: number }
    | { readonly type: "Withdrawn"; readonly notice: Notice; readonly at: number }
    | { readonly type: "Ended"; readonly at: number }

  export const HIDDEN: T = { type: "Hidden" }

  // A notice with a button lasts as long as the button; any other lasts `dwell` (`--m-toast`).
  const lasts = (n: Notice, dwell: number): number => (n.type === "Act" && n.action !== undefined ? n.action.lasts : dwell)
  const standing = <N extends Notice>(notice: N, at: number, dwell: number): Standing<N> => ({ notice, until: at + lasts(notice, dwell) })

  // What stands at `at` of these acts, the newest first, and after them the aside.
  const left = (acts: readonly Standing<Act>[], asides: readonly [] | readonly [Aside], at: number, dwell: number): T => {
    const [first, ...under] = acts.filter(({ until }) => at < until)
    if (first !== undefined) return { type: "Act", shown: first, under, asides }
    const [aside] = asides
    return aside === undefined ? HIDDEN : { type: "Aside", shown: standing(aside, at, dwell) }
  }

  export const step = (t: T, e: Event, dwell: number): T => {
    switch (e.type) {
      case "Ended":
        return t.type === "Act" ? left(t.under, t.asides, e.at, dwell) : HIDDEN
      case "Withdrawn":
        if (t.type === "Act") return left([t.shown, ...t.under].filter(({ notice }) => notice !== e.notice), t.asides, e.at, dwell)
        return shown(t) === e.notice ? HIDDEN : t
      case "Offered": {
        const now = t.type === "Act" ? left([t.shown, ...t.under], t.asides, e.at, dwell) : t
        const n = e.notice
        if (n.type === "Aside") return now.type === "Act" ? { ...now, asides: [n] } : { type: "Aside", shown: standing(n, e.at, dwell) }
        const covered = now.type === "Act" ? [now.shown, ...now.under].filter(({ notice }) => notice.action !== undefined) : []
        return { type: "Act", shown: standing(n, e.at, dwell), under: covered, asides: now.type === "Act" ? now.asides : [] }
      }
    }
  }

  export const shown = (t: T): Notice | null => (t.type === "Hidden" ? null : t.shown.notice)

  export type Spec = {
    // The element the notice is drawn in, which stays in the document and is hidden while there is none.
    readonly box: () => HTMLElement
    readonly now: () => number
    // After the box shows another notice, or none.
    readonly changed: () => void
  }

  export type Host = {
    // The answer to what the person just did, in `within` when it came from there. The function it gives withdraws that
    // notice, and does nothing once it is over.
    readonly act: (message: string, action?: Action, within?: Element) => () => void
    // What moved without the person.
    readonly aside: (message: string) => void
  }

  export const host = (spec: Spec): Host => {
    let state: T = HIDDEN
    let clearing = 0

    // A finger's press counts from `from` on; a key's has no detail, and always counts.
    const drawn = (n: Notice, from: number, until: number): (string | HTMLElement)[] => {
      if (n.type === "Aside" || n.action === undefined) return [n.message]
      const action = n.action
      const button = document.createElement("button")
      button.type = "button"
      button.className = names.of("toastact")
      button.textContent = action.label
      button.addEventListener("click", ev => {
        // A click that raced the timeout by a tick fires nothing.
        if (spec.now() >= until) return
        if (ev.detail !== 0 && spec.now() < from) return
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
      // A notice that comes back puts its button where another stood, so a second tap there was not meant for it.
      const from = e.type === "Offered" ? e.at : e.at + stay.WINDOW_MS
      if (now !== was && now !== null && state.type !== "Hidden") (floor.answer(box, now.type === "Act" ? now.within : undefined), box.replaceChildren(...drawn(now, from, state.shown.until)))
      box.hidden = now === null
      // It fades for a moment yet, and its button hears no key in that moment.
      box.inert = now === null
      if (now !== was) spec.changed()
      window.clearTimeout(clearing)
      if (state.type !== "Hidden") clearing = window.setTimeout(() => settle({ type: "Ended", at: spec.now() }), Math.max(0, state.shown.until - spec.now()))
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
