// The example's box, kept in the page: no server runs behind it. It holds two tasks and tells the page about them as a
// stream does, one whole frame at a time. A person's act is answered at once ("taken"); the verdict follows later, as a
// frame served at a state that holds the object the box sealed for the act, as a real box's would say. The box takes every act on the first task and refuses
// every one on the second, which is how the page shows a refusal that applies the moment it is heard.

import type { At } from "../wire/generated/viewtree"

type Standing = { readonly state: "open" } | { readonly state: "done" } | { readonly state: "refused"; readonly words: string }
type Task = { readonly id: number; readonly title: string } & Standing

const REFUSED: Standing = { state: "refused", words: "Needs a second person" }
// Long enough that the person sees "Sending…", short enough that a timer reading is still inside the window.
const VERDICT_MS = 300

export namespace office {
  const tasks: Task[] = [
    { id: 1, title: "Send the report to Ada", state: "open" },
    { id: 2, title: "Close Ada's account", state: "open" },
  ]
  const listeners = new Set<(frame: string, at: At) => void>()
  // The objects the box has written so far: every state it serves holds them.
  const landed: string[] = []
  const state = (): At => ({ read: { tasks: [...landed] }, waiting: [], refused: [] })

  const tell = (): void => {
    const frame = JSON.stringify({ tasks })
    listeners.forEach(send => send(frame, state()))
  }

  // The stream: its first frame is the whole list, sent when the page opens it.
  export const watch = (send: (frame: string, at: At) => void): (() => void) => {
    listeners.add(send)
    send(JSON.stringify({ tasks }), state())
    return () => void listeners.delete(send)
  }

  const verdict = (id: number, step: "take" | "undo"): Standing =>
    step === "undo" ? { state: "open" } : id === 2 ? REFUSED : { state: "done" }

  let sealed = 0

  // `/tasks/<id>/take` or `/tasks/<id>/undo`: taken at once, the verdict a moment later. The object the box sealed for
  // the act, or none for a path it does not know.
  export const post = (path: string): string | null => {
    const match = /^\/tasks\/(\d+)\/(take|undo)$/.exec(path)
    if (match === null) return null
    const object = `act-${sealed++}`
    const id = Number(match[1])
    const step = match[2] === "undo" ? "undo" : "take"
    setTimeout(() => {
      const at = tasks.findIndex(t => t.id === id)
      if (at >= 0) tasks[at] = { id, title: (tasks[at]?.title ?? ""), ...verdict(id, step) }
      landed.push(object)
      tell()
    }, VERDICT_MS)
    return object
  }
}

export default office
