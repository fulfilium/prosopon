// The example's store of record, kept in the page: no server runs behind it. The store itself is the example's own
// module (`ExampleOffice`): it holds two tasks, takes the objects a page sends and refuses every write about the
// second task with its words. This file only carries its frames: the stream tells the page whatever the office holds,
// and a send is answered a moment later, long enough that the page shows the write as on its way.

import type { At } from "../wire/generated/viewtree"
import { ExampleOffice } from "./example.js"

// Long enough that the person sees the write going, short enough that a timer reading is still inside the window.
const VERDICT_MS = 300

export namespace office {
  let kept: ExampleOffice | undefined
  const listeners = new Set<(frame: string, at: At) => void>()
  const nothing: At = { read: {}, waiting: [], refused: [] }

  const held = (): ExampleOffice => (kept ??= new ExampleOffice())

  const tell = (): void => {
    const frame = held().frame()
    listeners.forEach(send => send(frame, nothing))
  }

  // The stream: its first frame is everything the office holds, sent when the page opens it.
  export const watch = (send: (frame: string, at: At) => void): (() => void) => {
    listeners.add(send)
    send(held().frame(), nothing)
    return () => void listeners.delete(send)
  }

  // `/store/send`: the office takes the objects at once and answers a moment later with what it holds; the other pages
  // of the stream hear the same frame.
  export const send = (body: unknown): Promise<string> =>
    new Promise(answer =>
      setTimeout(() => {
        const frame = held().send(JSON.stringify(body))
        answer(frame)
        tell()
      }, VERDICT_MS),
    )
}

export default office
