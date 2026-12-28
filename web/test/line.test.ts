import { test } from "node:test"
import assert from "node:assert/strict"
import type device from "../src/prosopon/device"
import line from "../src/prosopon/line"
import type sources from "../src/prosopon/sources"
import type { Given } from "../src/wire/generated/prosopon"
import type { Syncing } from "../src/wire/generated/viewtree"

// Signs by putting its name in the hole.
const signer: device.Signer = { type: "Signer", key: "k", sign: ({ before, after }) => Promise.resolve(`${before}k${after}`) }
const root = (thing: string) => ({ type: "Root", thing: { name: thing, thing }, whose: "Person", rests: [], instead: [] }) satisfies Given
// What the program is told: the line that a holder said, or what became of the letter.
const said = (input: { readonly type: string; readonly body?: Uint8Array }): { readonly type: string } | string =>
  input.body === undefined ? input.type : (JSON.parse(new TextDecoder().decode(input.body)) as { readonly type: string })
const typeOf = (input: Parameters<typeof said>[0]): string => {
  const line = said(input)
  return typeof line === "string" ? line : line.type
}
const settled = (): Promise<void> => new Promise(done => setImmediate(done))

const network = new EventTarget()
Object.assign(globalThis, { addEventListener: network.addEventListener.bind(network), removeEventListener: network.removeEventListener.bind(network) })
const online = (): boolean => network.dispatchEvent(new Event("online"))

// A program that has `texts` to say and says again what the line did not take since it opened, as a shelf of signed writes does. It
// says a letter that was refused again when the network asks, as `viewtree::live` does.
const told = (texts: readonly string[]) => {
  const posts: { readonly things: readonly string[]; readonly answer: (posted: line.Posted) => void }[] = []
  const said: string[] = []
  let streams = 0
  let ear: line.Ear | undefined
  const holds = line.of({
    post: things => new Promise(answer => posts.push({ things, answer })),
    listen: to => {
      streams += 1
      ear = to
      return () => (ear = undefined)
    },
  }, signer)
  const has = [...texts]
  const took = new Set<string>()
  // The letters that differ from the one before, and the letter that was refused.
  let changes = 1
  let letter = [...texts]
  let holder: "Here" | "Away" | "Refused" = "Here"
  let syncing: Syncing<readonly Given[]> | undefined
  let stop = (): void => {}
  const start = (): void => {
    const now = has.filter(text => !took.has(text))
    if (now.join() !== letter.join()) {
      changes += 1
      if (holder === "Refused") holder = "Here"
    }
    letter = now
    const next: Syncing<readonly Given[]> = holder === "Away" ? { type: "Wait" } : holder === "Refused" ? { type: "Listen" } : { type: "Send", letter: now.map(root), needs: { readings: [], holds: "shown" } }
    // The runtime leaves a source alone that is the one before.
    if (JSON.stringify(next) === JSON.stringify(syncing)) return
    syncing = next
    stop()
    stop = holds(next, 1 as never, hear)
  }
  const hear = (input: sources.Stored): void => {
    if (input.type === "Stored") {
      const line = JSON.parse(new TextDecoder().decode(input.body)) as { readonly type: string; readonly things: readonly string[] }
      said.push(line.type)
      if (line.type === "Opened") took.clear()
      if (line.type === "Took") line.things.forEach(thing => took.add(thing))
    } else {
      said.push(input.type)
      holder = input.type === "Online" ? "Here" : input.type === "Unreached" ? "Away" : "Refused"
    }
    start()
  }
  start()
  return { posts, said, streams: () => streams, ear: () => ear, changes: () => changes, letter: () => letter, holder: () => holder, add: (text: string) => (has.push(text), start()), stop: () => stop() }
}

test("a line posts one letter at a time once it is open, and what was said meanwhile goes in the next, on one stream", async () => {
  const page = told(["a"])
  assert.equal(page.posts.length, 0)
  page.ear()!.opened([])
  page.add("b")
  page.add("c")
  await settled()
  assert.deepEqual(page.posts.map(({ things }) => things), [["a"]])
  page.posts[0]!.answer({ type: "Done" })
  await settled()
  assert.deepEqual(page.posts.map(({ things }) => things), [["a"], ["b", "c"]])
  page.posts[1]!.answer({ type: "Done" })
  await settled()
  assert.deepEqual([page.posts.length, page.streams(), page.said], [2, 1, ["Opened", "Took", "Took"]])
  page.stop()
  await settled()
  assert.equal(page.ear(), undefined)
})

