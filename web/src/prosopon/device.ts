// What this device keeps for a page (`prosopon::kept`): roots and the things they rest on, in one IndexedDB database for
// each name. Every tab that opens the same name shows the same set.
//
// The database holds the relation "this root names that thing", in which a root names itself, and the bytes of the things.
// A thing is held when a root names it. A keep is one transaction: it takes away what its roots take the place of and
// adds what they bring, so no tab ever finds a root without its things, or neither the old root nor the new one. The bytes
// that no root names any more are deleted by a second transaction, `swept`. If the tab closes before it, the next opening
// does it.
//
// A thing is stored under its hash, so the same thing twice is one entry and tabs need no lock. A thing that was kept as
// the person's has one more entry that says so, which goes only with the thing, so it stays theirs whichever keep came
// first. Each set has a mark, and all its keys begin with the mark. `forget` empties the database and replaces the mark. A
// tab adds and reads only under the mark it opened with, so what a tab was still writing when another forgot does not come
// back.
//
// A keep and a forget are written and committed in the task that asks for them. The browser nearly always finishes such a
// write also when the tab closes at once: Chromium lost 6 of 4,000 on a page that had nothing but the database. A write
// that first waits for an answer is lost with the tab. A keep that names things without bringing them waits so, because it
// must first see that they are held, and so does one that replaces a root, because it must first see that it is one. Such a
// write is lost whole, so the root is still there. So is a large value, whose bytes Chromium takes from the page after the
// write was asked for. A thing is therefore written in pieces that are small enough to travel with the write, all in one
// transaction. A write that queues behind another transaction can be lost too. So the opening ends its own before the
// program starts, and a write ends the readings of its tab, which are then done again behind it. A keep or a forget that is
// asked for while another write, or a reading of another tab, is not finished can still be lost if the tab closes at once;
// it was then never confirmed.
//
// The device's key stands beside the mark. The browser makes it and no script can read its secret half. It is made when a
// page first asks for it, and put unless another tab did so before, so all tabs have one key. `forget` deletes it with
// the rest, so what opens the set next is a new device.

import type { Device, Effect, Given, Input, Keeping, Name, Named, Root, Thing, Unsigned } from "../wire/generated/prosopon"
import type { Handle, Unkept, Whose } from "../wire/generated/viewtree"
import type host from "./host"
import writes from "./writes"

export namespace device {
  type Out = Effect<Handle, never>
  type In = Extract<Input<never, Handle, Handle, Handle>, { readonly type: "Kept" | "Changed" }>

  // A root that brings its own bytes, and brings or only names what it rests on.
  export type Naming = Pick<Root, "thing" | "whose" | "instead"> & { readonly rests: readonly (Named | Name)[] }

  // `by` takes the place of `root` if that is still a root, and otherwise nothing happens.
  export type Replace = Pick<Extract<Given, { readonly type: "Replace" }>, "root" | "by">

  // What came and went. `whose` is the person's if any of it is.
  export type Change = Omit<Extract<In, { readonly type: "Changed" }>, "type" | "ask">

  // Adds the roots and takes away those whose place they take, all or nothing, and answers when it is done or cannot be. Things
  // of the person's are named to `writes`: a name is told once its keep is answered; if it was kept, `caughtUp` on this
  // set finds it. `Lacks`: a thing that was only named is not held, so nothing was done; keep again and bring them all.
  type Keep = {
    (roots: readonly Root[]): Promise<Keeping>
    (roots: readonly Naming[]): Promise<Keeping | "Lacks">
  }

  // Signs for this device. `key` is the public half in lowercase hex, which tells others who signed. A script that runs in
  // the page cannot read the secret half, but it can ask for a signature of anything.
  export type Signer = { readonly type: "Signer"; readonly key: string; readonly sign: (unsigned: Unsigned) => Promise<Thing> }
  // `words` tell the person why this browser signs nothing, and what to do.
  export type Cannot = { readonly type: "Cannot"; readonly words: string }

