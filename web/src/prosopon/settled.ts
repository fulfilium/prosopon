// The host of `components::Settle`: a mark on screen whose share changes settles to the new one over `--motion-settle`,
// asking a frame only while it moves. A mark drawn for the first time rests.

import type { Settle, SettleEvent, SettleQuestion } from "../wire/generated/components"

export namespace settled {
  // The `Settle` the application's wasm exports through `export_machine!`.
  export type Machine = { step(event: string): string | undefined; ask(question: string): string; free(): void }

  // Whether a share is followed at once, or settled by a machine made for the move.
  export type Motion = { readonly type: "Follows" } | { readonly type: "Settles"; readonly make: () => Machine }

  // How a mark shows a share, and which kind of mark it is: a page that draws another kind there draws it again.
  export type Mark = { readonly kind: string; readonly paint: (el: Element, share: number) => void }

  type Moving = { readonly machine: Machine; frame: number }
  type Held = { readonly mark: Mark; share: number; moving: Moving | null }

  const held = new WeakMap<Element, Held>()

  export const watch = (el: Element, share: number, mark: Mark): void => void held.set(el, { mark, share, moving: null })

  // The token is a time in the stylesheet, `0s` with reduced motion.
  const over = (): number => {
    const t = getComputedStyle(document.documentElement).getPropertyValue("--motion-settle").trim()
    return t.endsWith("ms") ? parseFloat(t) : parseFloat(t) * 1000
  }

  const send = (m: Machine, e: SettleEvent): Settle | undefined => {
    const next = m.step(JSON.stringify(e))
    return next === undefined ? undefined : JSON.parse(next)
  }

  const shown = (m: Machine, at: number): number => JSON.parse(m.ask(JSON.stringify({ type: "Shown", at } satisfies SettleQuestion)))

  // At rest at `share`, as a mark that was drawn there.
  const rested = (make: () => Machine, share: number): Machine => {
    const m = make()
    send(m, { type: "Rest", to: share })
    return m
  }

  const end = (el: Element, h: Held, machine: Machine): void => {
    if (h.moving !== null) cancelAnimationFrame(h.moving.frame)
    h.moving = null
    machine.free()
    h.mark.paint(el, h.share)
  }

  const run = (el: Element, h: Held, machine: Machine): void => {
    const tick = (t: number): void => {
      const at = Math.round(t)
      const arrived = send(machine, { type: "Frame", at })
      if (arrived !== undefined) return end(el, h, machine)
      h.mark.paint(el, shown(machine, at))
      h.moving = { machine, frame: requestAnimationFrame(tick) }
    }
    h.moving = { machine, frame: requestAnimationFrame(tick) }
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
    const machine = was?.machine ?? rested(motion.make, from)
    const next = send(machine, { type: "Set", to: share, at: Math.round(performance.now()), over: over() })
    if (next === undefined ? was === null : next.type === "Resting") end(el, h, machine)
    else if (was === null) run(el, h, machine)
    return true
  }

  export const release = (el: Node): void => {
    const h = el instanceof Element ? held.get(el) : undefined
    if (h?.moving != null && el instanceof Element) end(el, h, h.moving.machine)
  }
}
export default settled