test("what was posted before a line opened again is not taken for posted after it, and goes again", async () => {
  const page = told(["a"])
  page.ear()!.opened([])
  page.ear()!.opened([])
  await settled()
  page.posts[0]!.answer({ type: "Done" })
  await settled()
  assert.deepEqual([page.posts.map(({ things }) => things), page.said], [[["a"], ["a"]], ["Opened", "Opened"]])
  page.stop()
})

test("a line whose post did not arrive closes, and the network's return opens another", async () => {
  const page = told(["a"])
  page.ear()!.opened([])
  await settled()
  page.posts[0]!.answer({ type: "Unreached" })
  await settled()
  assert.equal(page.ear(), undefined)
  online()
  assert.equal(page.streams(), 2)
  page.ear()!.opened([])
  await settled()
  assert.deepEqual([page.posts.map(({ things }) => things), page.said], [[["a"], ["a"]], ["Opened", "Unreached", "Online", "Opened"]])
  page.stop()
  await settled()
})

test("the next source has a stream of its own, and hears nothing that was posted for the one before", async () => {
  const opened: line.Ear[] = []
  const posts: ((posted: line.Posted) => void)[] = []
  let closed = 0
  const holds = line.of({ post: () => new Promise(answer => posts.push(answer)), listen: ear => (opened.push(ear), () => void (closed += 1)) }, signer)
  const heard: [number, string][] = []
  const start = (ask: number): (() => void) =>
    holds({ type: "Send", letter: [root(`${ask}`)], needs: { readings: [], holds: "shown" } }, ask as never, input => heard.push([ask, typeOf(input)]))
  const stop = start(1)
  opened[0]!.opened([])
  await settled()
  stop()
  const last = start(2)
  assert.deepEqual([opened.length, closed], [2, 1])
  opened[1]!.opened([])
  await settled()
  posts[0]!({ type: "Done" })
  await settled()
  assert.deepEqual(heard, [[1, "Opened"], [2, "Opened"]])
  posts[1]!({ type: "Done" })
  await settled()
  assert.deepEqual(heard.at(-1), [2, "Took"])
  last()
  await settled()
  assert.equal(closed, 2)
})

const unsigned: Given = { type: "Unsigned", says: "s", before: "(", after: ")" }

test("a letter to another holder carries what this device signed", async () => {
  const posts: (readonly string[])[] = []
  const holds = line.of({ post: things => (posts.push(things), Promise.resolve({ type: "Done" })), listen: ear => (ear.opened([]), () => {}) }, signer)
  const heard: unknown[] = []
  const stop = holds({ type: "Send", letter: [root("a"), unsigned], needs: { readings: [], holds: "shown" } }, 1 as never, input => heard.push(said(input)))
  await settled()
  assert.deepEqual(posts, [["a", "(k)"]])
  assert.deepEqual(heard.at(-1), { type: "Took", things: ["a", "(k)"] })
  stop()
})

test("this device keeps a letter before it signs it, and signs also what it had no room for", async () => {
  for (const keeping of ["Kept", "NoRoom"] as const) {
    const order: string[] = []
    const kept: Parameters<typeof line.signed>[0] = {
      held: { type: "Barred" },
      keep: roots => (order.push(`keep ${roots.map(({ thing }) => thing.thing).join()}`), Promise.resolve(keeping)),
      replace: () => Promise.resolve("Kept"),
      hear: () => () => {},
    }
    const signs: device.Signer = { ...signer, sign: given => (order.push("sign"), signer.sign(given)) }
    const heard: unknown[] = []
    const stop = line.signed(kept, signs)({ type: "Send", letter: [root("a"), unsigned], needs: { readings: [], holds: "shown" } }, 1 as never, input => heard.push(said(input)))
    await settled()
    assert.deepEqual(order, ["keep a", "sign"])
    assert.deepEqual(heard.slice(1), [{ type: "Signed", things: ["(k)"] }, keeping === "Kept" ? { type: "Took", things: ["a"] } : "Unkept"])
    stop()
  }
})

