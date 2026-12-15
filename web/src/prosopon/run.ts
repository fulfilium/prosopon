// A Rust program in the tab: its patches painted, each effect handed to the host, one input at a time.

import type { Handle, SubPatch } from "../wire/generated/viewtree"
import announce from "./announce"
import deliver, { named } from "./deliver"
import grow from "./grow"
import mailbox from "./mailbox"
import painter from "./painter"
import scroll from "./scroll"
import { measure } from "./measure"

export namespace run {
  export type Module = {
    readonly first: () => Uint8Array
    readonly input: (json: string) => Uint8Array | undefined
    readonly reply: (json: string, text: Uint8Array) => Uint8Array | undefined
    readonly event: (id: number, on: number, words: string, at: number | undefined) => Uint8Array | undefined
    readonly effects: () => string
    readonly subs: () => string
    readonly asked: (handle: number) => string | undefined
    // The host will not answer the effect that carries the handle.
    readonly let_go: (handle: number) => Uint8Array
    readonly free: () => void
  }
  /** `letGo` tells the page that the effect will not be answered, and paints what that changes. */
  export type Handler<I, E> = (effect: E, send: (input: I) => void, letGo: (ask: Handle) => void) => void
  export type Patched<K, V> = SubPatch<K, V>
  export type T<I> = { readonly send: (input: I) => void; readonly letGo: (ask: Handle) => void; readonly destroy: () => void }

  // Serde prints the effects and `SubPatch` sums the handlers' types are generated from, so they need no decoder.
  const parse = <E>(json: string): readonly E[] => JSON.parse(json)

  // `page:subs` is the host taking and applying a step's subscription patches; `painter:step` is the whole step, `wasm` of it the
  // program's own (update, view, diff, subscriptions and their prints).
  // A step with an effect that `keeps` holds the box `box` finds (a page's own once drawn) at its distance from the end
  // across its patches, before any of its effects is handled (a `Focus` of the same step moves the box after); only such
  // a step reads layout before its patches, so the others' patches are laid out by the frame.
  export const start = <I extends { readonly type: string; readonly ask?: Handle }, E, K, V>(
    root: HTMLElement,
    page: Module,
    foreign: painter.Foreign,
    door: painter.Door,
    handle: Handler<I, E>,
    subscribe: (patch: Patched<K, V>, send: (input: I) => void) => void,
    keeps: (effect: E) => boolean,
    gone: ((n: Node) => void) | undefined,
    box: () => Element,
    refresh?: painter.Refresh,
    layer: HTMLElement | null = null,
    // Whether the page is in the document; out of it, nothing is measured, since every box there is empty.
    drawn: () => boolean = () => true,
    // Told after each step is painted and its listeners changed: the input it delivered (none for the first step or an
    // event), and the subscription patches it sent.
    painted: (input: I | null, patched: readonly Patched<K, V>[]) => void = () => {},
  ): T<I> => {
    let live = true
    const inputs = mailbox.of<I>(input => (live ? void step(named(page, input), () => deliver(page, input), input) : undefined))
    const step = (name: string, patches: () => Uint8Array | undefined, input: I | null = null): boolean =>
      inputs.turn(() => {
        if (!live) return false
        const t0 = performance.now()
        const bytes = patches()
        const wasm = performance.now() - t0
        if (bytes === undefined) return false
        const effects = parse<E>(page.effects())
        const measured = drawn()
        const kept = measured && effects.some(keeps) ? scroll.anchor(box()) : null
        dom.apply(bytes)
        if (measured) (grow.all(root), scroll.settle(box()))
        if (kept !== null) scroll.keep(kept)
        // Its listeners change before any of its effects is performed, so an effect may name one the step starts.
        const s0 = performance.now()
        const patched = parse<Patched<K, V>>(page.subs())
        patched.forEach(p => subscribe(p, send))
        measure("page:subs", s0, { patches: patched.length })
        painted(input, patched)
        measure("painter:step", t0, { step: name, bytes: bytes.length, effects: effects.length, wasm })
        for (const e of effects) handle(e, send, letGo)
        return true
      })
    const send = inputs.send
    const dom = painter.create(root, foreign, door, (id, on, words, at) => (announce.shared().reset(), step("event", () => page.event(id, on, words, at ?? undefined))), gone, refresh, layer)
    // A control pressed for an ask that is let go is no longer busy.
    const letGo = (ask: Handle): void => void inputs.turn(() => (live ? dom.apply(page.let_go(ask)) : undefined))
    const unwatched = grow.watch(root)
    step("first", () => page.first())
    return { send, letGo, destroy: () => ((live = false), unwatched(), dom.destroy(), page.free()) }
  }
}
export default run
