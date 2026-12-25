// A Rust program in the tab: its patches painted, each effect handed to the host, one input at a time.

import { EVENTS, type Handle, type News, type SubPatch } from "../wire/generated/viewtree"
import announce from "./announce"
import deliver, { named, type Carrying } from "./deliver"
import grow from "./grow"
import mailbox from "./mailbox"
import painter from "./painter"
import scroll from "./scroll"
import still from "./still"
import writes from "./writes"
import { measure } from "./measure"
import names from "./names"

export namespace run {
  export type Module = {
    readonly first: () => Uint8Array
    readonly input: (json: string) => Uint8Array | undefined
    readonly reply: (json: string, text: Uint8Array) => Uint8Array | undefined
    // The painted elements in view, by id; the patches of what this lets the page show.
    readonly look: (anchor: number | undefined, ids: Uint32Array) => Uint8Array | undefined
    // Nobody looks at the page until `show`: a reading builds no view.
    readonly hide: () => void
    // Shows the model now, whatever that moves.
    readonly show: () => Uint8Array | undefined
    // The JSON of a `News`: what the reader is told of what they cannot see.
    readonly news: () => string
    // The element of the first new row out of view, told from then on.
    readonly next_new: () => number | undefined
    readonly event: (id: number, on: number, words: string, at: number | undefined) => Uint8Array | undefined
    readonly effects: () => string
    // The person wrote `object`, on this page or another: it is pending until a state that holds it is heard. The page
    // shows the model now when a state already heard holds it.
    readonly wrote: (object: string) => Uint8Array | undefined
    readonly subs: () => string
    readonly asked: (handle: number) => string | undefined
    // The host will not answer the effect that carries the handle.
    readonly let_go: (handle: number) => Uint8Array
    readonly free: () => void
  }
  /** `letGo` tells the page that the effect will not be answered, and paints what that changes. */
  export type Handler<I, E> = (effect: E, send: (input: I) => void, letGo: (ask: Handle) => void) => void
  export type Patched<K, V> = SubPatch<K, V>
  export type T<I> = { readonly send: (input: I) => void; readonly letGo: (ask: Handle) => void; readonly show: () => void; readonly hide: () => void; readonly catchUp: () => void; readonly destroy: () => void }

  // Serde prints the effects and `SubPatch` sums the handlers' types are generated from, so they need no decoder.
  const parse = <E>(json: string): readonly E[] => JSON.parse(json)

