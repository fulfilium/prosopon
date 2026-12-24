// What this device keeps for a page (`prosopon::kept`): a set of things that only grows until the person forgets it, in
// one IndexedDB database for each name. Every tab that opens the same name shows the same set.
//
// A thing is stored under its hash, so the same thing twice is one entry and tabs need no lock. Each set has a mark, and
// a thing's keys begin with the mark and the name. `forget` deletes the things and replaces the mark. A tab adds and reads only
// under the mark it opened with, so what a tab was still writing when another forgot does not come back.
//
// An add and a forget are written and committed in the task that asks for them. The browser finishes such a write also
// when the tab closes at once; a write that first waits for an answer is lost with the tab. So is a large value, whose
// bytes Chromium takes from the page after the write was asked for. A thing is therefore written in pieces that are small
// enough to travel with the write, all in one transaction. A write that queues behind another transaction is lost too, so
// the opening ends its own before the program starts. An add or a forget that is asked for while another transaction, of
// this tab or another, is not finished can still be lost if the tab closes at once; an add was then never confirmed.

import type { Device, Effect, Input, Keeping, Named, Thing } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import type host from "./host"

export namespace device {
  type Out = Effect<Handle, never>
  type In = Extract<Input<never, Handle, Handle, Handle>, { readonly type: "Kept" | "Added" }>

  export type T = {
    // What was held when it was opened: a part of the program's flags.
    readonly held: Device
    // Answers when the things are in the database, or cannot be.
    readonly keep: (things: readonly Named[]) => Promise<Keeping>
    // Forgets everything, and starts every tab again.
    readonly forget: () => Promise<void>
    // Tells what is held and was not in `held`, now and whenever there is more, until it is stopped.
    readonly hear: (more: (things: Thing[]) => void) => () => void
    // The listener of the source `Sub::Device`.
    readonly listen: (ask: Handle, send: (input: In) => void) => () => void
    readonly performs: Pick<host.Handlers<In, Out, unknown>, "Keep" | "Forget">
  }

  // In the database: the pieces of the things under `[mark, name, place]`, and the one mark.
  const THINGS = "things"
  const MARK = "mark"
  // Chromium sends a value of up to 64 KiB with the write.
  const PIECE = 60_000

  const bytes = (thing: Thing): Uint8Array<ArrayBuffer> => Uint8Array.from(atob(thing), c => c.charCodeAt(0))
  // Nothing at all is one empty piece, so it has a key too.
  const pieces = (of: Uint8Array<ArrayBuffer>): readonly Uint8Array<ArrayBuffer>[] =>
    Array.from({ length: Math.max(1, Math.ceil(of.length / PIECE)) }, (_, place) => of.slice(place * PIECE, (place + 1) * PIECE))
  const joined = (of: readonly Uint8Array[]): Thing => {
    let binary = ""
    for (const piece of of) for (let i = 0; i < piece.length; i += 8192) binary += String.fromCharCode(...piece.subarray(i, i + 8192))
    return btoa(binary)
  }

  const got = <V>(request: IDBRequest<V>): Promise<V> =>
    new Promise((done, failed) => {
      request.onsuccess = () => done(request.result)
      request.onerror = () => failed(request.error)
    })
  const ended = (tx: IDBTransaction): Promise<void> =>
    new Promise((done, failed) => {
      tx.oncomplete = () => done()
      tx.onabort = () => failed(tx.error)
    })

  const connected = (name: string): Promise<IDBDatabase> =>
    new Promise((done, failed) => {
      const request = indexedDB.open(`kept ${name}`)
      request.onupgradeneeded = () => {
        const made = request.result
        made.createObjectStore(THINGS)
        const mark = made.createObjectStore(MARK)
        mark.put(crypto.randomUUID(), MARK)
        // Heard before the request's own error, which does not say that there was no room.
        mark.transaction.onabort = () => failed(mark.transaction.error)
      }
      request.onsuccess = () => done(request.result)
      request.onerror = () => failed(request.error)
    })

  const markIn = (tx: IDBTransaction): IDBRequest<string> => tx.objectStore(MARK).get(MARK)

  // The keys that begin with `start`: a list sorts after every text and number.
  const under = (...start: readonly string[]): IDBKeyRange => IDBKeyRange.bound(start, [...start, []])

  // The things under `mark` whose names are not in `known`, each with its name.
  const others = async (tx: IDBTransaction, mark: string, known: ReadonlySet<string>): Promise<readonly (readonly [string, Thing])[]> => {
    const things = tx.objectStore(THINGS)
    const names = new Set((await got(things.getAllKeys(under(mark)))).map(key => (key as [string, string, number])[1]))
    const fresh = [...names].filter(name => !known.has(name))
    return Promise.all(fresh.map(async name => [name, joined(await got<Uint8Array[]>(things.getAll(under(mark, name))))] as const))
  }

