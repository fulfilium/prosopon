// A stream the box keeps open, the reconnect the browser's own: given up after GIVE_UP failures with no open between
// them, or at once when the browser has closed it or gone offline, and opened anew when the network may be back.

export namespace stream {
  export type Health = { readonly type: "Open" } | { readonly type: "Trying"; readonly failures: number } | { readonly type: "GivenUp" }
  export type Event = { readonly type: "Opened" } | { readonly type: "Failed"; readonly closed: boolean }

  export const GIVE_UP = 3
  export const START: Health = { type: "Trying", failures: 0 }
  const OPEN: Health = { type: "Open" }
  const GIVEN_UP: Health = { type: "GivenUp" }

  const failures = (h: Health): number => (h.type === "Trying" ? h.failures : 0)

  // Given up is final for a socket: the stream comes back as a new one.
  export const step = (h: Health, e: Event): Health =>
    h.type === "GivenUp" ? h
    : e.type === "Opened" ? (h.type === "Open" ? h : OPEN)
    : e.closed || failures(h) + 1 >= GIVE_UP ? GIVEN_UP
    : { type: "Trying", failures: failures(h) + 1 }

  // The part of `EventSource` read here; `CLOSED` spells `EventSource.CLOSED`, so node never needs the global.
  export type Socket = {
    readonly readyState: number
    addEventListener(type: "open" | "error", l: () => void): void
    addEventListener(type: "message", l: (e: { readonly data: string; readonly lastEventId: string }) => void): void
    close(): void
  }
  const CLOSED = 2

  // `id` is the last one the server has given this stream, kept over a socket made anew; empty when it has given none.
  export type Ends = { readonly frame: (data: string, id: string) => void; readonly opened?: () => void; readonly gaveUp?: () => void }

  // The slow tick is for a tab that stays shown and online while the box restarts; `back` opens nothing unless the
  // stream was given up, so the tick is no poll. `gone` says the browser has lost the network, which an open stream does
  // not notice by itself.
  export type Wake = (back: () => void, gone: () => void) => () => void

  export const TICK_MS = 30_000

  export const background: Wake = (back, gone) => {
    const tick = setInterval(back, TICK_MS)
    self.addEventListener("online", back)
    self.addEventListener("offline", gone)
    return () => (clearInterval(tick), self.removeEventListener("online", back), self.removeEventListener("offline", gone))
  }

  export const browser: Wake = (back, gone) => {
    const shown = (): void => void (document.visibilityState === "visible" && back())
    const unwake = background(back, gone)
    document.addEventListener("visibilitychange", shown)
    return () => (unwake(), document.removeEventListener("visibilitychange", shown))
  }

  // `look` makes the stream anew at once, whatever its health: for an application that has learned something of the
  // server by another way, such as a post that failed.
  export type T = { readonly close: () => void; readonly look: () => void }

  // Every open is told, a reconnect's included; a given-up stream is made anew when `wake` says the network may be back.
  // `make` is given the last id heard, empty before the first, to ask for what came after it: the browser sends that id
  // on its own reconnects only.
  export const open = (make: (after: string) => Socket, ends: Ends, wake: Wake = browser): T => {
    let after = ""
    let h: Health = START
    const give = (at: Socket, e: Event): void => {
      const was = h
      h = step(h, e)
      if (h !== was && h.type === "GivenUp") (at.close(), ends.gaveUp?.())
    }
    const listen = (at: Socket): Socket => {
      // A socket that was replaced is heard no more.
      const heard = (k: () => void): void => void (at === s && k())
      at.addEventListener("open", () => heard(() => ((h = step(h, { type: "Opened" })), ends.opened?.())))
      at.addEventListener("message", e => heard(() => ((after = e.lastEventId || after), ends.frame(e.data, after))))
      at.addEventListener("error", () => heard(() => give(at, { type: "Failed", closed: at.readyState === CLOSED })))
      return at
    }
    let s: Socket
    const anew = (): void => {
      h = START
      s = listen(make(after))
    }
    anew()
    const look = (): void => (s.close(), anew())
    const unwake = wake(
      () => void (h.type === "GivenUp" && anew()),
      () => give(s, { type: "Failed", closed: true }),
    )
    return { close: () => (unwake(), s.close()), look }
  }

  export const of = (url: string) => (): Socket => new EventSource(url)
}
export default stream
