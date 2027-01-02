import { test } from "node:test"
import assert from "node:assert/strict"
import sources from "../src/prosopon/sources"

const settled = (): Promise<void> => new Promise(done => setImmediate(done))

const SERVERS: readonly sources.Answers[] = ["AtOnce", "WhenNews"]
const SENDS: Parameters<sources.Holds<never[]>>[0] = { type: "Send", letter: [], needs: { readings: [], holds: "shown" } }

test("a conversation that has ended tells no word and asks no more, whenever it ended", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] })
  // A status for each word: `Stored`, `Refused`, `Unreached`.
  for (const answers of SERVERS) for (const status of [200, 404, 500]) {
    for (const moment of ["by the word", "while the answer is read"] as const) {
      let stop = (): void => {}
      let ended = false
      let asked = 0
      const late: string[] = []
      const end = (): void => {
        ended = true
        stop()
      }
      // It does not obey its signal. A word of status 500 has no body to read, so its source ends before the response.
      const request = async (): Promise<Response> => {
        asked += 1
        // The source is standing, with its stop in hand.
        await settled()
        if (moment === "by the word") return new Response("words", { status })
        if (status === 500) end()
        const body = new ReadableStream<Uint8Array>({ pull: to => (end(), to.enqueue(new Uint8Array(1)), to.close()) }, { highWaterMark: 0 })
        return new Response(body, { status })
      }
      stop = sources.over(request, answers)(SENDS, 1 as never, word => {
        if (ended) late.push(word.type)
        else end()
      })
      await settled()
      t.mock.timers.tick(3_600_000)
      await settled()
      assert.deepEqual({ late, asked }, { late: [], asked: 1 }, `${answers}, status ${status}, ended ${moment}`)
    }
  }
})

test("a server that answers when it has news is asked again with no time passing", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] })
  let asked = 0
  const request = async (): Promise<Response> => ((asked += 1), new Response("words"))
  const stop = sources.over(request, "WhenNews")(SENDS, 1 as never, () => {})
  await settled()
  t.mock.timers.tick(0)
  assert.equal(asked, 2)
  stop()
})
