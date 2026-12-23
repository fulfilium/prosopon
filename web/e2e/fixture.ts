// The viewer's fixture stores, into `<site>/fixture/` of a built page, so the page reads them from the host that served it:
// the ones written by the code the Rust scene reads them with (`crates/prosopon-viewer/tests/support/fixture.rs`), and the
// library's own `alpha`, `beta` and `gamma` (`crates/prosopon-viewer/tests/stores`), in `fixture/library/`.

import { execFileSync } from "node:child_process";
import { cpSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export function fixtureStores(site: string, ...options: readonly "--long"[]): void {
  execFileSync("cargo", ["run", "--quiet", "-p", "prosopon-viewer", "--example", "fixture", "--", join(site, "fixture"), ...options], { encoding: "utf8" });
  cpSync("crates/prosopon-viewer/tests/stores", join(site, "fixture", "library"), { recursive: true });
}

/**
 * A store of the library as it lies in a directory with an `objects/`, copied into `<site>/fixture/measured/` with the
 * `index.json` that `prodrome manifest` would write, which a store served from a plain host needs.
 */
export function measuredStore(directory: string): (site: string) => void {
  return (site) => {
    const target = join(site, "fixture", "measured");
    cpSync(join(directory, "objects"), join(target, "objects"), { recursive: true });
    const names = readdirSync(join(target, "objects")).filter((file) => file.endsWith(".py")).map((file) => file.slice(0, -3)).sort();
    writeFileSync(join(target, "index.json"), JSON.stringify(names));
  };
}
