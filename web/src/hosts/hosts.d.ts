// The page's wasm module (`crates/prosopon-hosts`), copied beside the bundle by `web/run.sh`: declared so `tsc`
// resolves `import("./hosts.js")` while esbuild keeps it external.

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The stack of the page's two layers, as `layers.install` reads it. */
export class Stacking {
  constructor()
  reading(): string
  step(event: string): string
  free(): void
}

/** A mark's share and where it settles, as `settled` reads it. */
export class Settling {
  constructor()
  reading(): string
  step(event: string): string
  shown(at: string): string
  free(): void
}
