// What this device keeps for a page (`prosopon::kept`): roots and the things they rest on, in one IndexedDB database for
// each name. Every tab that opens the same name shows the same set.
//
// The database holds the relation "this root names that thing", in which a root names itself, and the bytes of the things.
// A thing is held when a root names it. A keep is one transaction: it takes away what it replaces and adds what it brings,
// so no tab ever finds a root without its things, or neither the old root nor the new one. The bytes that no root names
// any more are deleted by a second transaction, `swept`. If the tab closes before it, the next opening does it.
//
// A thing is stored under its hash, so the same thing twice is one entry and tabs need no lock. A thing that was kept as
// the person's has one more entry that says so, which goes only with the thing, so it stays theirs whichever keep came
// first. Each set has a mark, and all its keys begin with the mark. `forget` empties the database and replaces the mark. A
// tab adds and reads only under the mark it opened with, so what a tab was still writing when another forgot does not come
// back.
//
// A keep and a forget are written and committed in the task that asks for them. The browser finishes such a write also
// when the tab closes at once; a write that first waits for an answer is lost with the tab. A keep that names things
// without bringing them waits so, because it must first see that they are held. So is a large value, whose
// bytes Chromium takes from the page after the write was asked for. A thing is therefore written in pieces that are small
// enough to travel with the write, all in one transaction. A write that queues behind another transaction is lost too, so
// the opening ends its own before the program starts. A keep or a forget that is asked for while another transaction, of
// this tab or another, is not finished can still be lost if the tab closes at once; it was then never confirmed.

import type { Device, Effect, Input, Keeping, Name, Named, Root, Thing } from "../wire/generated/prosopon"
import type { Handle, Whose } from "../wire/generated/viewtree"
import type host from "./host"
import writes from "./writes"

export namespace device {
  type Out = Effect<Handle, never>
  type In = Extract<Input<never, Handle, Handle, Handle>, { readonly type: "Kept" | "Changed" }>

  // A root that brings its own bytes, and brings or only names what it rests on.
  export type Naming = { readonly thing: Named; readonly rests: readonly (Named | Name)[] }

  // What came and went. `whose` is the person's if any of it is.
  export type Change = Omit<Extract<In, { readonly type: "Changed" }>, "type" | "ask">

  // What a page says when a keep was refused.
  export const NOT_KEPT: Record<Exclude<Keeping, "Kept">, string> = {
    NoRoom: "Not kept: this device has no room left.",
    Barred: "Not kept: this browser does not let the page keep anything.",
  }

  // Adds the roots and takes away those called `instead`, all or nothing, and answers when it is done or cannot be. Things
  // of the person's are named to `writes`. `Lacks`: a thing that was only named is not held, so nothing was done; keep
  // again and bring them all.
  type Keep = {
    (roots: readonly Root[], whose: Whose, instead: readonly Name[]): Promise<Keeping>
    (roots: readonly Naming[], whose: Whose, instead: readonly Name[]): Promise<Keeping | "Lacks">
  }

  export type T = {
    // What was held when it was opened: a part of the program's flags.
    readonly held: Device
    readonly keep: Keep
    // Forgets everything and starts every tab again, or says why it cannot, and then every tab goes on. A page that could
    // keep nothing starts again too, unless a database is there and cannot be removed.
    readonly forget: () => Promise<Keeping>
    // Tells how what is held differs from `held`, and then each change, until it is stopped. A thing that became the
    // person's is told again.
    readonly hear: (more: (change: Change) => void) => () => void
    // The listener of the source `Sub::Device`.
    readonly listen: (ask: Handle, send: (input: In) => void) => () => void
    readonly performs: Pick<host.Handlers<In, Out, unknown>, "Keep" | "Forget">
  }

  // The pieces of the things under `[mark, name, place]`, and `[mark, name, "person"]` for each thing of the person's.
  const THINGS = "things"
  // The relation, `[mark, root, thing]` for each thing that a root names, and the mark itself under `SET`.
  const ROOTS = "mark"
  const SET = "set"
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

