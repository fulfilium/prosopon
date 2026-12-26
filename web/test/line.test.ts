import { test } from "node:test"
import assert from "node:assert/strict"
import line from "../src/prosopon/line"
import type sources from "../src/prosopon/sources"
import type { Root } from "../src/wire/generated/prosopon"

const root = (thing: string): Root => ({ thing: { name: thing, thing }, rests: [] })
const settled = (): Promise<void> => new Promise(done => setTimeout(done, 0))

// A program that has `texts` to say and says again what the line did not take since it opened, as `signed::Shelf` does.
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
  let away = false
  let stop = (): void => {}
  const start = (): void => {
    stop()
    stop = holds(away ? { type: "Wait" } : { type: "Send", letter: has.filter(text => !took.has(text)).map(root), readings: [] }, 1 as never, hear)
  }
  const hear = (input: sources.Stored): void => {
    if (input.type === "Stored") {
      const line = JSON.parse(new TextDecoder().decode(input.body)) as { readonly type: string; readonly things: readonly string[] }
      said.push(line.type)
      if (line.type === "Opened") took.clear()
      if (line.type === "Took") line.things.forEach(thing => took.add(thing))
    } else {
      said.push(input.type)
      away = input.type !== "Online"
    }
    start()
  }
  start()
  return { posts, said, streams: () => streams, ear: () => ear, add: (text: string) => (has.push(text), start()), stop: () => stop() }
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
  const network = new EventTarget()
  Object.assign(globalThis, { addEventListener: network.addEventListener.bind(network), removeEventListener: network.removeEventListener.bind(network) })
  const page = told(["a"])
  page.ear()!.opened([])
  page.posts[0]!.answer({ type: "Unreached" })
  await settled()
  assert.equal(page.ear(), undefined)
  network.dispatchEvent(new Event("online"))
  assert.equal(page.streams(), 2)
  page.ear()!.opened([])
  assert.deepEqual([page.posts.map(({ things }) => things), page.said], [[["a"], ["a"]], ["Opened", "Unreached", "Online", "Opened"]])
  page.stop()
  await settled()
})