  // `page:subs` is the host taking and applying a step's subscription patches; `painter:step` is the whole step, `wasm` of it the
  // program's own (update, view, diff, subscriptions and their prints).
  // A step with an effect that `keeps` holds the box `box` finds (a page's own once drawn) at its distance from the end
  // across its patches, before any of its effects is handled (a `Focus` of the same step moves the box after); only such
  // a step reads layout before its patches, so the others' patches are laid out by the frame.
  export const start = <I extends Carrying, E, K, V>(
    root: HTMLElement,
    page: Module,
    foreign: painter.Foreign,
    door: painter.Door,
    handle: Handler<I, E>,
    subscribe: (patch: Patched<K, V>, send: (input: I) => void) => void,
    keeps: (effect: E) => boolean,
    gone: painter.Gone | undefined,
    box: () => Element,
    refresh?: painter.Refresh,
    layer: HTMLElement | null = null,
    // Whether the page is drawn; a hidden one is not measured, since out of the document every box is empty. Only `hide`
    // reads it then, which its host calls before the page moves.
    drawn: () => boolean = () => true,
    // Told after each step is painted and its listeners changed: the input it delivered (none for the first step or an
    // event), and the subscription patches it sent.
    painted: (input: I | null, patched: readonly Patched<K, V>[]) => void = () => {},
    // Told once a frame after a step or a scroll, when the page knows what is in view; a hidden page tells nothing.
    told: (news: News) => void = () => {},
  ): T<I> => {
    let live = true
    const inputs = mailbox.of<I>(input => (live ? void step(named(page, input), () => deliver(page, input), input) : undefined))
    // `held` are rows the reader had in view; the first of them still drawn gets its place again after the patches.
    const step = (name: string, patches: () => Uint8Array | undefined, input: I | null = null, cause: scroll.Cause = "Told", held: () => readonly still.Seen[] = () => []): boolean =>
      inputs.turn(() => {
        if (!live) return false
        const t0 = performance.now()
        const place = drawn() ? held() : []
        const bytes = patches()
        const wasm = performance.now() - t0
        if (bytes === undefined) return false
        const effects = parse<E>(page.effects())
        const measured = drawn()
        const kept = measured && effects.some(keeps) ? scroll.anchor(box()) : null
        dom.apply(bytes)
        if (measured) {
          grow.all(root)
          // The model has taken nothing since, so this has no effects or listeners of its own.
          const waited = scroll.settle(box(), cause) ? page.show() : undefined
          if (waited !== undefined) (dom.apply(waited), scroll.settle(box(), "Told"))
        }
        if (kept !== null) scroll.keep(kept)
        if (place.length > 0) still.keep(box(), place)
        // Its listeners change before any of its effects is performed, so an effect may name one the step starts.
        const s0 = performance.now()
        const patched = parse<Patched<K, V>>(page.subs())
        patched.forEach(p => subscribe(p, send))
        measure("page:subs", s0, { patches: patched.length })
        painted(input, patched)
        measure("painter:step", t0, { step: name, bytes: bytes.length, effects: effects.length, wasm })
        for (const e of effects) handle(e, send, letGo)
        looked()
        return true
      })
    const send = inputs.send
    const guarded = (on: number, at: number | null): boolean => {
      const control = at === null || EVENTS[on] !== "intent" ? undefined : dom.node(at)
      return drawn() && control instanceof Element && still.guarded(box(), control)
    }
    const dom = painter.create(root, foreign, door, (id, on, words, at) => guarded(on, at) || (announce.shared().reset(), step("event", () => page.event(id, on, words, at ?? undefined), null, "Press")), gone, refresh, layer)
    // A control pressed for an ask that is let go is no longer busy.
    const letGo = (ask: Handle): void => void inputs.turn(() => (live ? dom.apply(page.let_go(ask)) : undefined))
    // What is in view is told to the page once a frame after it may have changed: a step, a scroll, a resize. Only a change
    // is told, and what it lets through is painted like any step.
    let known = ""
    let due = false
    let last: readonly still.Seen[] = []
    let lastTop = 0
    let lastBox: Element = box()
    // The rows in view, keeping which box was read and where it then stood.
    const read = (of: Element): readonly still.Seen[] => {
      lastBox = of
      lastTop = scroll.view(of).top
      return still.seen(of, root, dom.id)
    }
    const looked = (): void => {
      if (due) return
      due = true
      requestAnimationFrame(() => {
        due = false
        if (!live || !drawn()) return
        look()
        told(JSON.parse(page.news()))
      })
    }
    const look = (): void => {
      const shown = read(box())
      still.noted(box(), last, shown)
      last = shown
      const ids = still.ids(shown, dom.id)
      const anchor = still.anchor(box(), shown, dom.id)
      const key = `${anchor}:${ids.join()}`
      if (key === known) return
      known = key
      step("look", () => page.look(anchor, ids))
    }
    // Heard at the document: a tile scrolls the document while it is alone and itself beside another (`tiles.ts`).
    const scrolled = (ev: Event): void => {
      if (ev.target === box() || (ev.target === document && box() === document.scrollingElement)) looked()
    }
    document.addEventListener("scroll", scrolled, { capture: true, passive: true })
    window.addEventListener("resize", looked)
    // A page's main act goes under a title that grows, so a finger's press on it is held to the rule of the intents.
    const HELD = ["pointerdown", "click"] as const
    const held = (ev: Event): void => {
      if (!(ev instanceof MouseEvent) || (ev.type === "click" && ev.detail === 0)) return
      const act = ev.target instanceof Element ? ev.target.closest(names.at(".masthead > .button")) : null
      if (act !== null && drawn() && still.guarded(box(), act)) (ev.preventDefault(), ev.stopImmediatePropagation())
    }
    HELD.forEach(name => root.addEventListener(name, held, { capture: true }))
    const unwatched = grow.watch(root)
    step("first", () => page.first())
    const unwritten = writes.hear(object => void step("wrote", () => page.wrote(object)))
    return {
      send,
      letGo,
      show: () => {
        step("show", () => page.show(), null, "Told", () => still.seen(box(), root, dom.id))
        const id = page.next_new()
        const row = id === undefined ? undefined : dom.node(id)
        if (row instanceof Element && drawn()) scroll.reach(box(), row)
        looked()
      },
      // The page still stands (`host.Standing`), so its rows are read where they are now: a scroll that no frame has
      // followed is in them. They are read in the box last read, the first one before any look, since `box` may already
      // answer for a hidden page.
      hide: () => {
        last = read(lastBox)
        page.hide()
      },
      // Out of the document the page has no scroll to anchor it, so the place to keep is where each row stood
      // as the page left, whether or not rows still wait. A box that holds its end or a field goes on holding it.
      catchUp: () => {
        // A tile can come back elsewhere on the screen: each row keeps its place under the top of the box.
        const by = scroll.view(box()).top - lastTop
        const held = scroll.holds(box()) ? [] : last.map(s => ({ ...s, top: s.top + by }))
        still.keep(box(), held)
        step("catchUp", () => page.show(), null, "Told", () => held)
        looked()
      },
      destroy: () => ((live = false), unwritten(), document.removeEventListener("scroll", scrolled, true), window.removeEventListener("resize", looked), HELD.forEach(name => root.removeEventListener(name, held, { capture: true })), unwatched(), dom.destroy(), page.free()),
    }
  }
}
export default run
