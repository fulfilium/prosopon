// The line to one holder of a page's store whose letters are things to hold (`prosopon_store::people`): this device, or
// another person's program behind a relay. It keeps one stream open for as long as the program has something to say to the
// holder or to hear from it, posts the things of each letter over it, and answers with `Line` of `crates/prosopon/src/kept.rs`.

import type { Given, Keeping, Line, Name, Root, Thing } from "../wire/generated/prosopon"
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
  // Only this device says what it holds no more.
  type Own = Ear & { readonly gone: (names: readonly Name[], whose: Whose) => void }

  // How another person's program, or what carries to it, refuses a letter, and how this device does.
  type Refused = { readonly type: "Refused"; readonly words: string }
  type NotKept = { readonly type: "Unkept"; readonly why: Unkept }

  // What became of a post: an `Answer` of `effects.heard` is one.
  export type Posted<No = Refused> = { readonly type: "Done" | "Unreached" } | No

  // What brings things to another person's program and back. It holds nothing for the page and orders nothing: what is lost
  // is posted again when the stream opens again, and what comes twice is taken once. `post` does not reject, and it settles
  // in a limited time: one letter is posted at a time, so a request that nobody answers holds back every letter after it.
  export type Carrier = {
    readonly post: (things: readonly Thing[]) => Promise<Posted>
    readonly listen: (ear: Ear) => () => void
  }

  // What became of a letter: what the holder has of it if the post is done, and what this device signed of it.
  type Sent<No> = { readonly posted: Posted<No>; readonly things: readonly Thing[]; readonly signed: readonly Thing[] }
  type Holder<No> = { readonly send: (letter: readonly Given[]) => Promise<Sent<No>>; readonly listen: (ear: Own) => () => void }

  type Keeps = Pick<device.T, "held" | "replace" | "hear"> & { readonly keep: (roots: readonly Root[]) => Promise<Keeping> }

  type Told = { readonly letter: readonly Given[]; readonly ask: Handle; readonly send: (input: sources.Stored) => void }

  const utf8 = new TextEncoder()

  const over = <No extends Refused | NotKept>(holder: Holder<No>): sources.Holds<readonly Given[]> => {
    // What the program says now, an empty letter while it only listens, and nothing while it waits for the network or is gone.
    let told: Told | undefined
    // The open stream, and the source that it was opened for. Another source, such as that of the next talk, opens its own:
    // it has to hear what the holder has, and nothing that was posted for the one before.
    let stream: { readonly ask: Handle; readonly close: () => void } | undefined
    // Replaced at each opening, so what was posted before it is not taken for posted after it.
    let opening: { posting: boolean } | undefined

    const say = (line: Line, whose: Whose): void =>
      told?.send({ type: "Stored", ask: told.ask, body: utf8.encode(JSON.stringify(line)), at: Date.now(), whose })

    const post = async (): Promise<void> => {
      const [on, now] = [opening, told]
      if (on === undefined || on.posting || now === undefined || now.letter.length === 0) return
      on.posting = true
      const { posted, things, signed }: Sent<Refused | NotKept> = await holder.send(now.letter)
      // The program may have a new letter as soon as it hears a signature. That one waits for the word on this one.
      if (on === opening && signed.length > 0) say({ type: "Signed", things: [...signed] }, "Person")
      on.posting = false
      if (on !== opening || told === undefined) return
      switch (posted.type) {
        case "Done":
          say({ type: "Took", things: [...things] }, "Person")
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
      const stop = holder.listen({
        opened: things => {
          opening = { posting: false }
          say({ type: "Opened", things: [...things] }, "Outside")
          void post()
        },
        heard: (things, whose) => say({ type: "Heard", things: [...things] }, whose),
        gone: (names, whose) => say({ type: "Gone", names: [...names] }, whose),
        lost: () => {
          opening = undefined
          told?.send({ type: "Unreached", ask: told.ask })
        },
      })
      return () => {
        opening = undefined
        stream = undefined
        stop()
      }
    }

    return (syncing, ask, send) => {
      if (syncing.type === "Wait") return sources.online(ask, send)
      told = { letter: syncing.type === "Listen" ? [] : syncing.letter, ask, send }
      if (stream?.ask !== ask) {
        stream?.close()
        stream = { ask, close: listen() }
      }
      void post()
      const rested = syncing.type === "Listen" ? sources.online(ask, send) : undefined
      return () => {
        rested?.()
        told = undefined
        // A new letter starts in the same task as the one before it stops, and the stream stands.
        queueMicrotask(() => told === undefined && stream?.close())
      }
    }
  }

  // Another person's program as a holder. The report of each letter to it is signed as the letter goes.
  export const of = (carrier: Carrier, signer: device.Signer): sources.Holds<readonly Given[]> =>
    over({
      send: async letter => {
        // Only this device's line is given what replaces a root.
        const says = letter.filter(given => given.type !== "Replace")
        const things = await Promise.all(says.map(given => (given.type === "Root" ? given.thing.thing : signer.sign(given))))
        return { posted: await carrier.post(things), things, signed: [] }
      },
      listen: carrier.listen,
    })

  // This device as a holder. What it keeps comes at each opening, and then what another tab kept. It keeps first and signs
  // after, because the page may close between the two: an unsigned write that is kept is signed by the next page. It signs
  // also what it had no room for.
  const keeping = (device_: Keeps, signs: (letter: readonly Given[]) => readonly Promise<Thing>[]): sources.Holds<readonly Given[]> =>
    over<NotKept>({
      send: async letter => {
        const roots: Root[] = letter.filter(given => given.type === "Root")
        // Both are asked for at once, so that neither is lost when the page closes.
        const keeps = device_.keep(roots)
        const replaced = await device_.replace(letter.filter(given => given.type === "Replace"))
        const kept = await keeps
        const done = kept === "Kept" ? replaced : kept
        const signed = await Promise.all(signs(letter))
        return { posted: done === "Kept" ? { type: "Done" } : { type: "Unkept", why: done }, things: roots.map(({ thing }) => thing.thing), signed }
      },
      listen: ({ opened, heard, gone }) => {
        opened(device_.held.type === "Barred" ? [] : device_.held.things)
        return device_.hear(({ things, gone: names, whose }) => {
          if (things.length > 0) heard(things, whose)
          if (names.length > 0) gone(names, whose)
        })
      },
    })

  // A letter of a page whose session says who writes, so that it asks for no signature.
  export type Said = Exclude<Given, { readonly type: "Unsigned" }>

  // The device of such a page.
  export const kept = (device_: Keeps): sources.Holds<readonly Said[]> => keeping(device_, () => [])

  // The device of a page that proves its writes with the device's key.
  export const signed = (device_: Keeps, signer: device.Signer): sources.Holds<readonly Given[]> =>
    keeping(device_, letter => letter.filter(given => given.type === "Unsigned").map(signer.sign))
}
export default line
