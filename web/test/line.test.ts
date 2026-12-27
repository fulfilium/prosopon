import { test } from "node:test"
import assert from "node:assert/strict"
import line from "../src/prosopon/line"
import type sources from "../src/prosopon/sources"
import type { Root } from "../src/wire/generated/prosopon"
import type { Syncing } from "../src/wire/generated/viewtree"

const root = (thing: string): Root => ({ thing: { name: thing, thing }, whose: "Person", rests: [], instead: [] })
const settled = (): Promise<void> => new Promise(done => setTimeout(done, 0))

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
    post: things => new Promise(answer => posts.push({ things: things.map(({ thing }) => thing.thing), answer })),
    listen: to => {
      streams += 1
      ear = to
      return () => (ear = undefined)
    },
  })
  const has = [...texts]
  const took = new Set<string>()
  // The letters that differ from the one before, and the letter that was refused.
  let changes = 1
  let letter = [...texts]
  let holder: "Here" | "Away" | "Refused" = "Here"
  let syncing: Syncing<readonly Root[]> | undefined
  let stop = (): void => {}
  const start = (): void => {
    const now = has.filter(text => !took.has(text))
    if (now.join() !== letter.join()) {
      changes += 1
      if (holder === "Refused") holder = "Here"
    }
    letter = now
    const next: Syncing<readonly Root[]> = holder === "Away" ? { type: "Wait" } : holder === "Refused" ? { type: "Listen" } : { type: "Send", letter: now.map(root), readings: [] }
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
  page.posts[0]!.answer({ type: "Done" })
  await settled()
  assert.deepEqual([page.posts.map(({ things }) => things), page.said], [[["a"], ["a"]], ["Opened", "Opened"]])
  page.stop()
})

test("a line whose post did not arrive closes, and the network's return opens another", async () => {
  const page = told(["a"])
  page.ear()!.opened([])
  page.posts[0]!.answer({ type: "Unreached" })
  await settled()
  assert.equal(page.ear(), undefined)
  online()
  assert.equal(page.streams(), 2)
  page.ear()!.opened([])
  assert.deepEqual([page.posts.map(({ things }) => things), page.said], [[["a"], ["a"]], ["Opened", "Unreached", "Online", "Opened"]])
  page.stop()
  await settled()
})

test("the next source has a stream of its own, and hears nothing that was posted for the one before", async () => {
  const opened: line.Ear[] = []
  const posts: ((posted: line.Posted) => void)[] = []
  let closed = 0
  const holds = line.of({ post: () => new Promise(answer => posts.push(answer)), listen: ear => (opened.push(ear), () => void (closed += 1)) })
  const heard: [number, string][] = []
  const start = (ask: number): (() => void) =>
    holds({ type: "Send", letter: [root(`${ask}`)], readings: [] }, ask as never, input => heard.push([ask, input.type === "Stored" ? (JSON.parse(new TextDecoder().decode(input.body)) as { readonly type: string }).type : input.type]))
  const stop = start(1)
  opened[0]!.opened([])
  stop()
  const last = start(2)
  assert.deepEqual([opened.length, closed], [2, 1])
  opened[1]!.opened([])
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

// In every order of a few steps, with a holder that refuses each letter.
test("a refused letter is posted again only for a try, another one is posted, and the stream stands", async () => {
  const steps = ["Write", "Bring", "Refuse", "Try"] as const
  const orders = (length: number): (typeof steps)[number][][] => (length === 0 ? [[]] : orders(length - 1).flatMap(order => steps.map(step => [...order, step])))
  for (const order of orders(5)) {
    const page = told(["a"])
    page.ear()!.opened([])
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
