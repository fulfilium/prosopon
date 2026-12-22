// The recipe box's page: the framework's host over the box's program (`crates/prosopon-recipes`) and over the store of
// record, which this page keeps and answers the tab from.

import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import type { Source } from "../wire/generated/viewtree"
import init, { RecipesOffice, RecipesPage } from "./recipes.js"

await init({ module_or_path: new URL("./recipes_bg.wasm", import.meta.url) })

// The scene photographs three more stores of record: `?answer=held` never answers, `?answer=offline` cannot be reached, and
// `?answer=refused` refuses to remove a recipe, after a moment in which the page shows the removal.
const answer = new URLSearchParams(location.search).get("answer")
const office = answer === "refused" ? RecipesOffice.keeping() : new RecipesOffice()
plain.serve("/office", async body => {
  switch (answer) {
    case "held": return new Promise<string>(() => {})
    case "offline": throw new TypeError("offline")
    case "refused": await new Promise(answered => setTimeout(answered, 800))
  }
  return office.send(body)
})

plain.mount<sources.Stored | sources.Undone, Source<object>>({
  page: "recipes",
  make: flags => new RecipesPage(flags),
  flags: () => office.flags("ada", Math.floor(Date.now() / 1000)),
  listen: sources.page("/office", plain.toast),
})
