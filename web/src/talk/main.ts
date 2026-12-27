// The talk's page: the framework's painter over its program. `?n=` says how many messages the talk has. `?who=Ada` and
// `?who=Bo` are the pages of two people who write to each other, each from what this browser keeps for them.

import type { Root } from "../wire/generated/prosopon"
import type { Source } from "../wire/generated/viewtree"
import device from "../prosopon/device"
import effects from "../prosopon/effects"
import line from "../prosopon/line"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import stream from "../prosopon/stream"
import init, { LettersPage, TalkPage } from "./talk.js"

const asked = new URLSearchParams(location.search)
const who = asked.get("who")
await init({ module_or_path: new URL("./talk_bg.wasm", import.meta.url) })
if (who === "Ada" || who === "Bo") await letters(who)
else talk(Number(asked.get("n") ?? 200))

function talk(messages: number): void {
  const seed = (): string => Array.from(crypto.getRandomValues(new Uint8Array(32)), byte => byte.toString(16).padStart(2, "0")).join("")
  plain.mount({ page: "talk", make: flags => new TalkPage(flags), flags: () => JSON.stringify([[seed(), seed(), seed()], messages]) })
}

// The letters for `to` go to the server, which hands them to whoever listens now, and those for `who` come from it.
function between(who: "Ada" | "Bo", to: "Ada" | "Bo"): line.Carrier {
  return {
    // The next letter waits for word of this one, so a request that nobody answers is given up.
    post: letter =>
      effects.heard(fetch(`/letters/${to}`, { method: "POST", body: JSON.stringify(letter.map(({ thing }) => thing.thing)), signal: AbortSignal.timeout(20_000) }), async response =>
        response.ok ? effects.done(null) : { type: "Refused", status: response.status, words: await response.text() },
      ),
    listen: ear =>
      stream.open(stream.of(`/letters/${who}`), {
        frame: things => ear.heard(JSON.parse(things), "Outside"),
        opened: () => ear.opened([]),
        gaveUp: ear.lost,
      }).close,
  }
}

async function letters(who: "Ada" | "Bo"): Promise<void> {
  const kept = await device.open(`letters-${who}`)
  // The keys of an example, which anybody may know.
  const seeds = ["a", "b", "c"].map(digit => digit.repeat(64))
  const [device_, other] = [line.kept(kept), line.of(between(who, who === "Ada" ? "Bo" : "Ada"))]
  plain.mount<sources.Stored | sources.Undone, Source<readonly Root[]>>({
    page: "letters",
    make: flags => new LettersPage(flags),
    flags: () => JSON.stringify({ who, seeds, device: kept.held }),
    listen: sources.holders(holder => (holder === "Device" ? device_ : other), plain.toast),
    device: kept,
  })
}
