// A program's host: it mounts a program over a root, steps it, paints its view, keeps its listeners equal to its
// subscriptions and performs each effect by name through the handlers the application registers. It holds no page, no
// route and no store: the program, its effects, its verdicts and its handlers are the application's.

import type { Handle, News, SubPatch } from "../wire/generated/viewtree"
import type painter from "./painter"
import film from "./film"
import grow from "./grow"
import run from "./run"
import soon from "./soon"
import { measure } from "./measure"
import drain from "./drain"
import subscribed from "./subscribed"
import type { Carrying } from "./deliver"

export namespace host {
  export type Effect = { readonly type: string; readonly ask?: Handle }
  export type Input = Carrying

  export type Shown = "Drawn" | "Hidden"
  // Where a page stands, which its application says: whether it is drawn, and when that may have moved. It says
  // Hidden while the page still stands as the reader saw it, before it moves, restyles or removes anything: the place
  // the reader comes back to is read then.
  export type Standing = {
    readonly shown: () => Shown
    readonly hear: (moved: () => void) => () => void
  }

  // What a handler is given with the effect: the program's way to hear an answer, and its place on the page.
  // `X` is what the application gives each mount (the scroll box, the keys the page holds).
  export type At<I, X> = {
    readonly send: (input: I) => void
    readonly root: HTMLElement
    readonly field: (name: string) => Element | null
    readonly around: X
    // The effect's answer has been sent; for an effect whose verdicts owe no answer, it does nothing.
    readonly answered: () => void
    // A timer that is cleared when the page is let go.
    readonly later: (after: number, f: () => void) => void
  }

  // One handler for each effect the program names; a program with an effect no handler takes does not type check.
  export type Handlers<I, E extends Effect, X> = { readonly [K in E["type"]]: (effect: Extract<E, { readonly type: K }>, at: At<I, X>) => void }

  // The parts of the page's own: `draw` makes the element a view names, `refresh` brings it to new props, and `gone` lets
  // it go.
  export type Parts = { readonly draw: painter.Foreign; readonly gone: painter.Gone; readonly refresh: painter.Refresh }

  // What the application hands the host to mount one program.
  export type Spec<I extends Input, E extends Effect, K, V, X> = {
    // The page's name, as its first draw is measured.
    readonly page: string
    readonly flags: () => string
    readonly make: (flags: string) => run.Module
    readonly parts: Parts
    readonly door: painter.Door
    readonly layer: HTMLElement | null
    readonly box: () => Element
    readonly around: X
    readonly standing: Standing
    readonly verdicts: drain.Table<E["type"]>
    readonly handlers: Handlers<I, E, X>
    readonly keeps: (effect: E) => boolean
    // A source is turned into its listener here and nowhere else; the slot is the ask its inputs carry.
    readonly listen: (slot: K, source: V, send: (input: I) => void, at: Listening<X>) => () => void
    // What the program is told when its surroundings move: `input` reads them now, and each `hear` listens to one of
    // the places they change. A program that asks nothing of its surroundings, as a page of reads does, has none.
    readonly surroundings?: { readonly input: () => I; readonly hear: readonly ((moved: () => void) => () => void)[] }
    // The address, of a program that keeps its place there (`sources.address`).
    readonly address?: Address<I>
    // The page was hidden or drawn again.
    readonly hid: (x: X) => void
    readonly showed: (x: X) => void
    // Told after each step is painted, with the input it delivered and the subscription patches it sent.
    readonly painted: (input: I | null, patched: readonly SubPatch<K, V>[]) => void
    // The standing line for news out of view, none for `None`, and the way to show it.
    readonly news: (news: News, show: () => void, within: HTMLElement) => void
  }

  // The page's address: `hear` listens for its moves, and `input` reads it as it is now. A move is the person's, so the
  // program is told at a move and at nothing else, where the surroundings are read again when the page is shown. The place
  // is drawn before the task that calls `moved` ends, so what runs after the task can scroll it.
  export type Address<I> = { readonly input: () => I; readonly hear: (moved: () => void, page: Element) => () => void }

  export type Listening<X> = { readonly root: HTMLElement; readonly around: X; readonly drawn: () => boolean }

  // A move is told in a task of its own, once per burst, the wait measured as `page:heard`; a subscription let go tells
  // nothing more.
  export const heard = (tell: () => void, listen: (f: () => void) => () => void): (() => void) => {
    let owed = false
    let gone = false
    const unheard = listen(() => {
      if (owed) return
      owed = true
      const start = performance.now()
      soon.run(() => ((owed = false), measure("page:heard", start), gone ? undefined : tell()))
    })
    return () => ((gone = true), unheard())
  }

  const is = <E extends Effect, N extends E["type"]>(e: E, kind: N): e is Extract<E, { readonly type: N }> => e.type === kind

