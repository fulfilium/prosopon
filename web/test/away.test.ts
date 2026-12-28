import { test } from "node:test"
import assert from "node:assert/strict"
import away, { serve } from "../src/prosopon/away"

const settled = (): Promise<void> => new Promise(done => setImmediate(done))

// The page's clock. A page that is held runs no task, and its alarms are late.
const clock = { now: 0, alarms: [] as { readonly at: number; readonly f: () => void }[] }
Object.assign(globalThis, {
  performance: { now: () => clock.now },
  setTimeout: (f: () => void, ms: number) => clock.alarms.push({ at: clock.now + ms, f }),
})
const ring = (): void => {
  const due = clock.alarms.filter(a => a.at <= clock.now)
  clock.alarms = clock.alarms.filter(a => a.at > clock.now)
  due.forEach(a => a.f())
}
const runs = async (ms: number): Promise<void> => {
  for (const end = clock.now + ms; clock.now < end; ) {
    clock.now += 10
    ring()
  }
  await settled()
}

type Made = { onmessage: ((e: { readonly data: string }) => void) | null; onerror: (() => void) | null; readonly asked: string[]; stopped: boolean }

// A page that asks, the workers it made, and what it heard.
const page = () => {
  const made: Made[] = []
  const heard: string[] = []
  const answers = away<string, string>({
    spawn: () => {
      const asked: string[] = []
      const worker = { onmessage: null, onerror: null, asked, stopped: false, postMessage: (ask: string) => void asked.push(ask), terminate: () => void (worker.stopped = true) }
      made.push(worker)
      return worker as unknown as Worker
    },
    loading: 5000,
    limit: 1000,
    unanswered: (ask, why) => `${ask}: ${why}`,
  })
  return {
    made,
    heard,
    ask: (...asks: string[]) => asks.forEach(ask => void answers(ask).then(answer => heard.push(answer))),
    says: (worker: number, data: string) => made[worker]!.onmessage?.({ data }),
    breaks: (worker: number) => made[worker]!.onerror?.(),
  }
}

test("a worker has one ask at a time, and one that is slow or breaks fails that ask alone", async () => {
  const p = page()
  p.ask("a", "b", "c", "d")
  await runs(4000)
  assert.deepEqual(p.made[0]!.asked, [])
  p.says(0, "Loaded")
  await runs(900)
  assert.deepEqual([p.made[0]!.asked, p.heard], [["a"], []])
  await runs(200)
  assert.deepEqual([p.heard, p.made[0]!.stopped], [["a: Slow"], true])
  p.says(1, "Loaded")
  p.breaks(1)
  p.says(2, "Loaded")
  await runs(900)
  p.says(2, "c: done")
  await runs(900)
  p.says(2, "d: done")
  await runs(9000)
  assert.deepEqual(p.heard, ["a: Slow", "b: Broke", "c: done", "d: done"])
  assert.deepEqual(p.made.map(w => [w.asked, w.stopped]), [[["a"], true], [["b"], true], [["c", "d"], false]])
})

test("a worker that did not load fails every ask that waits, and its second fault does not stop the worker after it", async () => {
  const p = page()
  p.ask("a", "b")
  await runs(5100)
  await settled()
  p.ask("c")
  p.breaks(1)
  p.ask("d")
  p.breaks(1)
  p.says(2, "Loaded")
  p.says(2, "d: done")
  await runs(9000)
  assert.deepEqual([p.heard, p.made.map(w => w.stopped)], [["a: Unloaded", "b: Unloaded", "c: Unloaded", "d: done"], [true, true, false]])
})

test("time in which the page was held does not count, and what waited is heard before the worker is stopped", async () => {
  const p = page()
  p.ask("a")
  p.says(0, "Loaded")
  await runs(950)
  clock.now += 60_000
  // The alarm rings before the letter that waited.
  ring()
  await runs(50)
  p.says(0, "a: done")
  await runs(9000)
  assert.deepEqual([p.heard, p.made[0]!.stopped], [["a: done"], false])
})

test("a worker says that it loaded, answers, and gives the page a load that failed and an ask that threw", async () => {
  const said: string[] = []
  const worker: { postMessage: (m: string) => void; onmessage?: (e: { readonly data: string }) => void } = { postMessage: m => void said.push(m) }
  Object.assign(globalThis, { self: worker, reportError: (e: Error) => said.push(e.message) })
  serve<string, string>(Promise.reject(new Error("no font")))
  await settled()
  serve<string, string>(Promise.resolve(ask => {
    if (ask === "bad") throw new Error("crashed")
    return Promise.resolve(`${ask}: done`)
  }))
  await settled()
  worker.onmessage!({ data: "a" })
  await settled()
  worker.onmessage!({ data: "bad" })
  await settled()
  assert.deepEqual(said, ["no font", "Loaded", "a: done", "crashed"])
})
