// The host of `components::Settle`: a mark on screen whose share changes settles to the new one over `--m-enter`,
// asking a frame only while it moves. A mark drawn for the first time rests.

import tokens from "./tokens"
import type { Settle, SettleEvent } from "../wire/generated/components"

export namespace settled {
  // The `Settle` the application's wasm exports through `export_circuit!`.
  export type Circuit = { step(event: string): string; shown(at: string): string; free(): void }

  // Whether a share is followed at once, or settled by a circuit made for the move.
  export type Motion = { readonly type: "Follows" } | { readonly type: "Settles"; readonly make: () => Circuit }

  // How a mark shows a share, and which kind of mark it is: a page that draws another kind there draws it again.
  export type Mark = { readonly kind: string; readonly paint: (el: Element, share: number) => void }

  type Moving = { readonly circuit: Circuit; frame: number }
  type Held = { readonly mark: Mark; share: number; moving: Moving | null }

  const held = new WeakMap<Element, Held>()

  export const watch = (el: Element, share: number, mark: Mark): void => void held.set(el, { mark, share, moving: null })

  const send = (m: Circuit, e: SettleEvent): Settle => JSON.parse(m.step(JSON.stringify(e)))

  const shown = (m: Circuit, at: number): number => JSON.parse(m.shown(JSON.stringify(at)))

  // At rest at `share`, as a mark that was drawn there.
  const rested = (make: () => Circuit, share: number): Circuit => {
    const m = make()
    send(m, { type: "Rest", to: share })
    return m
  }

  const end = (el: Element, h: Held, circuit: Circuit): void => {
    if (h.moving !== null) cancelAnimationFrame(h.moving.frame)
    h.moving = null
    circuit.free()
    h.mark.paint(el, h.share)
  }

  const run = (el: Element, h: Held, circuit: Circuit): void => {
    const tick = (t: number): void => {
      const at = Math.round(t)
      if (send(circuit, { type: "Frame", at }).type === "Resting") return end(el, h, circuit)
      h.mark.paint(el, shown(circuit, at))
      h.moving = { circuit, frame: requestAnimationFrame(tick) }
    }
    h.moving = { circuit, frame: requestAnimationFrame(tick) }
  }

  // Whether the node is a mark of this kind that the host watches; else the page draws it again.
  export const retarget = (el: Node, share: number, kind: string, motion: Motion): boolean => {
    const h = el instanceof Element ? held.get(el) : undefined
    if (!(el instanceof Element) || h === undefined || h.mark.kind !== kind) return false
    if (h.share === share) return true
    const from = h.share
    h.share = share
    if (motion.type === "Follows") return (h.mark.paint(el, share), true)
    const was = h.moving
    const circuit = was?.circuit ?? rested(motion.make, from)
    const next = send(circuit, { type: "Set", to: share, at: Math.round(performance.now()), over: tokens.ms("--m-enter") })
    if (next.type === "Resting") end(el, h, circuit)
    else if (was === null) run(el, h, circuit)
    return true
  }

  export const release = (el: Node): void => {
    const h = el instanceof Element ? held.get(el) : undefined
    if (h?.moving != null && el instanceof Element) end(el, h, h.moving.circuit)
  }
}
export default settled
