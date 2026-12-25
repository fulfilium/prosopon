// What this device keeps for a page (`prosopon::kept`): a set of things that only grows until the person forgets it, in
// one IndexedDB database for each name. Every tab that opens the same name shows the same set.
//
// A thing is stored under its hash, so the same thing twice is one entry and tabs need no lock. A thing that was kept as
// the person's has one more entry that says so, which nothing takes away, so it stays theirs whichever keep came first.
// Each set has a mark, and a thing's keys begin with the mark and the name. `forget` deletes the things and replaces the mark. A tab adds and reads only
// under the mark it opened with, so what a tab was still writing when another forgot does not come back.
//
// An add and a forget are written and committed in the task that asks for them. The browser finishes such a write also
// when the tab closes at once; a write that first waits for an answer is lost with the tab. So is a large value, whose
// bytes Chromium takes from the page after the write was asked for. A thing is therefore written in pieces that are small
// enough to travel with the write, all in one transaction. A write that queues behind another transaction is lost too, so
// the opening ends its own before the program starts. An add or a forget that is asked for while another transaction, of
// this tab or another, is not finished can still be lost if the tab closes at once; an add was then never confirmed.

import type { Device, Effect, Input, Keeping, Named, Thing } from "../wire/generated/prosopon"
import type { Handle, Whose } from "../wire/generated/viewtree"
import type host from "./host"
import writes from "./writes"

export namespace device {
  type Out = Effect<Handle, never>
  type In = Extract<Input<never, Handle, Handle, Handle>, { readonly type: "Kept" | "Added" }>

  export type T = {
    // What was held when it was opened: a part of the program's flags.
    readonly held: Device
    // Answers when the things are in the database, or cannot be. Things of the person's are named to `writes`.
    readonly keep: (things: readonly Named[], whose: Whose) => Promise<Keeping>
    // Forgets everything and starts every tab again, or says why it cannot, and then every tab goes on.
    readonly forget: () => Promise<Keeping>
    // Tells what is held and was not in `held`, or has since become the person's, now and whenever there is more,
    // until it is stopped. `whose` is the person's if any of the things is.
    readonly hear: (more: (things: Thing[], whose: Whose) => void) => () => void
    // The listener of the source `Sub::Device`.
    readonly listen: (ask: Handle, send: (input: In) => void) => () => void
    readonly performs: Pick<host.Handlers<In, Out, unknown>, "Keep" | "Forget">
  }

  // In the database: the pieces of the things under `[mark, name, place]`, `[mark, name, "person"]` for each thing of the
  // person's, and the one mark.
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

  // The pieces of one thing: their places are numbers, which sort before every text.
  const piecesOf = (mark: string, name: string): IDBKeyRange => IDBKeyRange.bound([mark, name], [mark, name, ""])

  // Whether to tell of a thing that is now `whose` to one who knows it as `known`: it only ever becomes the person's.
  const news = (known: Whose | undefined, whose: Whose): boolean => known === undefined || (known === "Outside" && whose === "Person")

  type Held = readonly [name: string, whose: Whose, thing: Thing]

  // The things under `mark` that are news to one who knows `known`.
  const others = async (tx: IDBTransaction, mark: string, known: ReadonlyMap<string, Whose>): Promise<readonly Held[]> => {
    const things = tx.objectStore(THINGS)
    const found = new Map<string, Whose>()
    for (const key of await got(things.getAllKeys(under(mark)))) {
      const [, name, place] = key as [string, string, number | "person"]
      found.set(name, place === "person" || found.get(name) === "Person" ? "Person" : "Outside")
    }
    const fresh = [...found].filter(([name, whose]) => news(known.get(name), whose))
    return Promise.all(fresh.map(async ([name, whose]) => [name, whose, joined(await got<Uint8Array[]>(things.getAll(piecesOf(mark, name))))] as const))
  }

