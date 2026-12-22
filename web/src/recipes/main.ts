// The recipe box's page: the framework's host over the box's program (`crates/prosopon-recipes`) and over the store of
// record, which this page keeps and answers the tab from.

import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import type { Syncing } from "../wire/generated/viewtree"
import init, { RecipesOffice, RecipesPage } from "./recipes.js"

await init({ module_or_path: new URL("./recipes_bg.wasm", import.meta.url) })

// `?answer=offline` is a store of record that cannot be reached, which the scene photographs.
const office = new RecipesOffice()
const offline = new URLSearchParams(location.search).get("answer") === "offline"
plain.serve("/office", body => (offline ? Promise.reject(new TypeError("offline")) : office.send(body)))

plain.mount<sources.Stored, Syncing<object>>({
  page: "recipes",
  make: flags => new RecipesPage(flags),
  flags: () => office.flags("ada", Math.floor(Date.now() / 1000)),
  listen: (slot, source, send) => sources.store("/office", source, slot, send),
})
