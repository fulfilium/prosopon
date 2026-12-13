// What a screen reader is told: two live regions, one for each politeness, in the document from the start, and the law
// of what goes into them. The same words twice in a row are said once; `reset` (the reader acted) forgets the last words,
// so a refusal that comes back after a fix is said again.

import type { Politeness } from "../wire/generated/prosopon"

export namespace announce {
  export type Regions = { readonly [P in Politeness]: (words: string) => void }
  export type T = { readonly say: (words: string, politeness: Politeness) => void; readonly reset: () => void }

  export const announcer = (regions: Regions): T => {
    let last: string | undefined
    return {
      say: (words, politeness) => {
        if (words === last) return
        last = words
        regions[politeness](words)
      },
      reset: () => {
        last = undefined
      },
    }
  }

  // A region a reader hears and a sighted person does not see. Each set of words is a new node, so a reader hears
  // words that equal the ones the region held before.
  const region = (within: HTMLElement, role: "status" | "alert", live: "polite" | "assertive"): ((words: string) => void) => {
    const node = document.createElement("div")
    node.setAttribute("role", role)
    node.setAttribute("aria-live", live)
    node.style.cssText = "position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap"
    within.append(node)
    return words => node.replaceChildren(words)
  }

  let kept: T | undefined

  // The page's announcer, whose regions are made the first time it is asked for.
  export const shared = (): T => (kept ??= announcer({ Polite: region(document.body, "status", "polite"), Assertive: region(document.body, "alert", "assertive") }))
}
export default announce