  // Deletes what a tab wrote under a mark that was already replaced by `mark`.
  const sweep = (tx: IDBTransaction, mark: string): void => {
    const { lower, upper } = under(mark)
    tx.objectStore(THINGS).delete(IDBKeyRange.upperBound(lower))
    tx.objectStore(THINGS).delete(IDBKeyRange.lowerBound(upper))
  }

  const performs = (keep: T["keep"], forget: T["forget"]): T["performs"] => ({
    Keep: (e, at) =>
      void keep(e.things).then(keeping => {
        at.send({ type: "Kept", ask: e.ask, keeping })
        at.answered()
      }),
    Forget: () => void forget(),
  })

  const refused = (x: unknown): Exclude<Keeping, "Kept"> => (x instanceof DOMException && x.name === "QuotaExceededError" ? "NoRoom" : "Barred")

  // A page that can keep nothing: a private window of some browsers, an address that is neither https nor localhost, or a
  // device too full to make the database.
  const barred = (restart: () => void, why: Exclude<Keeping, "Kept">): T => {
    const keep: T["keep"] = () => Promise.resolve(why)
    const forget: T["forget"] = () => Promise.resolve(restart())
    return { held: { type: "Barred" }, keep, forget, hear: () => () => {}, listen: () => () => {}, performs: performs(keep, forget) }
  }

  // Opens what this device keeps under `name`, which is the person's, so two people of one device share nothing.
  // `restart` starts the page again after the set was forgotten.
  export const open = (name: string, restart: () => void = () => location.reload()): Promise<T> =>
    isSecureContext ? opened(name, restart).catch(x => barred(restart, refused(x))) : Promise.resolve(barred(restart, "Barred"))

  const opened = async (name: string, restart: () => void): Promise<T> => {
    const connect = async (): Promise<IDBDatabase> => {
      const made = await connected(name)
      // The browser closed it: it cleared the site's data, or let go a page in the background.
      made.onclose = () => {
        db = connect()
        stirred()
      }
      return made
    }
    let db = connect()
    const writing = async (): Promise<IDBTransaction> => (await db).transaction([THINGS, MARK], "readwrite", { durability: "strict" })
    const reading = async (): Promise<IDBTransaction> => (await db).transaction([THINGS, MARK])

    const first = await writing()
    const mark = await got(markIn(first))
    sweep(first, mark)
    const held = await others(first, mark, new Set())
    await ended(first)
    const lasting = await navigator.storage.persisted()

    // Something may have been added or forgotten. A tab that slept through the word of it looks when it is shown again.
    const hearing = new Set<() => Promise<void>>()
    const stirred = async (): Promise<void> => {
      if ((await got(markIn(await reading()))) !== mark) return restart()
      await Promise.all([...hearing].map(look => look()))
    }
    const tabs = new BroadcastChannel(`kept ${name}`)
    tabs.onmessage = stirred
    document.addEventListener("visibilitychange", stirred)
    // For what another tab did since `first`.
    void stirred()

    const keep: T["keep"] = async things => {
      if (things.length === 0) return "Kept"
      try {
        const tx = await writing()
        things.forEach(({ name, thing }) => pieces(bytes(thing)).forEach((piece, place) => tx.objectStore(THINGS).put(piece, [mark, name, place])))
        const now = markIn(tx)
        tx.commit()
        await ended(tx)
        if (now.result !== mark) {
          restart()
          // The page starts again, so nobody waits for this answer.
          return await new Promise<never>(() => {})
        }
      } catch (x) {
        return refused(x)
      }
      // Asked now that there is something to lose, and not waited for: a browser may ask the person.
      if (!lasting) void navigator.storage.persist()
      tabs.postMessage(null)
      void stirred()
      return "Kept"
    }

    const forget: T["forget"] = async () => {
      try {
        const tx = await writing()
        tx.objectStore(THINGS).clear()
        tx.objectStore(MARK).put(crypto.randomUUID(), MARK)
        tx.commit()
        await ended(tx)
        tabs.postMessage(null)
      } finally {
        // Also where it failed: the page then shows that the things are still there.
        restart()
      }
    }

    const hear: T["hear"] = more => {
      const known = new Set(held.map(([name]) => name))
      const look = async (): Promise<void> => {
        // Two looks may overlap, and each tells only what the other did not.
        const fresh = (await others(await reading(), mark, known)).filter(([name]) => !known.has(name))
        fresh.forEach(([name]) => known.add(name))
        if (fresh.length > 0 && hearing.has(look)) more(fresh.map(([, of]) => of))
      }
      hearing.add(look)
      void look()
      return () => void hearing.delete(look)
    }

    return {
      held: { type: lasting ? "Lasting" : "Clearable", things: held.map(([, of]) => of) },
      keep,
      forget,
      hear,
      listen: (ask, send) => hear(things => send({ type: "Added", ask, things })),
      performs: performs(keep, forget),
    }
  }
}
export default device