  export type T = {
    // The key of this device, made if there is none. Where things are kept but the key is not, it `Cannot`: the person's
    // own writes would not be theirs in the next page. A device that keeps nothing has a key for as long as the page.
    readonly signer: () => Promise<Signer | Cannot>
    // What was held when it was opened: a part of the program's flags.
    readonly held: Device
    readonly keep: Keep
    // Does each in one transaction, all or none. It is apart from `keep`, so a device with no room for more still does it.
    readonly replace: (replaces: readonly Replace[]) => Promise<Keeping>
    // Forgets everything and starts every tab again, or says why it cannot, and then every tab goes on. A page that could
    // keep nothing starts again too, unless a database is there and cannot be removed.
    readonly forget: () => Promise<Keeping>
    // Tells how what is held differs from `held`, and then each change, until it is stopped. A thing that became the
    // person's is told again.
    readonly hear: (more: (change: Change) => void) => () => void
    // Resolves once each who `hear`s knows, from `held` or from what it was told, all that was kept before the call, in this
    // tab or another, and is still held. One who has not begun to `hear` is told nothing by it, and it waits while this
    // tab writes without a pause. A thread that answers for what a page kept calls it first: the word of the page's `keep`
    // may still be on its way.
    readonly caughtUp: () => Promise<void>
    // The listener of the source `Sub::Device`.
    readonly listen: (ask: Handle, send: (input: In) => void) => () => void
    readonly performs: Pick<host.Handlers<In, Out, unknown>, "Keep" | "Forget">
  }

  // The pieces of the things under `[mark, name, place]`, and `[mark, name, "person"]` for each thing of the person's.
  const THINGS = "things"
  // The relation, `[mark, root, thing]` for each thing that a root names, and the mark itself under `SET`.
  const ROOTS = "mark"
  const SET = "set"
  // The device's key, under `KEY` in the same store.
  const KEY = "key"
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

  // The device's key, as the database holds it.
  type Pair = { readonly key: string; readonly secret: CryptoKey }
  const ALGORITHM = "Ed25519"
  const hex = (of: ArrayBuffer): string => Array.from(new Uint8Array(of), byte => byte.toString(16).padStart(2, "0")).join("")

  const cannot = (words: string): Cannot => ({ type: "Cannot", words })
  const KEYLESS = cannot("This browser cannot sign what you write. Open this page in an up-to-date browser, at an https address.")
  const UNKEPT: Readonly<Record<Unkept, Cannot>> = {
    NoRoom: cannot("This device has no room for the key that signs what you write. Make some room, and open this page again."),
    Barred: cannot("This browser does not keep the key that signs what you write. Open this page in another browser."),
  }

  // `KEYLESS` where the page came over neither https nor localhost, and in a browser that makes no key of this kind.
  const made = async (): Promise<Pair | Cannot> => {
    if (!isSecureContext) return KEYLESS
    try {
      const pair = (await crypto.subtle.generateKey(ALGORITHM, false, ["sign", "verify"])) as CryptoKeyPair
      return { key: hex(await crypto.subtle.exportKey("raw", pair.publicKey)), secret: pair.privateKey }
    } catch (x) {
      if (x instanceof DOMException) return KEYLESS
      throw x
    }
  }

  const utf8 = new TextEncoder()
  const signerOf = ({ key, secret }: Pair): Signer => ({
    type: "Signer",
    key,
    sign: async ({ says, before, after }) => {
      const signature = await crypto.subtle.sign(ALGORITHM, secret, utf8.encode(says))
      return joined([utf8.encode(before + hex(signature) + after)])
    },
  })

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

