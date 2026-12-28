// Mounting a page in the document's `#root`: the page says what is its own and `mount` gives the rest. It also holds the
// notice such a page shows, the answer it gives a path it serves nothing at, and a store of record the page keeps itself.

import { VERDICTS } from "../wire/generated/prosopon"
import type { Effect, Input } from "../wire/generated/prosopon"
import type { Answer, Handle, News } from "../wire/generated/viewtree"
import announce from "./announce"
import canvas from "./canvas"
import type device from "./device"
import effects from "./effects"
import floor from "./floor"
import host from "./host"
import layers from "./layers"
import names from "./names"
import painter from "./painter"
import toasts from "./toast"

export namespace plain {
  // The scroll box, which is all such a page gives each handler.
  export type Around = { readonly box: () => Element }
  type Out = Effect<Handle, never>
  // What the program hears: the host's own inputs with its context `C`, and the inputs `S` of its own sources.
  type In<C, S> = Input<C, Handle, Handle, Handle> | S
  type Full<I extends host.Input, V> = host.Spec<I, Out, Handle, V, Around>

  // `flags` is what `make` reads, `null` when left out; `listen` hears the program's sources, which a page without any
  // leaves out; `surroundings` tells it what is around it, and `address` where the person is, for a program that keeps its
  // place there (`sources.address`). `ports` and `handlers` replace the defaults one by one: a path read or posted is
  // refused, a notice is `toast`, and an effect the page has no use for is told to the reader. `door` draws blocks, and
  // left out a block is its words. `device` is where the page keeps things; a page that keeps nothing leaves it out.
  // `parts` draws the parts of the page's own, as `canvas.parts` draws its pictures and `held` keeps those with a past. A
  // view that names a part the page does not have throws, at the mount or at the update that names it. `own` performs the effects `X` of the program's
  // own, and a page must give it where there are any. `layers` is the stack of the sheets it lifts over itself, which
  // `layers.install` then drives; a page that leaves it out draws a sheet where the sheet stands in it.
  export type Spec<I extends host.Input, V, X extends effects.Asking = never> = Base<I, V> &
    ([X] extends [never] ? { readonly own?: never } : { readonly own: NoInfer<effects.Own<X>> })
  type Base<I extends host.Input, V> = {
    readonly page: string
    // Given by an application that draws several programs; without it the page's `#root` is drawn in.
    readonly root?: HTMLElement
    readonly make: Full<I, V>["make"]
    readonly flags?: Full<I, V>["flags"]
    readonly listen?: Full<I, V>["listen"]
    readonly surroundings?: Full<I, V>["surroundings"]
    readonly address?: Full<I, V>["address"]
    readonly ports?: Partial<effects.Ports>
    readonly handlers?: Partial<Full<I, V>["handlers"]>
    readonly parts?: host.Parts
    readonly door?: painter.Door
    readonly device?: device.T
    readonly layers?: layers.Stack
    // Given by an application whose `#root` scrolls itself, as a tile beside others does; without it the document scrolls.
    readonly box?: () => Element
    // Given by an application that hides the page; without it the page is always drawn.
    readonly standing?: host.Standing
  }

  // Beside the page's root, so that a sheet is over the whole of it and leaves after the page has moved on.
  const above = (root: HTMLElement, stack: layers.Stack): HTMLElement => {
    const layer = document.createElement("div")
    root.after(layer)
    layers.install(stack, { claims: () => false })
    return layer
  }

  export const mount = <S extends host.Input = never, V = never, C = never, X extends effects.Asking = never>(spec: Spec<In<C, S>, V, X>): host.Mounted => {
    const root = spec.root ?? document.getElementById("root")
    if (root === null) throw new Error("the page has no #root")
    const box = spec.box ?? ((): Element => document.scrollingElement ?? document.documentElement)
    const ports: effects.Ports = {
      read: path => Promise.resolve(refused(path)),
      post: path => Promise.resolve(refused(path)),
      toast,
      ...spec.ports,
    }
    const unused = nowhere<In<C, S>, Around>
    const own = effects.owned<X>(spec.own)
    floor.watch()
    return host.mount<In<C, S>, Out, Handle, V, Around>(
      {
        page: spec.page,
        make: spec.make,
        flags: spec.flags ?? (() => "null"),
        listen: spec.listen ?? (() => () => {}),
        ...(spec.surroundings === undefined ? {} : { surroundings: spec.surroundings }),
        ...(spec.address === undefined ? {} : { address: spec.address }),
        door: spec.door ?? painter.PLAIN,
        parts: spec.parts ?? canvas.parts({}),
        box,
        around: { box },
        verdicts: { ...own.verdicts, ...VERDICTS },
        handlers: { ...own.handlers, ...effects.performs<Around>(ports), ...(spec.device?.performs ?? { Keep: unused, Forget: unused }), Rendered: unused, Again: unused, Go: unused, Leave: unused, Replace: unused, Back: unused, Release: unused, ...spec.handlers },
        layer: spec.layers === undefined ? null : above(root, spec.layers),
        keeps: () => false,
        standing: spec.standing ?? { shown: () => "Drawn", hear: () => () => {} },
        hid: () => {},
        showed: () => {},
        painted: () => {},
        news,
      },
      root,
    )
  }

