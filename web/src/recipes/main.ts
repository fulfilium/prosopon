// The recipe box's page: the framework's host over the box's program (`crates/prosopon-recipes`) and over the store of
// record, which each tab holds over what the device keeps, and answers its program from.

import device from "../prosopon/device"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import type { Keeping } from "../wire/generated/prosopon"
import type { Source } from "../wire/generated/viewtree"
import init, { RecipesOffice, RecipesPage, RecipesSheets } from "./recipes.js"

const [kept] = await Promise.all([device.open("recipe-box"), init({ module_or_path: new URL("./recipes_bg.wasm", import.meta.url) })])

// The scene photographs three more stores of record: `?answer=held` never answers, `?answer=offline` cannot be reached, and
// `?answer=refused` refuses to remove a recipe, after a moment in which the page shows the removal.
const answer = new URLSearchParams(location.search).get("answer")
const box = new RecipesOffice(JSON.stringify(kept.held))
const office = answer === "refused" ? box.keeping() : box

const NOT_KEPT: Record<Exclude<Keeping, "Kept">, string> = {
  NoRoom: "Not kept: this device has no room left.",
  Barred: "Not kept: this browser does not let the page keep anything.",
}
plain.serve("/office", async body => {
  switch (answer) {
    case "held": return new Promise<string>(() => {})
    case "offline": throw new TypeError("offline")
    case "refused": await new Promise(answered => setTimeout(answered, 800))
  }
  // A write is in the box once the device keeps it.
  const keeping = await kept.keep(JSON.parse(office.roots(body)), "Person", [])
  return keeping === "Kept" ? office.send(body) : office.refuse(body, NOT_KEPT[keeping])
})

const more = sources.bell()
kept.hear(({ things }) => {
  office.receive(JSON.stringify(things))
  more.ring()
})

plain.mount<sources.Stored | sources.Undone, Source<object>>({
  page: "recipes",
  make: flags => new RecipesPage(flags),
  flags: () => office.flags("ada", crypto.randomUUID(), BigInt(Date.now())),
  listen: sources.page("/office", plain.toast, { whose: "Person", pause: more.pause }),
  device: kept,
  layers: new RecipesSheets(),
})
