// The gallery's wasm module (`crates/prosopon-gallery`), copied beside the bundle by `web/run.sh`: declared
// so `tsc` resolves `import("./gallery.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The gallery page: the catalogue of the component library. */
export class GalleryPage extends Program {}
