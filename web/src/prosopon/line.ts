// The line to one holder of a page's store whose letters are things to hold (`prosopon_store::signed`): this device, or
// another person's program behind a relay. It keeps one stream open for as long as the program has something to say to the
// holder or to hear from it, posts the things of each letter over it, and answers with `Line` of `crates/prosopon/src/kept.rs`.

import type { Line, Root, Thing } from "../wire/generated/prosopon"
import type { Handle, Unkept, Whose } from "../wire/generated/viewtree"
import type device from "./device"
import sources from "./sources"

export namespace line {
  export type Ear = {
    // The stream opened, for the first time or again, and brings `things`.
    readonly opened: (things: readonly Thing[]) => void
    readonly heard: (things: readonly Thing[], whose: Whose) => void
    // The stream was given up. The program waits for the network and opens another.
    readonly lost: () => void
  }

  // What became of a post: an `Answer` of `effects.heard` is one. This device alone answers `Unkept`.
  export type Posted = { readonly type: "Done" | "Unreached" } | { readonly type: "Refused"; readonly words: string } | { readonly type: "Unkept"; readonly why: Unkept }

  // What brings things to a holder and back. It holds nothing for the page and orders nothing: what is lost is posted
  // again when the stream opens again, and what comes twice is taken once. `post` does not reject, and it settles in a
  // limited time: one letter is posted at a time, so a request that nobody answers holds back every letter after it.
  export type Carrier = {
    readonly post: (things: readonly Root[]) => Promise<Posted>
    readonly listen: (ear: Ear) => () => void
  }

  type Told = { readonly letter: readonly Root[]; readonly ask: Handle; readonly send: (input: sources.Stored) => void }

  const utf8 = new TextEncoder()

  export const of = (carrier: Carrier): sources.Holds<readonly Root[]> => {
    // What the program says now, an empty letter while it only listens, and nothing while it waits for the network or is gone.
    let told: Told | undefined
    let close: (() => void) | undefined
    // Replaced at each opening, so what was posted before it is not taken for posted after it.
    let opening: { posting: boolean } | undefined

    const say = (line: Line, whose: Whose): void =>
      told?.send({ type: "Stored", ask: told.ask, body: utf8.encode(JSON.stringify(line)), at: Date.now(), whose })

    const post = async (): Promise<void> => {
      const [on, now] = [opening, told]
      if (on === undefined || on.posting || now === undefined || now.letter.length === 0) return
      on.posting = true
      const posted = await carrier.post(now.letter)
      on.posting = false
      if (on !== opening || told === undefined) return
      switch (posted.type) {
        case "Done":
          say({ type: "Took", things: now.letter.map(({ thing }) => thing.thing) }, "Person")
          // The program had more to say while this was on its way.
          if (told !== now) void post()
          return
        case "Refused":
          // It refused a letter that the program no longer sends, which says nothing of the one that it sends now.
          if (told !== now) return post()
          return told.send({ type: "Refused", ask: told.ask, words: posted.words })
        case "Unkept":
          if (told !== now) return post()
          return told.send({ type: "Unkept", ask: told.ask, why: posted.why })
        case "Unreached":
          return told.send({ type: "Unreached", ask: told.ask })
      }
    }

    const listen = (): (() => void) => {
      const stop = carrier.listen({
        opened: things => {
          opening = { posting: false }
          say({ type: "Opened", things: [...things] }, "Outside")
          void post()
        },
        heard: (things, whose) => say({ type: "Heard", things: [...things] }, whose),
        lost: () => {
          opening = undefined
          told?.send({ type: "Unreached", ask: told.ask })
        },
      })
      return () => {
        opening = undefined
        close = undefined
        stop()
      }
    }

    return (syncing, ask, send) => {
      if (syncing.type === "Wait") return sources.online(ask, send)
      told = { letter: syncing.type === "Listen" ? [] : syncing.letter, ask, send }
      close ??= listen()
      void post()
      const rested = syncing.type === "Listen" ? sources.online(ask, send) : undefined
      return () => {
        rested?.()
        told = undefined
        // A new letter starts in the same task as the one before it stops, and the stream stands.
        queueMicrotask(() => told === undefined && close?.())
      }
    }
  }

  // This device as a holder. What it keeps comes at each opening, and then what another tab kept.
  export const kept = (device_: device.T): sources.Holds<readonly Root[]> =>
    of({
      post: async roots => {
        // What a page is to keep holds others' things as well as the person's, so another tab shows it as a reading.
        const keeping = await device_.keep(roots, "Outside", [])
        return keeping === "Kept" ? { type: "Done" } : { type: "Unkept", why: keeping }
      },
      listen: ({ opened, heard }) => {
        opened(device_.held.type === "Barred" ? [] : device_.held.things)
        return device_.hear(({ things, whose }) => heard(things, whose))
      },
    })
}
export default line