  const keyIn = (tx: IDBTransaction): IDBRequest<Pair | undefined> => tx.objectStore(ROOTS).get(KEY)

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
      Keep: (e, at) => void answers(keep(e.roots), e.ask, at),
      Forget: (e, at) => void answers(forget(), e.ask, at),
    }
  }

  const refused = (x: unknown): Unkept => (x instanceof DOMException && x.name === "QuotaExceededError" ? "NoRoom" : "Barred")

  const nameOf = (thing: Named | Name): Name => (typeof thing === "string" ? thing : thing.name)

  // The bytes that `roots` bring, in pieces.
  const bytesOf = (roots: readonly Naming[]): ReadonlyMap<Name, readonly Uint8Array[]> =>
    new Map(roots.flatMap(({ thing, rests }) => [thing, ...rests]).flatMap(of => (typeof of === "string" ? [] : [[of.name, pieces(bytes(of.thing))]] as const)))

  const adds = (tx: IDBTransaction, mark: string, roots: readonly Naming[], brought: ReadonlyMap<Name, readonly Uint8Array[]>): void => {
    const [things, relation] = [tx.objectStore(THINGS), tx.objectStore(ROOTS)]
    for (const { thing, rests } of roots) for (const of of [thing, ...rests]) relation.put(true, [mark, thing.name, nameOf(of)])
    for (const [name, of] of brought) of.forEach((piece, place) => things.put(piece, [mark, name, place]))
    for (const of of persons(roots)) things.put(true, [mark, nameOf(of), "person"])
  }

  // The things that `roots` say are the person's.
  const persons = (roots: readonly Naming[]): readonly (Named | Name)[] =>
    roots.flatMap(({ thing, whose, rests }) => (whose === "Person" ? [thing, ...rests] : []))

  // The name of the object that a box keeps for a thing: the thing's name, in hex.
  const objectOf = (name: Name): string => hex(bytes(name).buffer)

  // Names what the person keeps, so what a box or another source holds of it lets in what waited. A write that the device
  // refused is named too: `line.ts` sends it all the same, and a box answers it.
  const wrote = (roots: readonly Naming[]): void => {
    for (const of of persons(roots)) writes.wrote(objectOf(nameOf(of)))
  }

  // A page that can keep nothing: a private window of some browsers, an address that is neither https nor localhost, or a
  // device too full to make the database.
  const barred = (why: Unkept, name: string, restart: () => void): T => {
    const keep = (roots: readonly Naming[]): Promise<Unkept> =>
      Promise.resolve(why).then(refusal => {
        wrote(roots)
        return refusal
      })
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
    let pair: Promise<Pair | Cannot> | undefined
    const signer: T["signer"] = async () => {
      const its = await (pair ??= made())
      return "words" in its ? its : signerOf(its)
    }
    return { signer, held: { type: "Barred" }, keep, replace: () => Promise.resolve(why), forget, hear: () => () => {}, caughtUp: () => Promise.resolve(), listen: () => () => {}, performs: performs(keep, forget) }
  }

  // Opens what this device keeps under `name`. Where several people sign in on one device, `name` says which person it is:
  // everything under it is shown to whoever opens it and goes out as theirs, and it has one key.
  // `restart` starts the page again after the set was forgotten.
  export const open = async (name: string, restart: () => void = () => location.reload()): Promise<T> => {
    const unable = (why: Unkept): T => barred(why, name, restart)
    return isSecureContext ? opened(name, restart).catch(x => unable(refused(x))) : unable("Barred")
  }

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
    // The readings of this tab that are not finished.
    const readings = new Set<IDBTransaction>()
    // A write goes before them. So a tab that writes without a pause hears of the other tabs when it pauses.
    const writing = async (): Promise<IDBTransaction> => {
      const at = await db
      for (const tx of readings) tx.abort()
      readings.clear()
      return at.transaction([THINGS, ROOTS], "readwrite", { durability: "strict" })
    }
    // What `asks` reads in one transaction, which starts again behind a write that ended it. So `asks` changes nothing before
    // it has read everything.
    const read = async <V>(asks: (tx: IDBTransaction) => Promise<V>): Promise<V> => {
      const tx = (await db).transaction([THINGS, ROOTS])
      readings.add(tx)
      try {
        return await asks(tx)
      } catch (x) {
        if (readings.has(tx)) throw x
        return read(asks)
      } finally {
        readings.delete(tx)
      }
    }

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
      if ((await read(tx => got(markIn(tx)))) !== mark) return restart()
      await Promise.all([...hearing].map(look => look()))
    }
    const tabs = new BroadcastChannel(database(name))
    tabs.onmessage = stirred
    // The event rises from the document. A worker has none, and hears of no return.
    addEventListener("visibilitychange", stirred)
    if (old) tabs.postMessage(null)
    // For what another tab did since `first`.
    void stirred()

    // What this tab kept, for those who `hear`: another tab can replace it before they look, and it is gone then too.
    const ours = new Map<Name, Whose>()

    // Runs `asks` over the set and tells every tab. What no root names after it is deleted if it takes any root away.
    const changed = async (tx: IDBTransaction, takes: boolean, asks: (relation: IDBObjectStore) => void | Promise<void>): Promise<void> => {
      const now = await whole(tx, async () => {
        await asks(tx.objectStore(ROOTS))
        return markIn(tx)
      })
      if (now.result !== mark) {
        restart()
        // The page starts again, so nobody waits for this answer.
        await new Promise<never>(() => {})
      }
      // Asked now that there is something to lose, and not waited for: a browser may ask the person. A worker cannot ask.
      if (!lasting) void navigator.storage.persist?.()
      tabs.postMessage(null)
      // It is done whatever comes of this: what it leaves, the next opening deletes.
      if (takes) await writing().then(tx => whole(tx, () => swept(tx))).catch(() => {})
      void stirred()
    }

    function keep(roots: readonly Root[]): Promise<Keeping>
    function keep(roots: readonly Naming[]): Promise<Keeping | "Lacks">
    async function keep(roots: readonly Naming[]): Promise<Keeping | "Lacks"> {
      if (roots.length === 0) return "Kept"
      const all = roots.flatMap(({ thing, rests }) => [thing, ...rests])
      const gone = roots.flatMap(({ instead }) => instead)
      const brought = bytesOf(roots)
      const lent = all.map(nameOf).filter(name => !brought.has(name))
      try {
        const tx = await writing()
        if (lent.length > 0) {
          const [there, names] = await Promise.all([got(markIn(tx)), named(tx, mark)])
          if (there === mark && lent.some(name => !names.has(name))) return "Lacks"
        }
        tx.addEventListener("complete", () => {
          for (const { thing, whose, rests } of roots) for (const of of [thing, ...rests]) ours.set(nameOf(of), whose)
          wrote(roots)
        })
        await changed(tx, gone.length > 0, relation => {
          for (const root of gone) relation.delete(under(mark, root))
          adds(tx, mark, roots, brought)
        })
        return "Kept"
      } catch (x) {
        wrote(roots)
        return refused(x)
      }
    }
    const replace: T["replace"] = async replaces => {
      if (replaces.length === 0) return "Kept"
      try {
        const tx = await writing()
        await changed(tx, true, async relation => {
          for (const { root, by } of replaces) {
            const names = new Set((await got(relation.getAllKeys(under(mark, root)))).map(key => (key as [string, Name, Name])[2]))
            if (names.size === 0) continue
            relation.delete(under(mark, root))
            // What the root named is there, and a full device has no room to put it again.
            adds(tx, mark, by, new Map([...bytesOf(by)].filter(([name]) => !names.has(name))))
          }
        })
        return "Kept"
      } catch (x) {
        return refused(x)
      }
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

    const signer: T["signer"] = async () => {
      try {
        const found = await read(tx => got(keyIn(tx)))
        if (found !== undefined) return signerOf(found)
        const fresh = await made()
        if ("words" in fresh) return fresh
        const tx = await writing()
        const pair = await whole(tx, async () => {
          const there = await got(keyIn(tx))
          if (there === undefined) tx.objectStore(ROOTS).put(fresh, KEY)
          return there ?? fresh
        })
        return signerOf(pair)
      } catch (x) {
        return UNKEPT[refused(x)]
      }
    }

    const hear: T["hear"] = more => {
      const known = new Map(held.map(([name, whose]) => [name, whose]))
      // What was told as gone, and has not come again.
      const lost = new Set<Name>()
      const looked = (): Promise<void> => read(async tx => {
        // Taken as the transaction starts, so that it finds what is in here, unless that is gone.
        const mine = [...ours].filter(([name]) => !known.has(name) && !lost.has(name))
        // Another tab forgot the set, and `stirred` starts this one again.
        if ((await got(markIn(tx))) !== mark) return
        const { came, went: left } = await differs(tx, mark, known)
        const unseen = await named(tx, mark).then(names => mine.filter(([name]) => !names.has(name)))
        const went = [...left, ...unseen.map(([name]) => name)]
        const theirs = [...came.map(([, whose]) => whose), ...left.map(name => known.get(name)), ...unseen.map(([, whose]) => whose)].includes("Person")
        for (const [name, whose] of came) known.set(name, whose), lost.delete(name)
        for (const name of went) known.delete(name), lost.add(name)
        if (came.length + went.length > 0 && hearing.has(look)) more({ things: came.map(([, , of]) => of), gone: [...went], whose: theirs ? "Person" : "Outside" })
      })
      // One look at a time, so what one tells the next one knows.
      let last = Promise.resolve()
      const look = (): Promise<void> => (last = last.then(looked, looked))
      hearing.add(look)
      void look()
      return () => void hearing.delete(look)
    }

    return {
      signer,
      held: { type: lasting ? "Lasting" : "Clearable", things: held.map(([, , of]) => of) },
      keep,
      replace,
      forget,
      hear,
      caughtUp: stirred,
      listen: (ask, send) => hear(change => send({ type: "Changed", ask, ...change })),
      performs: performs(keep, forget),
    }
  }
}
export default device