  // A store of record the page keeps itself: a `fetch` of `path` is answered by `answer` from the body it posts, and one
  // that `answer` rejects is a store that cannot be reached.
  export const serve = (path: string, answer: (body: string) => string | Promise<string>): void => {
    const reach = globalThis.fetch.bind(globalThis)
    globalThis.fetch = (input, init) =>
      input === path ? Promise.resolve(String(init?.body)).then(answer).then(text => new Response(text)) : reach(input, init)
  }

  // The notice that stands while a reading waits is hidden while an act's own notice is up, and shown again after.
  const settle = (within: HTMLElement): void => {
    const line = within.querySelector<HTMLElement>(names.at(".toast.standing"))
    if (line !== null) line.hidden = within.querySelector(names.at(".toast:not(.standing):not([hidden])")) !== null
  }

  const words = (news: Exclude<News, { readonly type: "None" }>): string => {
    switch (news.type) {
      case "New":
        return `${news.rows} new`
      case "Changed":
        return `${news.rows} ${news.rows === 1 ? "update" : "updates"}`
    }
  }

  // "N new", or "N updates" where no row is new, with a button that shows them, for as long as there are any out of view.
  export const news: host.Spec<host.Input, host.Effect, never, never, never>["news"] = (told, show, within) => {
    const line = within.querySelector<HTMLElement>(names.at(".toast.standing"))
    if (told.type === "None") return line?.remove()
    const says = words(told)
    const text = line?.querySelector("span")
    if (text) return void (text.textContent = says)
    const fresh = document.createElement("div")
    fresh.className = names.of("toast standing")
    fresh.dataset["foot"] = "notice"
    fresh.append(Object.assign(document.createElement("span"), { textContent: says }))
    const button = document.createElement("button")
    button.textContent = "Show"
    button.onclick = show
    fresh.append(button)
    within.append(fresh)
    settle(within)
    announce.shared().say(says, "Polite")
  }

  // One notice at a time in the page's root, which goes after `--m-toast`; `action` adds a button that does it and
  // removes the notice. It is not a live region: `effects.notice` says the words through its own.
  const notices = new WeakMap<HTMLElement, toasts.Host>()
  const noticesIn = (within: HTMLElement): toasts.Host => {
    const held = notices.get(within)
    if (held !== undefined) return held
    const box = Object.assign(document.createElement("div"), { className: names.of("toast"), hidden: true })
    box.dataset["foot"] = "notice"
    within.append(box)
    const made = toasts.host({ box: () => box, now: () => performance.now(), changed: () => settle(within) })
    notices.set(within, made)
    return made
  }

  export const toast: effects.Ports["toast"] = (words, action, within) =>
    noticesIn(within).act(words, action)

  // The words that stand in the page's `#root` when the page cannot open, as where `device.Cannot` signs nothing.
  export const instead = (words: string): void => {
    const said = Object.assign(document.createElement("p"), { className: names.of("instead"), textContent: words })
    document.getElementById("root")?.replaceChildren(said)
  }

  export const refused = (path: string): Answer => ({ type: "Refused", status: 404, words: `no such path: ${path}` })

  // The handler of an effect the page has no use for: it tells the reader which one was asked.
  const nowhere = <I extends host.Input, X extends { readonly box: () => Element }>(e: host.Effect, at: host.At<I, X>): void => {
    effects.notice(toast, `This page has no ${e.type}.`, "Assertive", undefined, at.root)
  }
}
export default plain