  // All that `asks` asks for, or nothing of it. A browser can refuse a write as it is asked for, with an exception, and
  // would then commit what was asked for before it. The commit is asked for in the task of the last request. When the
  // browser has ended the transaction by itself, `tx.error` says why, and the request only that it was ended.
  const whole = async <V>(tx: IDBTransaction, asks: () => V | Promise<V>): Promise<V> => {
    const asked = await (async () => asks())().catch(x => {
      if (tx.error !== null) throw tx.error
      tx.abort()
      throw x
    })
    tx.commit()
    await ended(tx)
    return asked
  }

  const database = (name: string): string => `kept ${name}`

  const connected = (name: string): Promise<IDBDatabase> =>
    new Promise((done, failed) => {
      const request = indexedDB.open(database(name))
      request.onupgradeneeded = () => {
        const made = request.result
        made.createObjectStore(THINGS)
        const mark = made.createObjectStore(ROOTS)
        mark.put(crypto.randomUUID(), SET)
        // Heard before the request's own error, which does not say that there was no room.
        mark.transaction.onabort = () => failed(mark.transaction.error)
      }
      request.onsuccess = () => done(request.result)
      request.onerror = () => failed(request.error)
    })

  const markIn = (tx: IDBTransaction): IDBRequest<string> => tx.objectStore(ROOTS).get(SET)

  // The keys that begin with `start`: a list sorts after every text and number.
  const under = (...start: readonly string[]): IDBKeyRange => IDBKeyRange.bound(start, [...start, []])

  // The pieces of one thing: their places are numbers, which sort before every text.
  const piecesOf = (mark: string, name: string): IDBKeyRange => IDBKeyRange.bound([mark, name], [mark, name, ""])

  // Whether to tell of a thing that is now `whose` to one who knows it as `known`: it only ever becomes the person's.
  const news = (known: Whose | undefined, whose: Whose): boolean => known === undefined || (known === "Outside" && whose === "Person")

  // The things that the roots under `mark` name.
  const named = async (tx: IDBTransaction, mark: string): Promise<ReadonlySet<Name>> =>
    new Set((await got(tx.objectStore(ROOTS).getAllKeys(under(mark)))).map(key => (key as [string, Name, Name])[2]))

  // The things whose bytes are there under `mark`, named by a root or not.
  const stored = async (tx: IDBTransaction, mark: string): Promise<ReadonlyMap<Name, Whose>> => {
    const found = new Map<Name, Whose>()
    for (const key of await got(tx.objectStore(THINGS).getAllKeys(under(mark)))) {
      const [, name, place] = key as [string, Name, number | "person"]
      found.set(name, place === "person" || found.get(name) === "Person" ? "Person" : "Outside")
    }
    return found
  }

  type Held = readonly [name: Name, whose: Whose, thing: Thing]
  type Differs = { readonly came: readonly Held[]; readonly went: readonly Name[] }

  // How what is held under `mark` differs from `known`.
  const differs = async (tx: IDBTransaction, mark: string, known: ReadonlyMap<Name, Whose>): Promise<Differs> => {
    const [names, all] = await Promise.all([named(tx, mark), stored(tx, mark)])
    const fresh = [...all].filter(([name, whose]) => names.has(name) && news(known.get(name), whose))
    const came = await Promise.all(
      fresh.map(async ([name, whose]) => [name, whose, joined(await got<Uint8Array[]>(tx.objectStore(THINGS).getAll(piecesOf(mark, name))))] as const),
    )
    return { came, went: [...known.keys()].filter(name => !names.has(name)) }
  }

  // Deletes what no root names, and what a tab wrote under a mark that was already replaced. Any tab may do it at any time.
  const swept = async (tx: IDBTransaction): Promise<void> => {
    const mark = await got(markIn(tx))
    const { lower, upper } = under(mark)
    for (const store of [THINGS, ROOTS].map(of => tx.objectStore(of))) {
      store.delete(IDBKeyRange.bound([], lower))
      store.delete(IDBKeyRange.lowerBound(upper))
    }
    const [names, all] = await Promise.all([named(tx, mark), stored(tx, mark)])
    for (const name of all.keys()) if (!names.has(name)) tx.objectStore(THINGS).delete(under(mark, name))
  }

