// The gallery's page: the component library's catalogue (`crates/prosopon-gallery`) drawn on one page. The program takes
// no input and asks nothing of its host.

import plain from "../prosopon/plain"
import init, { GalleryPage } from "./gallery.js"

await init({ module_or_path: new URL("./gallery_bg.wasm", import.meta.url) })

plain.mount({ page: "gallery", make: flags => new GalleryPage(flags) })
