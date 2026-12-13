// Mounting a page that is always on screen and owns no layer, which is every field of `host.Spec` an application like that
// would write the same way. It draws no foreign part unless the application gives `parts`. It also holds the notice such a
// page shows and the answer it gives a path it serves nothing at.

import type { Answer } from "../wire/generated/viewtree"
import announce from "./announce"
import type effects from "./effects"
import host from "./host"

export namespace plain {
  // What such an application still says: its program, its door, its handlers, and how it listens and reads its surroundings.
  // `parts` says how it draws each foreign part and what it stops when one goes; left out, the page has no foreign part.
  export type Spec<I extends host.Input, E extends host.Effect, K, V, X> = Omit<host.Spec<I, E, K, V, X>, "parts" | "layer" | "keeps" | "standing" | "hid" | "showed" | "painted"> & {
    readonly parts?: host.Spec<I, E, K, V, X>["parts"]
  }

  const noParts: host.Spec<host.Input, host.Effect, never, never, never>["parts"] = { draw: () => document.createTextNode(""), gone: () => {}, refresh: () => false }

  export const mount = <I extends host.Input, E extends host.Effect, K, V, X>(spec: Spec<I, E, K, V, X>, root: HTMLElement): host.Mounted =>
    host.mount<I, E, K, V, X>(
      {
        ...spec,
        parts: spec.parts ?? noParts,
        layer: null,
        keeps: () => false,
        standing: { shown: () => "Drawn", hear: () => () => {} },
        hid: () => {},
        showed: () => {},
        painted: () => {},
      },
      root,
    )

  // A notice in the page's root that goes after five seconds; `action` adds a button that does it and removes the notice.
  // It is not a live region: the host's `Toast` and `Offer` handlers say the words through theirs.
  export const toast: effects.Ports["toast"] = (words, action, within) => {
    const notice = document.createElement("div")
    notice.className = "toast"
    notice.append(words)
    if (action !== undefined) {
      const button = document.createElement("button")
      button.textContent = action.label
      button.onclick = () => (action.onClick(), notice.remove())
      notice.append(button)
    }
    within.append(notice)
    setTimeout(() => notice.remove(), 5000)
  }

  export const refused = (path: string): Answer => ({ type: "Refused", status: 404, words: `no such path: ${path}` })

  // The handler of an effect the page has no use for: it tells the reader which one was asked.
  export const nowhere = <I extends host.Input, X extends { readonly box: () => Element }>(e: host.Effect, at: host.At<I, X>): void => {
    const words = `This page has no ${e.type}.`
    toast(words, undefined, at.root)
    announce.shared().say(words, "Assertive")
  }
}
export default plain
