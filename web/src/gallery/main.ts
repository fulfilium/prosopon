// The gallery's page: the component library's catalogue (`crates/prosopon-gallery`) drawn on one page. The program takes
// no input and asks nothing of its host, so the page has no ports, no handlers and no surroundings to tell it.

import plain from "../prosopon/plain"
import { VERDICTS } from "../wire/generated/prosopon"
import init, { GalleryPage } from "./gallery.js"

await init({ module_or_path: new URL("./gallery_bg.wasm", import.meta.url) })

const root = document.getElementById("root")
if (root === null) throw new Error("the page has no #root")
const box = (): Element => document.scrollingElement ?? document.documentElement

plain.mount<never, never, never, never, { readonly box: () => Element }>(
  {
    page: "gallery",
    flags: () => "null",
    make: flags => new GalleryPage(flags),
    door: { plain: () => document.createElement("div"), held: () => Promise.resolve(null), owns: () => false },
    box,
    around: { box },
    verdicts: VERDICTS,
    handlers: {},
    listen: (slot): never => slot,
    surroundings: { input: (): never => { throw new Error("the gallery's surroundings are never told") }, hear: [] },
  },
  root,
)