test("this device keeps a letter of a page that signs nothing, and says when it has no room", async () => {
  for (const keeping of ["Kept", "NoRoom"] as const) {
    const asked: string[] = []
    const kept: Parameters<typeof line.kept>[0] = {
      held: { type: "Barred" },
      keep: roots => (asked.push(...roots.map(({ thing }) => thing.thing)), Promise.resolve(keeping)),
      replace: () => Promise.resolve("Kept"),
      hear: () => () => {},
    }
    const heard: unknown[] = []
    const stop = line.kept(kept)({ type: "Send", letter: [root("a")], needs: { readings: [], holds: "shown" } }, 1 as never, input => heard.push(said(input)))
    await settled()
    assert.deepEqual(asked, ["a"])
    assert.deepEqual(heard.at(-1), keeping === "Kept" ? { type: "Took", things: ["a"] } : "Unkept")
    stop()
  }
})

test("this device replaces a root also when it has no room for what it is given beside it, and nobody else is asked to", async () => {
  const replaces: Given = { type: "Replace", root: "mark", by: [{ thing: { name: "a", thing: "a" }, whose: "Person", rests: [], instead: [] }] }
  const letter = [root("b"), replaces]
  const asked: unknown[] = []
  const kept: Parameters<typeof line.signed>[0] = {
    held: { type: "Barred" },
    keep: () => Promise.resolve("NoRoom"),
    replace: all => (asked.push(...all), Promise.resolve("Kept")),
    hear: () => () => {},
  }
  const heard: unknown[] = []
  const stop = line.signed(kept, signer)({ type: "Send", letter, needs: { readings: [], holds: "shown" } }, 1 as never, input => heard.push(said(input)))
  await settled()
  assert.deepEqual(asked, [replaces])
  assert.equal(heard.at(-1), "Unkept")
  stop()

  const posts: (readonly string[])[] = []
  const other = line.of({ post: things => (posts.push(things), Promise.resolve({ type: "Done" })), listen: ear => (ear.opened([]), () => {}) }, signer)
  const end = other({ type: "Send", letter, needs: { readings: [], holds: "shown" } }, 1 as never, () => {})
  await settled()
  assert.deepEqual(posts, [["b"]])
  end()
})

test("this device tells what came apart from what it holds no more", async () => {
  let more: Parameters<device.T["hear"]>[0] = () => {}
  const kept: Parameters<typeof line.signed>[0] = {
    held: { type: "Clearable", things: ["mark"] },
    keep: () => Promise.resolve("Kept"),
    replace: () => Promise.resolve("Kept"),
    hear: tells => ((more = tells), () => {}),
  }
  const heard: unknown[] = []
  const stop = line.signed(kept, signer)({ type: "Listen" }, 1 as never, input => heard.push(said(input)))
  await settled()
  heard.length = 0
  more({ things: ["a"], gone: ["mark"], whose: "Person" })
  more({ things: [], gone: ["a"], whose: "Person" })
  assert.deepEqual(heard, [{ type: "Heard", things: ["a"] }, { type: "Gone", names: ["mark"] }, { type: "Gone", names: ["a"] }])
  stop()
})

// In every order of a few steps, with a holder that refuses each letter.
test("a refused letter is posted again only for a try, another one is posted, and the stream stands", async () => {
  const steps = ["Write", "Bring", "Refuse", "Try"] as const
  const orders = (length: number): (typeof steps)[number][][] => (length === 0 ? [[]] : orders(length - 1).flatMap(order => steps.map(step => [...order, step])))
  for (const order of orders(5)) {
    const page = told(["a"])
    page.ear()!.opened([])
    await settled()
    let answered = 0
    let tries = 0
    const refuse = async (): Promise<void> => {
      page.posts[answered++]?.answer({ type: "Refused", words: "No." })
      await settled()
    }
    for (const [i, step] of order.entries()) {
      switch (step) {
        case "Write":
          page.add(`b${i}`)
          break
        case "Bring":
          page.ear()!.heard([`x${i}`], "Outside")
          break
        case "Refuse":
          if (answered < page.posts.length) await refuse()
          break
        case "Try":
          tries += 1
          online()
          break
      }
      await settled()
      assert.ok(page.posts.length <= tries + page.changes(), order.join())
    }
    while (answered < page.posts.length) await refuse()
    assert.ok(page.posts.length <= tries + page.changes(), order.join())
    assert.deepEqual(page.posts.at(-1)!.things, page.letter(), order.join())
    assert.equal(page.holder(), "Refused", order.join())
    assert.equal(page.streams(), 1, order.join())
    page.stop()
    await settled()
  }
})
