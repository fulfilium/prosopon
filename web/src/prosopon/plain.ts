// Mounting a page that is always on screen and owns no layer, which is every field of `host.Spec` an application like that
// would write the same way. It draws no foreign part unless the application gives `parts`. It also holds the notice such a
// page shows and the answer it gives a path it serves nothing at.

import type { Answer } from "../wire/generated/viewtree"
import announce from "./announce"
import effects from "./effects"
import floor from "./floor"
import host from "./host"
import toasts from "./toast"
import tokens from "./tokens"

export namespace plain {
  // What such an application still says: its program, its door, its handlers, and how it listens and reads its surroundings.
  // `parts` says how it draws each foreign part and what it stops when one goes; left out, the page has no foreign part.
  export type Spec<I extends host.Input, E extends host.Effect, K, V, X> = Omit<host.Spec<I, E, K, V, X>, "parts" | "layer" | "keeps" | "standing" | "hid" | "showed" | "painted" | "updates"> & {
    readonly parts?: host.Spec<I, E, K, V, X>["parts"]
  }

  const noParts: host.Spec<host.Input, host.Effect, never, never, never>["parts"] = { draw: () => document.createTextNode(""), gone: () => {}, refresh: () => false }

  export const mount = <I extends host.Input, E extends host.Effect, K, V, X>(spec: Spec<I, E, K, V, X>, root: HTMLElement): host.Mounted => {
    floor.watch()
    return host.mount<I, E, K, V, X>(
      {
        ...spec,
        parts: spec.parts ?? noParts,
        layer: null,
        keeps: () => false,
        standing: { shown: () => "Drawn", hear: () => () => {} },
        hid: () => {},
        showed: () => {},
        painted: () => {},
        updates,
      },
      root,
    )
  }

  // The notice that stands while a reading waits is hidden while an act's own notice is up, and shown again after.
  const settle = (within: HTMLElement): void => {
    const line = within.querySelector<HTMLElement>(".toast.standing")
    if (line !== null) line.hidden = within.querySelector(".toast:not(.standing):not([hidden])") !== null
  }

  // "N updates" with a button that shows them, for as long as rows wait; none when 0.
  export const updates: host.Spec<host.Input, host.Effect, never, never, never>["updates"] = (rows, show, within) => {
    const line = within.querySelector<HTMLElement>(".toast.standing")
    if (rows === 0) return line?.remove()
    const words = `${rows} ${rows === 1 ? "update" : "updates"}`
    const text = line?.querySelector("span")
    if (text) return void (text.textContent = words)
    const fresh = document.createElement("div")
    fresh.className = "toast standing"
    fresh.append(Object.assign(document.createElement("span"), { textContent: words }))
    const button = document.createElement("button")
    button.textContent = "Show"
    button.onclick = show
    fresh.append(button)
    within.append(fresh)
    settle(within)
    announce.shared().say(words, "Polite")
  }

  // One notice at a time in the page's root, which goes after `--m-toast`; `action` adds a button that does it and
  // removes the notice. It is not a live region: the host's `Toast` and `Offer` handlers say the words through theirs.
  const notices = new WeakMap<HTMLElement, toasts.Host>()
  const noticesIn = (within: HTMLElement): toasts.Host => {
    const held = notices.get(within)
    if (held !== undefined) return held
    const box = Object.assign(document.createElement("div"), { className: "toast", hidden: true })
    within.append(box)
    const made = toasts.host({ box: () => box, now: () => performance.now(), anchor: () => {}, changed: () => settle(within) })
    notices.set(within, made)
    return made
  }

  export const toast: effects.Ports["toast"] = (words, action, within) =>
    noticesIn(within).act(words, action && { ...action, lasts: tokens.ms("--m-toast") })

  export const refused = (path: string): Answer => ({ type: "Refused", status: 404, words: `no such path: ${path}` })

  // The handler of an effect the page has no use for: it tells the reader which one was asked.
  export const nowhere = <I extends host.Input, X extends { readonly box: () => Element }>(e: host.Effect, at: host.At<I, X>): void => {
    effects.notice(toast, `This page has no ${e.type}.`, "Assertive", undefined, at.root)
  }
}
export default plain
