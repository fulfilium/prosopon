// The gallery's pages (`crates/prosopon-gallery`): the component library's catalogue drawn on one page, which takes no
// input, and at `?sheets` a page that opens each of the catalogue's sheets over itself.

import plain from "../prosopon/plain"
import init, { GalleryPage, GallerySheets, SheetsPage } from "./gallery.js"

await init({ module_or_path: new URL("./gallery_bg.wasm", import.meta.url) })

if (new URLSearchParams(location.search).has("sheets")) plain.mount({ page: "sheets", make: flags => new SheetsPage(flags), layers: new GallerySheets() })
else plain.mount({ page: "gallery", make: flags => new GalleryPage(flags) })
