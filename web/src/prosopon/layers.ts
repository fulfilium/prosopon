// The browser's edge of a stack of layers (`components::stack::Stack`). A layer declares itself in the document with
// `data-layer` (its name) and `data-opener` (the `data-field` that had the focus before it, none for the page), as
// `Sheet::drawn` does. The stack orders the layers, and this file does the two things it tells: Escape, a tap on the
// scrim and a pull on the grabber (`pull.ts`) ask the head to shut itself, and a layer that has gone gives its focus
// back. Tab stays in the head and in what the head leaves free to press.

import type { Opener, StackEvent, StackReading, StackTold } from "../wire/generated/components"
import floor from "./floor"
import focus from "./focus"
import names from "./names"
import pull from "./pull"
import scroll from "./scroll"
import stay from "./stay"

export namespace layers {
  // The stack the application's wasm exports through `export_circuit!`, whose layer names are its own.
  export type Stack = { step(event: string): string; reading(): string }

  export type Spec = {
    // Whether something on the page takes this Escape itself, as a menu of completions does to close.
    readonly claims: (event: KeyboardEvent) => boolean
  }

  const named = (layer: string): HTMLElement | null => document.querySelector<HTMLElement>(`[data-layer="${CSS.escape(layer)}"]`)

  // The control that shuts a layer: the one that names it in `data-dismisses`, else the header button of its disclosure,
  // which is open while the layer is.
  const shut = (layer: string, root: HTMLElement): void =>
    (document.querySelector<HTMLElement>(`[data-dismisses="${CSS.escape(layer)}"]`) ?? root.querySelector<HTMLElement>('button[aria-expanded="true"]'))?.click()

  const opening = (root: HTMLElement): Opener => {
    const name = root.dataset.opener
    return name === undefined ? { type: "Page" } : { type: "Field", name }
  }

  // Focus is stranded when it fell to the body or sits in what no longer shows, as the layer that went had it. A page
  // that took it in the same step, as one does for the key a palette row hands it, keeps it.
  const stranded = (): boolean => {
    const at = document.activeElement
    return at === null || at === document.body || (at instanceof HTMLElement && !at.checkVisibility())
  }

  // The page's own opener has no name, so it is the element that had the focus as the layer came (`before`).
  const refocus = (opener: Opener, before: Element | null): void => {
    if (!stranded()) return
    floor.read()
    if (opener.type === "Field") document.querySelector<HTMLElement>(`[data-field="${CSS.escape(opener.name)}"]`)?.focus()
    else if (before instanceof HTMLElement) before.focus({ preventScroll: true })
  }

  // What had the focus as a layer came. A key can press a control that goes as the layer comes, as the sentence under a
  // bar does (`Topline`): then it is the control that stays and names a region of the layer.
  const from = (root: HTMLElement, hand: boolean): Element | null => {
    const at = document.activeElement
    if (hand || at !== document.body) return at
    return [...root.querySelectorAll("[id]")].flatMap(({ id }) => [...document.querySelectorAll(`[aria-controls="${CSS.escape(id)}"]`)])[0] ?? at
  }

  // What stands at an edge of the window and is in no layer. As in `floor.ts`, a tile's head is not the window's, and the
  // window's foot is that of every tile too.
  const stands = (edge: "[data-head]" | "[data-foot]"): readonly HTMLElement[] =>
    [...document.querySelectorAll<HTMLElement>(edge)].filter(e => e.closest("[data-layer]") === null)

  // What can be pressed while `root` is the head: the things at the window's head, `root`, the things at its foot. A
  // sheet at the foot covers the window, and one at the head leaves both edges free.
  export const free = (root: HTMLElement): readonly HTMLElement[] =>
    root.dataset.edge === "head" ? [...stands("[data-head]").filter(e => scroll.tileOf(e) === null), root, ...stands("[data-foot]")] : [root]

  // Tab goes round the controls of what is free, and never to the page under the scrim. The browser moves inside a part.
  // From elsewhere, as after a press on plain words, it goes into the head.
  const tab = (event: KeyboardEvent, root: HTMLElement): void => {
    const [step, first, last] = event.shiftKey ? [-1, -1, 0] : [1, 0, -1]
    const parts = free(root).map(focus.focusables).filter(controls => controls.length > 0)
    const active = document.activeElement
    const at = parts.findIndex(controls => controls.some(control => control === active))
    if (at >= 0 && parts[at]?.at(last) !== active) return
    event.preventDefault()
    const next = at < 0 ? focus.focusables(root) : parts.at((at + step) % parts.length)
    next?.at(first)?.focus()
  }

  export const install = (stack: Stack, spec: Spec): void => {
    const step = (event: StackEvent<string>, before: Element | null = null): void => {
      const told: StackTold<string> = JSON.parse(stack.step(JSON.stringify(event)))
      if (told.type === "Dismiss") {
        const root = named(told.layer)
        if (root !== null) shut(told.layer, root)
      } else if (told.type === "Focus") refocus(told.opener, before)
    }
    const order = (): readonly string[] => {
      const reading: StackReading<string> = JSON.parse(stack.reading())
      return reading.layers
    }
    // Whether a hand did the last thing, and not a key: then the layer it opened takes the focus without a ring.
    let hand = false
    // Each layer that is up, with what had the focus as it came.
    const up = new Map<string, Element | null>()
    // What the document shows is the truth, so a layer drawn again, or restored with its page, is the same layer.
    const look = (): void => {
      const present = new Map<string, HTMLElement>()
      for (const root of document.querySelectorAll<HTMLElement>("[data-layer]")) if (root.dataset.layer !== undefined) present.set(root.dataset.layer, root)
      // First the ones that went: a sheet that takes the place of another came from where that one did.
      for (const [layer, before] of [...up]) {
        if (present.has(layer)) continue
        up.delete(layer)
        step({ type: "Closed", layer }, before)
      }
      for (const [layer, root] of present) {
        if (up.has(layer)) continue
        up.set(layer, from(root, hand))
        stay.stands(root)
        step({ type: "Opened", layer, opener: opening(root) })
        // The head takes the focus and stays at its top; a layer that put it in a field of its own already has it.
        if (!root.contains(document.activeElement)) focus.focusables(root)[0]?.focus({ preventScroll: true, focusVisible: !hand })
      }
    }
    new MutationObserver(look).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["data-layer"] })
    look()
    document.addEventListener(
      "keydown",
      event => {
        hand = false
        if (event.isComposing || order().length === 0) return
        if (event.key === "Escape" && !spec.claims(event)) {
          event.preventDefault()
          event.stopImmediatePropagation()
          step({ type: "Key", key: "Escape" })
        } else if (event.key === "Tab") {
          const head = order()[0]
          const root = head === undefined ? null : named(head)
          if (root !== null) tab(event, root)
        }
      },
      true,
    )
    // A press on what opens a layer from the head leaves the focus where it is, in a field too, so the layer gives it
    // back there.
    // Not only a mouse's: a finger beside another makes no `mousedown`.
    document.addEventListener("pointerdown", () => (hand = true), true)
    document.addEventListener("mousedown", event => {
      if (event.target instanceof Element && event.target.closest("[data-head] [aria-controls]") !== null) event.preventDefault()
    })
    pull.install(() => step({ type: "Scrim" }))
    document.addEventListener(
      "click",
      event => {
        if (event.target instanceof Element && event.target.closest(names.at(".sheet-layer > .scrim")) !== null) step({ type: "Scrim" })
      },
      true,
    )
  }
}
export default layers
