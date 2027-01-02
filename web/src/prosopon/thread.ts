// One store that the pages of a tab read, in a worker. A page's store sends it the letter that it would send to the
// server, and the thread answers as the server does (`prosopon_store::keeper`). `serve` is the worker's half, and
// `over` is the thread as a holder of a page's store. A worker that says other things too gives the thread a port of its
// own.
//
// A thread that also answers for what a page kept on the device calls `caughtUp` of its `device.T` before it answers a
// question asked after a new write, because the device's word of the write can come after the question. The letters of
// the store need no such call: each brings what the page writes (`Thread::asked` in `prosopon_store`).

import type { Answered, Asked, LetGo, Letter } from "../wire/generated/prosopon"
import type { Handle, Holder, SubPatch, Telling } from "../wire/generated/viewtree"
import deliver, { type Page } from "./deliver"
import drain from "./drain"
import mailbox from "./mailbox"
import sources from "./sources"
import subscribed from "./subscribed"

// What a page says to the thread. The body is the text that a server is posted.
type Word = (Asked & { readonly body: string }) | LetGo

export namespace thread {
  // Where the thread hears a page and answers it: the worker's own scope, or a port that the page gave the worker.
  export type Port = {
    readonly postMessage: (word: Answered) => void
    onmessage: ((event: MessageEvent<Word>) => void) | null
  }

  // What a page has of its thread: the worker, or a port into one with the worker's faults. A
  // `terminate` that ends a worker with other holders has to give each of them its `onerror`, or their letters wait.
  export type Runs = {
    readonly postMessage: (word: Word) => void
    readonly terminate: () => void
    onmessage: ((event: MessageEvent<Answered>) => void) | null
    onmessageerror: ((event: MessageEvent) => void) | null
    onerror: ((event: ErrorEvent) => void) | null
  }

  // What a thread asks of its program. A class that `export_element!` exports has it, and so may one of the application's
  // own, which also reads the store itself.
  export type Threaded = Page & { readonly subs: () => string; readonly effects: () => string }

  export type Kept<L> = {
    readonly program: Threaded
    // The lines of the store to its holders: the device and the server.
    readonly holds: (holder: Holder) => sources.Holds<L>
  }

  // `restart` of `device.open` in a worker: the fault ends the worker, and the page's next letter starts another.
  export const restart = (): void => reportError(new Error("the device forgot the store, so its thread starts again"))

  // The worker's half. A word that comes before the store is open waits for it. The browser gives a fault to the page as
  // the worker's `error`, and the page ends the worker then.
  export const serve = <L>(opening: Promise<Kept<L>>, port: Port = self): void => {
    const ready = opening.then(({ program, holds }) => {
      const lines = subscribed.of<Handle, Telling<L>, sources.Stored>((slot, line, send) => holds(line.holder)(line, slot, send), drain.DRAWN)
      const step = (): void => {
        for (const patch of JSON.parse(program.subs()) as SubPatch<Handle, Telling<L>>[]) lines.apply(patch, box.send)
        for (const answered of JSON.parse(program.effects()) as Answered[]) port.postMessage(answered)
      }
      // A line takes an error of `send` for a holder that it cannot reach, so none leaves here.
      const faults = (take: () => void): void => {
        try {
          take()
        } catch (fault) {
          reportError(fault)
        }
      }
      const box = mailbox.of<sources.Stored | Word>(input =>
        faults(() => {
          if (input.type === "Asked") program.reply(JSON.stringify({ type: input.type, letter: input.letter }), new TextEncoder().encode(input.body))
          else if (input.type === "LetGo") program.input(JSON.stringify(input))
          else deliver(program, input)
          step()
        }),
      )
      box.turn(() => faults(step))
      return box
    })
    ready.catch(reportError)
    port.onmessage = ({ data }: MessageEvent<Word>): void => void ready.then(box => box.send(data), () => {})
  }

  // The page's half. When the worker ends, each letter that waits is not answered, as when a server cannot be reached;
  // the store says it again, and that starts another worker.
  export const over = <L>(spawn: () => Runs): sources.Holds<L> => {
    type Waits = { readonly answer: (response: Response) => void; readonly fail: (why: unknown) => void }
    const waiting = new Map<Letter, Waits>()
    let worker: Runs | undefined
    let letters = 0

    const begun = (): Runs => {
      const begins = spawn()
      const ended = (): void => {
        begins.terminate()
        // It may have said more before it ended, and a second fault of it is not one of the worker after it.
        begins.onerror = begins.onmessageerror = begins.onmessage = null
        worker = undefined
        const lost = [...waiting.values()]
        waiting.clear()
        for (const { fail } of lost) fail(new Error("the thread ended"))
      }
      begins.onerror = begins.onmessageerror = ended
      begins.onmessage = ({ data: { letter, answer } }: MessageEvent<Answered>): void => {
        const waits = waiting.get(letter)
        waiting.delete(letter)
        switch (answer.type) {
          case "Done":
            return waits?.answer(new Response(answer.body))
          case "Refused":
            return waits?.answer(new Response(answer.words, { status: answer.status }))
          case "Unreached":
            return waits?.fail(new Error("the thread does not reach the server"))
        }
      }
      return begins
    }

    // The thread holds a letter until it has something for it (`prosopon_store::keeper`), yet its line rests. An answer
    // that leaves the page's letter as it was is given again to the same letter at once, so no rest would spin.
    return sources.over((body, signal) =>
      new Promise((answer, fail) => {
        const letter = ++letters
        waiting.set(letter, { answer, fail })
        signal.addEventListener("abort", () => {
          if (!waiting.delete(letter)) return
          worker?.postMessage({ type: "LetGo", letter } satisfies Word)
          fail(signal.reason)
        })
        worker ??= begun()
        worker.postMessage({ type: "Asked", letter, body } satisfies Word)
      }))
  }
}
export default thread