  // Deletes what a tab wrote under a mark that was already replaced by `mark`.
  const sweep = (tx: IDBTransaction, mark: string): void => {
    const { lower, upper } = under(mark)
    tx.objectStore(THINGS).delete(IDBKeyRange.upperBound(lower))
    tx.objectStore(THINGS).delete(IDBKeyRange.lowerBound(upper))
  }

  const performs = (keep: T["keep"], forget: T["forget"]): T["performs"] => {
    const answers = async (keeping: Promise<Keeping>, ask: Handle, at: host.At<In, unknown>): Promise<void> => {
      at.send({ type: "Kept", ask, keeping: await keeping })
      at.answered()
    }
    return {
      Keep: (e, at) => void answers(keep(e.things, e.whose), e.ask, at),
      Forget: (e, at) => void answers(forget(), e.ask, at),
    }
  }

  const refused = (x: unknown): Exclude<Keeping, "Kept"> => (x instanceof DOMException && x.name === "QuotaExceededError" ? "NoRoom" : "Barred")

  // Names what the person keeps, so what a box or another source holds of it lets in what waited. After the write is
  // asked for, which the pages that hear the name must not delay.
  const naming =
    (keep: T["keep"]): T["keep"] =>
    (things, whose) => {
      const kept = keep(things, whose)
      if (whose === "Person") things.forEach(({ name }) => writes.wrote(name))
      return kept
    }

  // A page that can keep nothing: a private window of some browsers, an address that is neither https nor localhost, or a
  // device too full to make the database.
  const barred = (why: Exclude<Keeping, "Kept">): T => {
    const keep: T["keep"] = naming(() => Promise.resolve(why))
    const forget: T["forget"] = () => Promise.resolve(why)
    return { held: { type: "Barred" }, keep, forget, hear: () => () => {}, listen: () => () => {}, performs: performs(keep, forget) }
  }

  // Opens what this device keeps under `name`, which is the person's, so two people of one device share nothing.
  // `restart` starts the page again after the set was forgotten.
  export const open = (name: string, restart: () => void = () => location.reload()): Promise<T> =>
    isSecureContext ? opened(name, restart).catch(x => barred(refused(x))) : Promise.resolve(barred("Barred"))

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
    const held = await others(first, mark, new Map())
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

    const keep: T["keep"] = naming(async (things, whose) => {
      if (things.length === 0) return "Kept"
      try {
        const tx = await writing()
        things.forEach(({ name, thing }) => {
          pieces(bytes(thing)).forEach((piece, place) => tx.objectStore(THINGS).put(piece, [mark, name, place]))
          if (whose === "Person") tx.objectStore(THINGS).put(true, [mark, name, "person"])
        })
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
    })

    const forget: T["forget"] = async () => {
      try {
        const tx = await writing()
        tx.objectStore(THINGS).clear()
        tx.objectStore(MARK).put(crypto.randomUUID(), MARK)
        tx.commit()
        await ended(tx)
      } catch (x) {
        return refused(x)
      }
      tabs.postMessage(null)
      restart()
      return "Kept"
    }

    const hear: T["hear"] = more => {
      const known = new Map(held.map(([name, whose]) => [name, whose]))
      const look = async (): Promise<void> => {
        // Two looks may overlap, and each tells only what the other did not.
        const fresh = (await others(await reading(), mark, known)).filter(([name, whose]) => news(known.get(name), whose))
        fresh.forEach(([name, whose]) => known.set(name, whose))
        const theirs = fresh.some(([, whose]) => whose === "Person")
        if (fresh.length > 0 && hearing.has(look)) more(fresh.map(([, , of]) => of), theirs ? "Person" : "Outside")
      }
      hearing.add(look)
      void look()
      return () => void hearing.delete(look)
    }

    return {
      held: { type: lasting ? "Lasting" : "Clearable", things: held.map(([, , of]) => of) },
      keep,
      forget,
      hear,
      listen: (ask, send) => hear((things, whose) => send({ type: "Added", ask, whose, things })),
      performs: performs(keep, forget),
    }
  }
}
export default device