  export type Mounted = { readonly destroy: () => void }

  export const mount = <I extends Input, E extends Effect, K, V, X>(spec: Spec<I, E, K, V, X>, root: HTMLElement): Mounted => {
    const field = (name: string): Element | null => {
      const at = `[data-field="${CSS.escape(name)}"]`
      return root.querySelector(at) ?? spec.layer?.querySelector(at) ?? null
    }
    const timers = new Set<ReturnType<typeof setTimeout>>()
    let life: drain.State = spec.standing.shown() === "Hidden" ? drain.HIDDEN : drain.DRAWN
    const drawn = (): boolean => life.type === "Drawn"
    const listening: Listening<X> = { root, around: spec.around, drawn }
    const listeners = subscribed.of<K, V, I>((slot, source, send) => spec.listen(slot, source, send, listening), life)
    // What waits for the page to be drawn, the last of each kind.
    const waiting = new Map<string, [E, (i: I) => void]>()
    // Gone only after `Left`, which `destroy` steps once the program has started.
    const lived = (e: drain.Event): void => {
      life = drain.step(life, e)
      listeners.follow(life)
      if (life.type === "Gone") running.destroy()
    }
    // The handler of an effect's kind, called with the effect narrowed to that kind.
    const perform = <N extends E["type"]>(kind: N, e: E, at: At<I, X>): void => {
      const handler = spec.handlers[kind]
      if (is(e, kind)) handler(e, at)
    }
    // An effect that is not performed is not answered, so its ask is let go; a page that is gone holds none.
    const unasked = (e: E, letGo: (ask: Handle) => void): void => (life.type === "Gone" || e.ask === undefined ? undefined : letGo(e.ask))
    const handle: run.Handler<I, E> = (e, send, letGo) => {
      const verdict = drain.verdict(spec.verdicts, life, e.type)
      if (verdict === "Drops") return unasked(e, letGo)
      if (verdict === "Waits") {
        const superseded = waiting.get(e.type)
        if (superseded !== undefined) unasked(superseded[0], letGo)
        waiting.delete(e.type)
        return void waiting.set(e.type, [e, send])
      }
      const write = drain.writes(spec.verdicts, e.type)
      if (write) lived("Wrote")
      const at: At<I, X> = {
        send,
        root,
        field,
        around: spec.around,
        answered: () => (write ? lived("Answered") : undefined),
        later: (after, f) => {
          const t = setTimeout(() => (timers.delete(t), f()), after)
          timers.add(t)
        },
      }
      perform(e.type, e, at)
    }
    // The painter draws into an empty root; the page before left its own.
    root.replaceChildren()
    // Its parts, in ms: the flags printed, the class made (the flags read and the first view drawn), and the first step
    // painted with its effects handed out.
    const t0 = performance.now()
    const flags = spec.flags()
    const t1 = performance.now()
    const program = spec.make(flags)
    const t2 = performance.now()
    const parts = film.among(spec.parts, spec.door.owns)
    const running = run.start<I, E, K, V>(root, program, parts.draw, spec.door, handle, listeners.apply, spec.keeps, parts.gone, spec.box, parts.refresh, spec.layer, drawn, spec.painted, news => spec.news(news, () => running.show(), root))
    if (life.type === "Hidden") running.hide()
    const t3 = performance.now()
    measure("page:draw", t0, { page: spec.page, read: "Program", flags: Math.round(t1 - t0), made: Math.round(t2 - t1), first: Math.round(t3 - t2) })
    // Each program hears a change of its surroundings in a task of its own, so the tiles a tab keeps never step together.
    const { surroundings, address } = spec
    const told = (): void => (surroundings === undefined ? undefined : running.send(surroundings.input()))
    const unheard = [
      ...(surroundings === undefined ? [] : surroundings.hear.map(listen => heard(told, listen))),
      ...(address === undefined ? [] : [address.hear(() => running.send(address.input()), root)]),
    ]
    const shown = (): void => {
      const now = spec.standing.shown()
      if (now === "Hidden" && life.type === "Drawn") {
        lived("Hid")
        running.hide()
        spec.hid(spec.around)
      } else if (now === "Drawn" && life.type === "Hidden") {
        lived("Showed")
        spec.showed(spec.around)
        grow.all(root)
        // A page opened again takes what it was told while it was away, and the reader stays where they were.
        running.catchUp()
        const due = [...waiting.values()]
        waiting.clear()
        due.forEach(([e, send]) => handle(e, send, running.letGo))
      }
    }
    const unplaced = heard(told, f => spec.standing.hear(() => (shown(), f())))
    return {
      destroy: () => {
        unheard.forEach(f => f())
        unplaced()
        timers.forEach(t => clearTimeout(t))
        waiting.clear()
        lived("Left")
      },
    }
  }
}
export default host
