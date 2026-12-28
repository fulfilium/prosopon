// A function from an ask to its answer, on another thread. `serve` is the whole of a worker's script and gives the
// function; `away` is the same function for the page. A program takes either one, so it does not know where it is answered.

// The worker's half. A load that fails, or an ask that throws, is a fault of the worker: the browser prints it and gives
// it to the page as the worker's `error`. The page asks nothing
// before it hears `Loaded`, and then one ask at a time.
export const serve = <Ask, Answer>(loading: Promise<(ask: Ask) => Promise<Answer>>): void => {
  loading
    .then(answers => {
      self.onmessage = (e: MessageEvent<Ask>): void =>
        void Promise.resolve(e.data).then(answers).then(answer => self.postMessage(answer)).catch(reportError)
      self.postMessage("Loaded")
    })
    .catch(reportError)
}

const PIECE_MS = 100

// Calls `then` once the page has run for `ms`, unless `still` is false before. The time is counted in pieces, and a piece
// that ended late does not count, because the page was held in it. So `then` follows a piece in which the page ran, and
// a message that waited while the page was held is heard before. In a page that is hidden the browser makes every timer
// late, so `then` waits until the page is seen.
const after = (ms: number, still: () => boolean, then: () => void): void => {
  const began = performance.now()
  setTimeout(() => {
    if (!still()) return
    const left = performance.now() - began < 2 * PIECE_MS ? ms - PIECE_MS : ms
    if (left > 0) after(left, still, then)
    else then()
  }, PIECE_MS)
}

export namespace away {
  // Why a worker did not answer: it did not load, it took longer than the limit, or it broke.
  export type Why = "Unloaded" | "Slow" | "Broke"

  export type How<Ask, Answer> = {
    readonly spawn: () => Worker
    // How many milliseconds the worker may take to load.
    readonly loading: number
    // How many milliseconds it may take for one ask.
    readonly limit: number
    // What the program hears when the worker did not answer.
    readonly unanswered: (ask: Ask, why: Why) => Answer
  }
}

// The page's half. The worker has one ask at a time and the others wait here, so a worker that is slow or breaks fails
// that ask alone: it is stopped, because it cannot be interrupted, and a new one takes the next. One that does not load
// fails every ask that waits, and the ask after them starts a new one.
export const away = <Ask, Answer>({ spawn, loading, limit, unanswered }: away.How<Ask, Answer>): ((ask: Ask) => Promise<Answer>) => {
  type State = { readonly type: "None" } | { readonly type: "Working" } | { readonly type: "Idle"; readonly worker: Worker }
  type Asked = { readonly ask: Ask; readonly resolve: (answer: Answer) => void }
  const waiting: Asked[] = []
  let state: State = { type: "None" }

  // Waits for the worker's one next message, for `most` at the longest.
  const hear = <Said>(worker: Worker, most: number, heard: (said: Said) => void, lost: (why: "Slow" | "Broke") => void): void => {
    const working: State = { type: "Working" }
    const then = (to: State): void => {
      worker.onmessage = worker.onerror = null
      state = to
    }
    const stop = (why: "Slow" | "Broke"): void => {
      worker.terminate()
      then({ type: "None" })
      lost(why)
      next()
    }
    state = working
    worker.onmessage = (e: MessageEvent<Said>): void => {
      then({ type: "Idle", worker })
      heard(e.data)
      next()
    }
    worker.onerror = (): void => stop("Broke")
    after(most, () => state === working, () => stop("Slow"))
  }

  const next = (): void => {
    if (state.type === "Working" || waiting.length === 0) return
    if (state.type === "None") {
      const unloaded = (): void => waiting.splice(0).forEach(({ ask, resolve }) => resolve(unanswered(ask, "Unloaded")))
      return hear<"Loaded">(spawn(), loading, () => {}, unloaded)
    }
    const { worker } = state
    const { ask, resolve } = waiting.shift()!
    hear<Answer>(worker, limit, resolve, why => resolve(unanswered(ask, why)))
    worker.postMessage(ask)
  }

  return ask =>
    new Promise(resolve => {
      waiting.push({ ask, resolve })
      next()
    })
}
export default away
