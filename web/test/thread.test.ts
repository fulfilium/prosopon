import { test } from "node:test"
import assert from "node:assert/strict"
import thread from "../src/prosopon/thread"
import type sources from "../src/prosopon/sources"

const settled = (): Promise<void> => new Promise(done => setImmediate(done))

type Made = { onmessage: ((e: { readonly data: unknown }) => void) | null; onerror: (() => void) | null; readonly words: unknown[]; stopped: boolean }

// Two pages over one thread, the workers it made, and what each page heard.
const pages = () => {
  const made: Made[] = []
  const over = thread.over<string>(() => {
    const worker: Made = { onmessage: null, onerror: null, words: [], stopped: false }
    made.push(worker)
    return Object.assign(worker, { postMessage: (word: unknown) => void worker.words.push(word), terminate: () => void (worker.stopped = true) }) as unknown as Worker
  })
  const heard: string[] = []
  const tell = (page: number) => (input: sources.Stored): void => void heard.push(`${page} ${input.type === "Stored" ? new TextDecoder().decode(input.body) : input.type === "Refused" ? input.words : input.type}`)
  return {
    made,
    heard,
    asks: (page: number, letter: string) => over({ type: "Send", letter, needs: { readings: [], holds: "shown" } }, page, tell(page)),
    says: (worker: number, letter: number, answer: unknown) => made[worker]!.onmessage?.({ data: { letter, answer } }),
  }
}
const asked = (letter: number, said: string): unknown => ({ type: "Asked", letter, body: JSON.stringify({ letter: said, needs: { readings: [], holds: "shown" } }) })

test("each page hears the answer to its own letter", async () => {
  const p = pages()
  const stops = [p.asks(1, "one"), p.asks(2, "two")]
  assert.deepEqual(p.made.map(worker => worker.words), [[asked(1, "one"), asked(2, "two")]])
  p.says(0, 2, { type: "Refused", status: 403, words: "No." })
  p.says(0, 1, { type: "Done", body: "all" })
  await settled()
  assert.deepEqual(p.heard.sort(), ["1 all", "2 No."])
  stops.forEach(stop => stop())
})

test("a letter that the page stops is let go, and its answer is not told", async () => {
  const p = pages()
  p.asks(1, "one")()
  p.says(0, 1, { type: "Done", body: "all" })
  await settled()
  assert.deepEqual(p.made[0]!.words, [asked(1, "one"), { type: "LetGo", letter: 1 }])
  assert.deepEqual(p.heard, [])
})

test("a worker that ends leaves each letter without an answer, and the next letter starts another", async () => {
  const p = pages()
  p.asks(1, "one")
  p.asks(2, "two")
  p.made[0]!.onerror?.()
  await settled()
  assert.deepEqual([p.made.length, p.made[0]!.stopped, p.heard], [1, true, ["1 Unreached", "2 Unreached"]])
  const stop = p.asks(1, "one")
  p.made[0]!.onerror?.()
  assert.deepEqual([p.made.length, p.made[1]!.stopped, p.made[1]!.words], [2, false, [asked(3, "one")]])
  p.says(1, 3, { type: "Done", body: "all" })
  await settled()
  assert.deepEqual(p.heard.at(-1), "1 all")
  stop()
})

test("two threads on one worker are each heard and answered on their own port", async () => {
  // A worker has it and node does not.
  Object.assign(globalThis, { reportError: assert.fail })
  const served = (words: string) => {
    const answers: unknown[] = []
    const said: unknown[] = []
    const port: thread.Port = { onmessage: null, postMessage: answer => void said.push(answer) }
    const program: thread.Threaded = {
      subs: () => "[]",
      effects: () => JSON.stringify(answers.splice(0)),
      input: () => undefined,
      asked: () => undefined,
      reply: json => void answers.push({ letter: (JSON.parse(json) as { letter: number }).letter, answer: { type: "Done", body: words } }),
    }
    thread.serve(Promise.resolve({ program, holds: () => assert.fail("this program opens no line") }), port)
    return { said, asks: (letter: number) => port.onmessage?.({ data: { type: "Asked", letter, body: "" } } as Parameters<NonNullable<thread.Port["onmessage"]>>[0]) }
  }
  const [one, two] = [served("one"), served("two")]
  await settled()
  one.asks(1)
  two.asks(2)
  await settled()
  assert.deepEqual([one.said, two.said], [[{ letter: 1, answer: { type: "Done", body: "one" } }], [{ letter: 2, answer: { type: "Done", body: "two" } }]])
})
