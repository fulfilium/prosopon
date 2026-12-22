// A Rust program in the tab: its patches painted, each effect handed to the host, one input at a time.

import { EVENTS, type Handle, type SubPatch } from "../wire/generated/viewtree"
import announce from "./announce"
import deliver, { named } from "./deliver"
import grow from "./grow"
import mailbox from "./mailbox"
import painter from "./painter"
import scroll from "./scroll"
import still from "./still"
import { measure } from "./measure"

export namespace run {
  export type Module = {
    readonly first: () => Uint8Array
    readonly input: (json: string) => Uint8Array | undefined
    readonly reply: (json: string, text: Uint8Array) => Uint8Array | undefined
    // The painted elements in view, by id; the patches of the held readings that this lets through.
    readonly look: (ids: Uint32Array) => Uint8Array | undefined
    // Takes the held readings, in order, whatever they move.
    readonly show: () => Uint8Array | undefined
    // How many rows the held reading would change; 0 when none is held.
    readonly waiting: () => number
    readonly event: (id: number, on: number, words: string, at: number | undefined) => Uint8Array | undefined
    readonly effects: () => string
    // The turn of the person's own step just taken, once; none for any other step.
    readonly turn: () => number | undefined
    // The box wrote `object` for the turn: the turn is pending until a state it holds ends it.
    readonly wrote: (turn: number, object: string) => void
    readonly subs: () => string
    readonly asked: (handle: number) => string | undefined
    // The host will not answer the effect that carries the handle.
    readonly let_go: (handle: number) => Uint8Array
    readonly free: () => void
  }
  /** `letGo` tells the page that the effect will not be answered, and paints what that changes. */
  export type Handler<I, E> = (effect: E, send: (input: I) => void, letGo: (ask: Handle) => void, wrote: (object: string) => void) => void
  export type Patched<K, V> = SubPatch<K, V>
  export type T<I> = { readonly send: (input: I) => void; readonly letGo: (ask: Handle) => void; readonly show: () => void; readonly destroy: () => void }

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
    // Told after each step with how many rows the reading held back would change.
    held: (rows: number) => void = () => {},
  ): T<I> => {
    let live = true
    const inputs = mailbox.of<I>(input => (live ? void step(named(page, input), () => deliver(page, input), input) : undefined))
    // A step that `holds` the rows in view gives the first of them its place again after its patches.
    const step = (name: string, patches: () => Uint8Array | undefined, input: I | null = null, holds = false): boolean =>
      inputs.turn(() => {
        if (!live) return false
        const t0 = performance.now()
        const place = holds && drawn() ? still.seen(box(), root, dom.id) : []
        const bytes = patches()
        const wasm = performance.now() - t0
        held(page.waiting())
        if (bytes === undefined) return false
        const effects = parse<E>(page.effects())
        const measured = drawn()
        const kept = measured && effects.some(keeps) ? scroll.anchor(box()) : null
        dom.apply(bytes)
        if (measured) (grow.all(root), scroll.settle(box()))
        if (kept !== null) scroll.keep(kept)
        if (place.length > 0) still.keep(box(), place)
        // Its listeners change before any of its effects is performed, so an effect may name one the step starts.
        const s0 = performance.now()
        const patched = parse<Patched<K, V>>(page.subs())
        patched.forEach(p => subscribe(p, send))
        measure("page:subs", s0, { patches: patched.length })
        painted(input, patched)
        measure("painter:step", t0, { step: name, bytes: bytes.length, effects: effects.length, wasm })
        const turn = page.turn()
        const wrote = (object: string): void => (live && turn !== undefined ? page.wrote(turn, object) : undefined)
        for (const e of effects) handle(e, send, letGo, wrote)
        looked()
        return true
      })
    const send = inputs.send
    const guarded = (on: number, at: number | null): boolean => {
      const control = at === null || EVENTS[on] !== "intent" ? undefined : dom.node(at)
      return drawn() && control instanceof Element && still.guarded(box(), control)
    }
    const dom = painter.create(root, foreign, door, (id, on, words, at) => guarded(on, at) || (announce.shared().reset(), step("event", () => page.event(id, on, words, at ?? undefined))), gone, refresh, layer)
    // A control pressed for an ask that is let go is no longer busy.
    const letGo = (ask: Handle): void => void inputs.turn(() => (live ? dom.apply(page.let_go(ask)) : undefined))
    // What is in view is told to the page once a frame after it may have changed: a step, a scroll, a resize. Only a change
    // is told, and what it lets through is painted like any step.
    let told = ""
    let due = false
    let last: readonly still.Seen[] = []
    const looked = (): void => {
      if (due) return
      due = true
      requestAnimationFrame(() => {
        due = false
        if (!live || !drawn()) return
        const shown = still.seen(box(), root, dom.id)
        still.noted(box(), last, shown)
        last = shown
        const ids = still.ids(shown, dom.id)
        const key = ids.join()
        if (key === told) return
        told = key
        step("look", () => page.look(ids))
      })
    }
    const unheard = scroll.of(box()).hear(looked)
    window.addEventListener("resize", looked)
    const unwatched = grow.watch(root)
    step("first", () => page.first())
    // The height of the line for writes kept on this device, as `--kept`: what else sticks to the foot stands above it.
    const kept = new ResizeObserver(([line]) => root.style.setProperty("--kept", `${line?.borderBoxSize[0]?.blockSize ?? 0}px`))
    const line = root.querySelector(".pinned")
    if (line !== null) kept.observe(line)
    return {
      send,
      letGo,
      show: () => void step("show", () => page.show(), null, true),
      destroy: () => ((live = false), unheard(), window.removeEventListener("resize", looked), unwatched(), kept.disconnect(), dom.destroy(), page.free()),
    }
  }
}
export default run
