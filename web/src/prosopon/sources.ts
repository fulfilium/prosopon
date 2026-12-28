// The listeners of the sources of `prosopon::Sub` that the browser makes the same way for any application. The
// application turns each other source into its listener itself, since those name its readings and its locals.

import type { Input } from "../wire/generated/prosopon"
import type host from "./host"
import type { Fetching, Handle, Holder, Source, Syncing, Unkept, Whose } from "../wire/generated/viewtree"
import effects from "./effects"
import names from "./names"
import scroll from "./scroll"
import stream from "./stream"
import tokens from "./tokens"

export namespace sources {
  type Send = (input: effects.Answering) => void
  type Heard = Extract<Input<never, Handle, Handle, Handle>, { readonly type: "Opened" | "Lost" | "Heard" }>

  // A call of `k` at an instant (epoch ms), and how to cancel it: the application's clock.
  export type Wake = (instant: number, k: () => void) => () => void

  // `At` answers with the instant at the earliest, so a timer that fires a moment early still reaches it.
  export const at = (wake: Wake, ask: Handle, instant: number, send: Send): (() => void) =>
    wake(instant, () => send({ type: "Answered", ask, answer: effects.done(Math.max(Date.now(), instant)) }))

  // A stream the box keeps open (`stream.ts`): told when it opens, for each frame, and when it gives up.
  export const open = (path: string, ask: Handle, send: (input: Heard) => void): (() => void) =>
    stream.open(stream.of(path), { opened: () => send({ type: "Opened", ask }), gaveUp: () => send({ type: "Lost", ask }), frame: (frame, id) => send({ type: "Heard", ask, frame, id, at: null, whose: "Outside" }) }, stream.browser).close

  // A source of the program's own (`says` in Rust): the function it gives tells the program what the source
  // waits for, which the type of `from` holds, and whose it is. What the person drove is `Person`, and the page shows it at
  // once; anything else waits as a reading does.
  export const says =
    <W>(_from: W, ask: Handle, send: (input: Heard) => void) =>
    (told: effects.Says<W>, whose: Whose): void =>
      send({ type: "Heard", ask, frame: JSON.stringify(told), id: "", at: null, whose })

  // A `Keys` source: each press of a key named in `names`, as `KeyboardEvent.key` spells it, is heard with that name as its
  // frame and is kept from the browser's own use of it (a space scrolls). A press with ctrl, meta or alt is a shortcut of
  // the browser's and is left to it.
  export const keys = (names: readonly string[], ask: Handle, send: (input: Heard) => void): (() => void) => {
    const wanted = new Set(names)
    const press = (e: KeyboardEvent): void => {
      if (e.ctrlKey || e.metaKey || e.altKey || !wanted.has(e.key)) return
      e.preventDefault()
      send({ type: "Heard", ask, frame: e.key, id: "", at: null, whose: "Person" })
    }
    document.addEventListener("keydown", press)
    return () => document.removeEventListener("keydown", press)
  }

