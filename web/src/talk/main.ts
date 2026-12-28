// The talk's page: the framework's painter over its program. `?n=` says how many messages the talk has. `?who=Ada` and
// `?who=Bo` are the pages of two people who write to each other, each from what this browser keeps for them.

import type { Given } from "../wire/generated/prosopon"
import type { Source } from "../wire/generated/viewtree"
import device from "../prosopon/device"
import effects from "../prosopon/effects"
import line from "../prosopon/line"
import plain from "../prosopon/plain"
import seed from "../prosopon/seed"
import sources from "../prosopon/sources"
import stream from "../prosopon/stream"
import init, { LettersPage, TalkPage } from "./talk.js"

const asked = new URLSearchParams(location.search)
const who = asked.get("who")
await init({ module_or_path: new URL("./talk_bg.wasm", import.meta.url) })
if (who === "Ada" || who === "Bo") await letters(who)
else talk(Number(asked.get("n") ?? 200))

function talk(messages: number): void {
  plain.mount({ page: "talk", make: flags => new TalkPage(flags), flags: () => JSON.stringify([[seed.drawn(), seed.drawn()], [seed.drawn(), seed.drawn()], messages]) })
}

// The letters for `to` go to the server, which hands them to whoever listens now, and those for `who` come from it.
function between(who: "Ada" | "Bo", to: "Ada" | "Bo"): line.Carrier {
  return {
    // The next letter waits for word of this one, so a request that nobody answers is given up.
    post: things =>
      effects.heard(fetch(`/letters/${to}`, { method: "POST", body: JSON.stringify(things), signal: AbortSignal.timeout(20_000) }), async response =>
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

// One browser has the devices of both, so each page reads the other's public key there. How two people learn each other's
// keys is not a part of this example.
async function letters(who: "Ada" | "Bo"): Promise<void> {
  // Until the browser made the keys, everybody could sign as Ada or Bo. What was kept then proves nothing.
  for (const old of ["Ada", "Bo"]) indexedDB.deleteDatabase(`kept letters-${old}`)
  const [ada, bo] = await Promise.all([device.open("talk-Ada"), device.open("talk-Bo")])
  const [kept, other, to] = who === "Ada" ? ([ada, bo, "Bo"] as const) : ([bo, ada, "Ada"] as const)
  const [signer, others] = await Promise.all([kept.signer(), other.signer()])
  if (signer.type === "Cannot") return plain.instead(signer.words)
  if (others.type === "Cannot") return plain.instead(others.words)
  if (kept.held.type === "Barred" || other.held.type === "Barred")
    return plain.instead(`This browser keeps nothing for this page, so ${to} could not know that a message is from you. Open the page in a window that is not private.`)
  const keys = who === "Ada" ? [signer.key, others.key] : [others.key, signer.key]
  const [here, there] = [line.signed(kept, signer), line.of(between(who, to), signer)]
  plain.mount<sources.Stored | sources.Undone, Source<readonly Given[]>>({
    page: "letters",
    make: flags => new LettersPage(flags),
    flags: () => JSON.stringify({ who, run: seed.drawn(), keys, device: kept.held }),
    listen: sources.holders(holder => (holder === "Device" ? here : there), plain.toast),
    device: kept,
  })
}
