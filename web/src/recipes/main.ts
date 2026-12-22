// The recipe box's page: the framework's host over the box's program (`crates/prosopon-recipes`) and over the store of
// record, which this page keeps and answers the tab from.

import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import { VERDICTS } from "../wire/generated/prosopon"
import type { Effect, Input } from "../wire/generated/prosopon"
import type { Handle, Syncing } from "../wire/generated/viewtree"
import init, { RecipesOffice, RecipesPage } from "./recipes.js"

type In = Input<object, Handle, Handle, Handle> | sources.Stored
type Out = Effect<Handle, never>
type Around = { readonly box: () => Element }

const ports: effects.Ports = {
  read: path => Promise.resolve(plain.refused(path)),
  post: path => Promise.resolve(plain.refused(path)),
  toast: plain.toast,
  offered: 5000,
}

const nowhere = plain.nowhere<In, Around>

await init({ module_or_path: new URL("./recipes_bg.wasm", import.meta.url) })

// `?answer=offline` is a store of record that cannot be reached, which the scene photographs.
const OFFICE = "/office"
const office = new RecipesOffice()
const offline = new URLSearchParams(location.search).get("answer") === "offline"
const reach = globalThis.fetch.bind(globalThis)
globalThis.fetch = (input, init) => {
  if (input !== OFFICE) return reach(input, init)
  if (offline) return Promise.reject(new TypeError("offline"))
  return Promise.resolve(new Response(office.send(String(init?.body))))
}

const root = document.getElementById("root")
if (root === null) throw new Error("the page has no #root")
const box = (): Element => document.scrollingElement ?? document.documentElement

plain.mount<In, Out, Handle, Syncing<object>, Around>(
  {
    page: "recipes",
    flags: () => office.flags("ada", Math.floor(Date.now() / 1000)),
    make: flags => new RecipesPage(flags),
    door: { plain: () => document.createElement("div"), held: () => Promise.resolve(null), owns: () => false },
    box,
    around: { box },
    verdicts: VERDICTS,
    handlers: { ...effects.performs<Around>(ports), Rendered: nowhere, Again: nowhere, Go: nowhere, Leave: nowhere, Replace: nowhere, Back: nowhere, Release: nowhere },
    listen: (slot, source, send) => sources.store(OFFICE, source, slot, send),
    surroundings: { input: () => ({ type: "Context" }), hear: [] },
  },
  root,
)