  // `…/` and `…/#` name one place.
  const place = (url: string): string => url.replace(/#$/, "")

  // The visit to the place of `url` that is nearest to this one in the page's history: those before it first, the last of
  // them foremost, then those after it.
  const visit = (url: string): NavigationHistoryEntry | undefined => {
    const [entries, here] = [navigation.entries(), navigation.currentEntry?.index ?? 0]
    const there = (entry: NavigationHistoryEntry): boolean => entry.sameDocument && place(entry.url ?? "") === place(url)
    return entries.slice(0, here).reverse().find(there) ?? entries.slice(here + 1).find(there)
  }

  // The address of a page that keeps its place in the fragment, for its host's `address`; it is not a source of a program's
  // `Sub`. A move is told as the input `Moved`, which is the person's, so the page shows the place at once. The browser is
  // told that the page draws the place itself, so it scrolls after the drawing, and a new place stands at its top.
  // Where a place stood is kept with its entry in the history, and one the person goes back to stands there, from the
  // page's own top (`scroll.stood`). The browser keeps a place too, from the document's top,
  // and a page that measures as it draws makes Chromium keep where the page before it stood.
  // A press on a link is a new visit, which stands at its top, also when the person has been to that place before. A press
  // on a page's way back (`components::page`) returns to the visit nearest to this one, so the place stands where it was
  // left and the history does not grow; with no visit to return to it is a new one.
  export const address: host.Address<Extract<Input<never, never, never>, { readonly type: "Moved" }>> = {
    input: () => ({ type: "Moved", hash: location.hash }),
    hear: (moved, page) => {
      const moves = (e: NavigateEvent): void => {
        if (!e.hashChange) return
        const visited = e.navigationType === "push" && e.sourceElement?.matches(names.at(".button.back")) ? visit(e.destination.url) : undefined
        if (visited !== undefined) {
          e.preventDefault()
          // Names the entry, so a second press before the first is done goes no further.
          navigation.traverseTo(visited.key)
          return
        }
        // A page its host has out of the document has no place to keep or to put back.
        if (!page.isConnected) return e.intercept({ handler: async () => moved() })
        // A reader who leaves at the end of a talk comes back to its end, wherever that is then.
        const at = scroll.ended(document.documentElement) ? null : scroll.stood(page, document.documentElement)
        navigation.updateCurrentEntry({ state: at })
        const left: unknown = e.destination.getState()
        // A place whose talk opened at its end stays there.
        const arrive = async (): Promise<void> => {
          moved()
          if (!scroll.ended(document.documentElement)) e.scroll()
        }
        if (left !== "Top" && typeof left !== "number") return e.intercept({ scroll: "manual", handler: arrive })
        e.intercept({ scroll: "manual", handler: async () => (moved(), scroll.stand(page, document.documentElement, left)) })
      }
      navigation.addEventListener("navigate", moves)
      return () => navigation.removeEventListener("navigate", moves)
    },
  }

  // How much of the layout viewport's foot the on-screen keyboard covers, in CSS pixels, as the visual viewport leaves it:
  // what a page puts in its surroundings' input as the sheet's `Inset`. The page's edge sends it as it is; the program makes
  // it once (`Inset`), so a viewport that is taller than the window counts as none.
  export const inset = (): number => {
    const v = window.visualViewport
    return v === null ? 0 : scroll.tall() - v.height - v.offsetTop
  }

  // The visual viewport moved or changed size, as it does when the keyboard opens or the page is pinched: `moved` is called
  // at each, and the returned function stops it. A source of a page's surroundings.
  export const viewport = (moved: () => void): (() => void) => {
    const v = window.visualViewport
    if (v === null) return () => {}
    v.addEventListener("resize", moved)
    v.addEventListener("scroll", moved)
    return () => (v.removeEventListener("resize", moved), v.removeEventListener("scroll", moved))
  }

  // Calls `then` with the instant (epoch ms) once the browser has painted what the program's last step drew: after two
  // frames, since the first only schedules the paint. A sheet's motion starts here and not at its flip, because a first
  // Typst compile holds the main thread for up to 0.6 s and a motion begun before it would be over when the sheet appeared.
  export const painted = (then: (instant: number) => void): (() => void) => {
    let f = requestAnimationFrame(() => {
      f = requestAnimationFrame(() => then(Date.now()))
    })
    return () => cancelAnimationFrame(f)
  }

  // The next frame is asked before this one is answered: the answer may end the source, which cancels the next.
  export const frames = (ask: Handle, send: Send): (() => void) => {
    let f = requestAnimationFrame(function tick() {
      f = requestAnimationFrame(tick)
      send({ type: "Answered", ask, answer: effects.done(null) })
    })
    return () => cancelAnimationFrame(f)
  }

  // What the source of a page runtime (`viewtree::page`, `viewtree::reads`) says: an answer, with its text beside it and the
  // instant it was heard; the server answering that it will not, in its words (a status below 500); this device taking
  // nothing of what it was to keep, and why; the server not answering (a status of 500 or more, or no response); and the
  // network coming back.
  export type Stored = { readonly type: "Stored"; readonly ask: Handle; readonly body: Uint8Array; readonly at: number; readonly whose: Store["whose"] } | { readonly type: "Refused"; readonly ask: Handle; readonly words: string } | { readonly type: "Unkept"; readonly ask: Handle; readonly why: Unkept } | { readonly type: "Unreached" | "Online"; readonly ask: Handle }

  // Calls its argument once there may be something new to read, and returns what cancels that.
  export type Pause = (then: () => void) => () => void

  // A store of record: whose writes it holds, the person's alone or those of others too, and the pause before it is read
  // again. What only the person wrote never waits behind "1 update".
  export type Store = { readonly whose: "Person" | "Outside"; readonly pause: Pause }

  // A pause that is over at the next `ring`. A ring that came before the pause began ends it at once, so none is missed.
  export const bell = (): { readonly pause: Pause; readonly ring: () => void } => {
    let state: "Quiet" | "Rung" | (() => void) = "Quiet"
    return {
      pause: then => {
        if (state === "Rung") {
          state = "Quiet"
          then()
          return () => {}
        }
        state = then
        return () => void (state === then && (state = "Quiet"))
      },
      ring: () => {
        if (typeof state !== "function") return void (state = "Rung")
        const then = state
        state = "Quiet"
        then()
      },
    }
  }

  // For a server that offers no long poll: the page that sends nothing pays one small read in that time.
  const later: Pause = then => {
    const timer = setTimeout(then, 5000)
    return () => clearTimeout(timer)
  }

  // A server that others write to as well.
  const shared: Store = { whose: "Outside", pause: later }

  // A `Wait` or a `Listen`: tells once, when the browser is online again or after a while, whichever comes first.
  export const online = (ask: Handle, send: (input: Stored) => void): (() => void) => {
    const stop = (): void => {
      removeEventListener("online", back)
      rested()
    }
    const back = (): void => {
      stop()
      send({ type: "Online", ask })
    }
    addEventListener("online", back)
    const rested = later(back)
    return stop
  }

  // A conversation with a server: `request` is made, its answer told, and made again when the store's `pause` after each answer is
  // over, which is how the page hears what another device wrote. A source that is stopped before its answer tells nothing.
  const converse = (request: (signal: AbortSignal) => Promise<Response>, ask: Handle, send: (input: Stored) => void, store: Store): (() => void) => {
    const stop = new AbortController()
    let rested = (): void => {}
    const once = (): void => {
      request(stop.signal)
        .then(async response => {
          if (!effects.reached(response.status)) return send({ type: "Unreached", ask })
          if (!response.ok) {
            const said = (await response.text()).trim()
            return send({ type: "Refused", ask, words: said === "" ? `${response.status} ${response.statusText}`.trim() : said })
          }
          send({ type: "Stored", ask, body: new Uint8Array(await response.arrayBuffer()), at: Date.now(), whose: store.whose })
          rested = store.pause(once)
        })
        .catch(() => stop.signal.aborted || send({ type: "Unreached", ask }))
    }
    once()
    return () => (stop.abort(), rested())
  }

  // What serves one holder of a page's store: it says to it what the program tells it to, and returns what stops that.
  export type Holds<L> = (syncing: Syncing<L>, ask: Handle, send: (input: Stored) => void) => () => void

  // A server of record as a holder: a `Send` posts its letter and the readings it asks for to `path`; the answer holds the
  // server's letter back, which has what the page lacks, and the values of those readings.
  export const store =
    <L>(path: string, from: Store = shared): Holds<L> =>
    (syncing, ask, send) =>
      syncing.type !== "Send"
        ? online(ask, send)
        : converse(
            signal => fetch(path, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ letter: syncing.letter, readings: syncing.readings }), signal }),
            ask,
            send,
            from,
          )

  // A press on the notice of an undoable write or of a write that waits, and the end of a wait's time.
  export type Undone = { readonly type: "Undo" | "Waited"; readonly ask: Handle }

  // The wait of a write before it goes out. Its time and its notice begin once the page is in view. A page that is put
  // away may never run again, so then the wait is over.
  const waits = (toast: effects.Ports["toast"], { words, ms }: Extract<Source<never>, { readonly type: "Waits" }>, ask: Handle, send: (input: Undone) => void, root: HTMLElement): (() => void) => {
    const over = (): void => send({ type: "Waited", ask })
    const begun = (): (() => void) => {
      const withdraw = effects.notice(toast, words, "Polite", { label: "Undo", onClick: () => send({ type: "Undo", ask }), lasts: ms }, root)
      const timer = setTimeout(over, ms)
      return () => (clearTimeout(timer), withdraw())
    }
    let running = document.visibilityState === "visible" ? begun() : undefined
    const turned = (): void => {
      if (running === undefined) running = begun()
      else over()
    }
    document.addEventListener("visibilitychange", turned)
    return () => (document.removeEventListener("visibilitychange", turned), running?.())
  }

  // The sources of a page that writes, as `listen` takes them: what serves each holder of its store, the notice of its
  // newest undoable write, which `toast` draws for as long as the source stands and the notice lasts, and each wait.
  export const holders =
    <L>(holds: (holder: Holder) => Holds<L>, toast: effects.Ports["toast"]) =>
    (slot: Handle, source: Source<L>, send: (input: Stored | Undone) => void, at: { readonly root: HTMLElement }): (() => void) => {
      switch (source.type) {
        case "Undo":
          return effects.notice(toast, source.words, "Polite", { label: "Undo", onClick: () => send({ type: "Undo", ask: slot }), lasts: tokens.ms("--m-toast") }, at.root)
        case "Waits":
          return waits(toast, source, slot, send, at.root)
        case "Send":
        case "Listen":
        case "Wait":
          return holds(source.holder)(source, slot, send)
      }
    }

  // The sources of a page whose store is a server at `path`.
  export const page = <L>(path: string, toast: effects.Ports["toast"], from?: Store) => {
    const server = store<L>(path, from)
    return holders(() => server, toast)
  }

  // The source of a page of reads: a `Get` fetches its path, which the host serves as any web host serves a path.
  export const fetching = (syncing: Fetching, ask: Handle, send: (input: Stored) => void): (() => void) =>
    syncing.type === "Wait" ? online(ask, send) : converse(signal => fetch(syncing.path, { signal }), ask, send, shared)
}
export default sources
