// The recipe box's page: the framework's host over the box's program (`crates/prosopon-recipes`) and over the store of
// record. Each tab has a store of its own, which holds the invented recipes when it opens. This device keeps what the person
// writes, and the page sends the store what it lacks, as it would send it to a server that lost it.

import device from "../prosopon/device"
import line from "../prosopon/line"
import plain from "../prosopon/plain"
import seed from "../prosopon/seed"
import sources from "../prosopon/sources"
import type { Source } from "../wire/generated/viewtree"
import init, { RecipesOffice, RecipesPage, RecipesSheets } from "./recipes.js"

const [kept] = await Promise.all([device.open("recipe-box"), init({ module_or_path: new URL("./recipes_bg.wasm", import.meta.url) })])

// The scene photographs three more stores of record: `?answer=held` never answers, `?answer=offline` cannot be reached, and
// `?answer=refused` refuses to remove a recipe, after a moment in which the page shows the removal.
const answer = new URLSearchParams(location.search).get("answer")
const box = new RecipesOffice(seed.drawn(), "ada")
const office = answer === "refused" ? box.keeping() : box

plain.serve("/office", async body => {
  switch (answer) {
    case "held": return new Promise<string>(() => {})
    case "offline": throw new TypeError("offline")
    case "refused": await new Promise(answered => setTimeout(answered, 800))
  }
  return office.send(body)
})

plain.mount<sources.Stored | sources.Undone, Source<readonly line.Said[]>>({
  page: "recipes",
  make: flags => new RecipesPage(flags),
  flags: () => office.flags(seed.drawn(), BigInt(Date.now()), JSON.stringify(kept.held)),
  listen: sources.page("/office", line.kept(kept), plain.toast),
  device: kept,
  layers: new RecipesSheets(),
})
