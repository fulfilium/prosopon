// The host's edge of a gesture: the browser's pointer and key events, parsed once into the `PointerEvent` of
// `crates/components` (the sum its machine hears, written to `wire/generated/components.ts`), and the places the machine
// may hit. A node is driven by a gesture when it carries `data-gesture`; its region is named by its place among such nodes in
// document order. Nothing else of the browser reaches the machine, and a pointer's `click` is not heard at all.

import type { PointerEvent as Parsed } from "../wire/generated/components"

export namespace pointer {
  // What a page needs of an event, so a test can stand in for the browser's.
  export type Raw =
    | { readonly type: "pointerdown" | "pointermove" | "pointerup"; readonly pointerId: number; readonly button: number; readonly clientX: number; readonly clientY: number; readonly timeStamp: number }
    | { readonly type: "pointercancel"; readonly pointerId: number }
    | { readonly type: "scroll" }
    | { readonly type: "keydown"; readonly key: string; readonly repeat: boolean }

  // A rectangle in the viewport's points.
  export type Region = { readonly x: number; readonly y: number; readonly w: number; readonly h: number }

  // `null` for what no gesture is made of: a pointer's other buttons, and keys but Enter and Space.
  export const parse = (ev: Raw): Parsed | null => {
    switch (ev.type) {
      case "pointerdown":
      case "pointermove":
      case "pointerup": {
        const type = ev.type === "pointerdown" ? "Down" : ev.type === "pointermove" ? "Move" : "Up"
        if (type !== "Move" && ev.button !== 0) return null
        return { type, pointer: ev.pointerId, x: ev.clientX, y: ev.clientY, ms: Math.round(ev.timeStamp) }
      }
      case "pointercancel":
        return { type: "Cancel", pointer: ev.pointerId }
      case "scroll":
        return { type: "Scroll" }
      case "keydown": {
        const key = ev.key === "Enter" ? "Enter" : ev.key === " " ? "Space" : null
        return key === null ? null : { type: "Key", key, held: ev.repeat ? "Repeating" : "Fresh" }
      }
    }
  }

  const driven = (root: ParentNode): Element[] => [...root.querySelectorAll("[data-gesture]")]

  // The regions of the nodes a gesture drives, in document order: the scene's region `n` is the `n`th of them.
  export const regions = (root: ParentNode): Region[] =>
    driven(root).map(e => {
      const r = e.getBoundingClientRect()
      return { x: r.left, y: r.top, w: r.width, h: r.height }
    })

  // What `listen` tells: the event, where the nodes are now, and which one holds the focus (for a key).
  export type Heard = { readonly event: Parsed; readonly regions: Region[]; readonly focused: number | null }

  export const listen = (root: HTMLElement, tell: (heard: Heard) => void): (() => void) => {
    const hear = (ev: Raw, focus: Element | null): void => {
      const event = parse(ev)
      if (event === null) return
      const nodes = driven(root)
      tell({ event, regions: regions(root), focused: focus === null ? null : nodes.indexOf(focus) })
    }
    const pointing = (ev: Event): void => hear(ev as unknown as Raw, null)
    const keying = (ev: KeyboardEvent): void => {
      const raw = ev as unknown as Raw
      const at = ev.target instanceof Element ? ev.target.closest("[data-gesture]") : null
      if (at === null || !root.contains(at)) return
      hear(raw, at)
      if (parse(raw) !== null) ev.preventDefault()
    }
    const names = ["pointerdown", "pointermove", "pointerup", "pointercancel"] as const
    for (const n of names) root.addEventListener(n, pointing)
    root.addEventListener("keydown", keying)
    const scrolled = (ev: Event): void => hear(ev as unknown as Raw, null)
    document.addEventListener("scroll", scrolled, { capture: true, passive: true })
    return () => {
      for (const n of names) root.removeEventListener(n, pointing)
      root.removeEventListener("keydown", keying)
      document.removeEventListener("scroll", scrolled, { capture: true })
    }
  }
}
export default pointer