  // Before there were roots the mark stood under another key and every thing was kept for itself, so each becomes a root.
  // Whether the database was such a one: a tab that still runs the code of that time finds no mark, and starts again.
  const carried = async (tx: IDBTransaction): Promise<boolean> => {
    const roots = tx.objectStore(ROOTS)
    const mark = await got<string | undefined>(roots.get("mark"))
    if (mark === undefined) return false
    roots.delete("mark")
    roots.put(mark, SET)
    for (const name of (await stored(tx, mark)).keys()) roots.put(true, [mark, name, name])
    return true
  }

  const performs = (keep: T["keep"], forget: T["forget"]): T["performs"] => {
    const answers = async (keeping: Promise<Keeping>, ask: Handle, at: host.At<In, unknown>): Promise<void> => {
      at.send({ type: "Kept", ask, keeping: await keeping })
      at.answered()
    }
    return {
      Keep: (e, at) => void answers(keep(e.roots, e.whose, e.instead), e.ask, at),
      Forget: (e, at) => void answers(forget(), e.ask, at),
    }
  }

  const refused = (x: unknown): Exclude<Keeping, "Kept"> => (x instanceof DOMException && x.name === "QuotaExceededError" ? "NoRoom" : "Barred")

  const nameOf = (thing: Named | Name): Name => (typeof thing === "string" ? thing : thing.name)

  // Names what the person keeps, so what a box or another source holds of it lets in what waited. After the write is
  // asked for, which the pages that hear the name must not delay.
  const wrote = (roots: readonly Naming[], whose: Whose): void => {
    if (whose === "Person") for (const { thing, rests } of roots) [thing, ...rests].forEach(of => writes.wrote(nameOf(of)))
  }

  // A page that can keep nothing: a private window of some browsers, an address that is neither https nor localhost, or a
  // device too full to make the database.
  const barred = (why: Exclude<Keeping, "Kept">, name: string, restart: () => void): T => {
    const keep = (roots: readonly Naming[], whose: Whose): Promise<Exclude<Keeping, "Kept">> => {
      wrote(roots, whose)
      return Promise.resolve(why)
    }
    // Nothing was read, but an earlier visit may have left something, so the database is removed, which needs no room.
    // A removal that fails is reported if the database is there. Where the browser does not say which databases there
    // are, only a full device may have one.
    const forget: T["forget"] = async () => {
      try {
        await got(indexedDB.deleteDatabase(database(name)))
      } catch (x) {
        const there = await indexedDB.databases().then(
          all => all.some(of => of.name === database(name)),
          () => why === "NoRoom",
        )
        if (there) return refused(x)
      }
      restart()
      return "Kept"
    }
    return { held: { type: "Barred" }, keep, forget, hear: () => () => {}, listen: () => () => {}, performs: performs(keep, forget) }
  }

  // Opens what this device keeps under `name`, which is the person's, so two people of one device share nothing.
  // `restart` starts the page again after the set was forgotten.
  export const open = (name: string, restart: () => void = () => location.reload()): Promise<T> =>
    isSecureContext ? opened(name, restart).catch(x => barred(refused(x), name, restart)) : Promise.resolve(barred("Barred", name, restart))

