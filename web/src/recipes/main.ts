// The recipe box's page: the framework's host over the box's program (`crates/prosopon-recipes`) and over the store of
// record. Each tab has a store of its own, which holds the invented recipes when it opens. This device keeps what the person
// writes, and the page sends the store what it lacks, as it would send it to a server that lost it.

import device from "../prosopon/device"
import line from "../prosopon/line"
import plain from "../prosopon/plain"
import seed from "../prosopon/seed"
import sources from "../prosopon/sources"
import type { Keeping } from "../wire/generated/prosopon"
import type { Source } from "../wire/generated/viewtree"
import init, { RecipesOffice, RecipesPage, RecipesSheets } from "./recipes.js"

// Who is signed in.
const PERSON = "ada"
const [kept] = await Promise.all([device.open(`recipe-box-${PERSON}`), init({ module_or_path: new URL("./recipes_bg.wasm", import.meta.url) })])

// The scene photographs three more stores of record: `?answer=held` never answers, `?answer=offline` cannot be reached, and
// `?answer=refused` refuses each write, after a moment in which the page shows it.
const answer = new URLSearchParams(location.search).get("answer")
const box = new RecipesOffice(seed.drawn(), PERSON)
const office = answer === "refused" ? box.keeping() : box

let keeping: Promise<Keeping> = Promise.resolve("Kept")
const keeps: Parameters<typeof line.kept>[0] = { ...kept, keep: roots => (keeping = kept.keep(roots)) }

plain.serve("/office", async body => {
  switch (answer) {
    case "held": return new Promise<string>(() => {})
    case "offline": throw new TypeError("offline")
    case "refused": await new Promise(answered => setTimeout(answered, 800))
  }
  // What this tab's box alone has is gone with the tab, so it is out of reach while the device does not keep.
  if ((await keeping) !== "Kept") throw new TypeError("this device does not keep the box")
  return office.send(body)
})

plain.mount<sources.Stored | sources.Undone, Source<readonly line.Said[]>>({
  page: "recipes",
  make: flags => new RecipesPage(flags),
  flags: () => office.flags(seed.drawn(), BigInt(Date.now()), JSON.stringify(kept.held)),
  listen: sources.page("/office", line.kept(keeps), plain.toast),
  device: kept,
  layers: new RecipesSheets(),
})
