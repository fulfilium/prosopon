import { test } from "node:test"
import assert from "node:assert/strict"
import stream from "../src/prosopon/stream"

test("a stream keeps the last id over a socket made anew, hears no replaced socket, and is given up and made anew once", () => {
  const asked: string[] = []
  const sockets: ((type: string, e?: { data: string; lastEventId: string }) => void)[] = []
  const make = (after: string): stream.Socket => {
    asked.push(after)
    const heard = new Map<string, (e: never) => void>()
    sockets.push((type, e) => heard.get(type)?.(e as never))
    return { readyState: 1, addEventListener: (type: string, l: (e: never) => void) => void heard.set(type, l), close: () => {} }
  }
  const frames: [string, string][] = []
  let gaveUp = 0
  let back = (): void => {}
  let gone = (): void => {}
  const open = stream.open(make, { frame: (data, id) => void frames.push([data, id]), gaveUp: () => void gaveUp++ }, (b, g) => {
    ;[back, gone] = [b, g]
    return () => {}
  })
  const frame = (socket: number, data: string, lastEventId: string): void => sockets[socket]!("message", { data, lastEventId })

  frame(0, "a", "1")
  open.look()
  frame(1, "b", "")
  frame(0, "late", "9")
  open.look()
  assert.deepEqual(asked, ["", "1", "1"])
  assert.deepEqual(frames, [["a", "1"], ["b", "1"]])

  back()
  gone()
  gone()
  assert.equal(gaveUp, 1)
  back()
  assert.deepEqual(asked, ["", "1", "1", "1"])
})