  const opened = async (name: string, restart: () => void): Promise<T> => {
    const connect = async (): Promise<IDBDatabase> => {
      const made = await connected(name)
      // The browser closed it: it cleared the site's data, or let go a page in the background.
      made.onclose = () => {
        db = connect()
        stirred()
      }
      // A tab that could not open it removes it, and waits until no tab has it open.
      made.onversionchange = () => {
        made.close()
        restart()
      }
      return made
    }
    let db = connect()
    const writing = async (): Promise<IDBTransaction> => (await db).transaction([THINGS, ROOTS], "readwrite", { durability: "strict" })
    const reading = async (): Promise<IDBTransaction> => (await db).transaction([THINGS, ROOTS])

    const first = await writing()
    const [old, mark, held] = await whole(first, async () => {
      const old = await carried(first)
      const mark = await got(markIn(first))
      await swept(first)
      const { came } = await differs(first, mark, new Map())
      return [old, mark, came] as const
    }).catch(x => {
      // A connection left open would hold back the removal that `forget` of the barred device asks for.
      first.db.close()
      throw x
    })
    const lasting = await navigator.storage.persisted()

    // Something may have been kept, replaced or forgotten. A tab that slept through the word of it looks when it is shown again.
    const hearing = new Set<() => Promise<void>>()
    const stirred = async (): Promise<void> => {
      if ((await got(markIn(await reading()))) !== mark) return restart()
      await Promise.all([...hearing].map(look => look()))
    }
    const tabs = new BroadcastChannel(database(name))
    tabs.onmessage = stirred
    document.addEventListener("visibilitychange", stirred)
    if (old) tabs.postMessage(null)
    // For what another tab did since `first`.
    void stirred()

    const write = async (roots: readonly Naming[], whose: Whose, instead: readonly Name[]): Promise<Keeping | "Lacks"> => {
      if (roots.length === 0 && instead.length === 0) return "Kept"
      const all = roots.flatMap(({ thing, rests }) => [thing, ...rests])
      const brought = new Map(all.flatMap(of => (typeof of === "string" ? [] : [[of.name, pieces(bytes(of.thing))]] as const)))
      const lent = all.map(nameOf).filter(name => !brought.has(name))
      try {
        const tx = await writing()
        if (lent.length > 0) {
          const [there, names] = await Promise.all([got(markIn(tx)), named(tx, mark)])
          if (there === mark && lent.some(name => !names.has(name))) return "Lacks"
        }
        const now = await whole(tx, () => {
          const [things, relation] = [tx.objectStore(THINGS), tx.objectStore(ROOTS)]
          for (const root of instead) relation.delete(under(mark, root))
          for (const { thing, rests } of roots) for (const of of [thing, ...rests]) relation.put(true, [mark, thing.name, nameOf(of)])
          for (const [name, of] of brought) of.forEach((piece, place) => things.put(piece, [mark, name, place]))
          if (whose === "Person") for (const of of all) things.put(true, [mark, nameOf(of), "person"])
          return markIn(tx)
        })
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
      // The keep is done whatever comes of this: what it leaves, the next opening deletes.
      if (instead.length > 0) await writing().then(tx => whole(tx, () => swept(tx))).catch(() => {})
      void stirred()
      return "Kept"
    }
    function keep(roots: readonly Root[], whose: Whose, instead: readonly Name[]): Promise<Keeping>
    function keep(roots: readonly Naming[], whose: Whose, instead: readonly Name[]): Promise<Keeping | "Lacks">
    function keep(roots: readonly Naming[], whose: Whose, instead: readonly Name[]): Promise<Keeping | "Lacks"> {
      const kept = write(roots, whose, instead)
      wrote(roots, whose)
      return kept
    }

    const forget: T["forget"] = async () => {
      try {
        const tx = await writing()
        await whole(tx, () => {
          tx.objectStore(THINGS).clear()
          tx.objectStore(ROOTS).clear()
          tx.objectStore(ROOTS).put(crypto.randomUUID(), SET)
        })
      } catch (x) {
        return refused(x)
      }
      tabs.postMessage(null)
      restart()
      return "Kept"
    }

    const hear: T["hear"] = more => {
      const known = new Map(held.map(([name, whose]) => [name, whose]))
      const looked = async (): Promise<void> => {
        const tx = await reading()
        // Another tab forgot the set, and `stirred` starts this one again.
        if ((await got(markIn(tx))) !== mark) return
        const { came, went } = await differs(tx, mark, known)
        const theirs = [...came.map(([, whose]) => whose), ...went.map(name => known.get(name))].includes("Person")
        came.forEach(([name, whose]) => known.set(name, whose))
        went.forEach(name => known.delete(name))
        if (came.length + went.length > 0 && hearing.has(look)) more({ things: came.map(([, , of]) => of), gone: [...went], whose: theirs ? "Person" : "Outside" })
      }
      // One look at a time, so what one tells the next one knows.
      let last = Promise.resolve()
      const look = (): Promise<void> => (last = last.then(looked, looked))
      hearing.add(look)
      void look()
      return () => void hearing.delete(look)
    }

    return {
      held: { type: lasting ? "Lasting" : "Clearable", things: held.map(([, , of]) => of) },
      keep,
      forget,
      hear,
      listen: (ask, send) => hear(change => send({ type: "Changed", ask, ...change })),
      performs: performs(keep, forget),
    }
  }
}
export default device
