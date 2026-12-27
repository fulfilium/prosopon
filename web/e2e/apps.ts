// This repository's applications, built and served for their scenes.

import { execFileSync } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { serveSite, servedForSuite } from "../harness/harness";

/**
 * The directory of the application `app` as it is shipped, `nix build .#prosopon-<app>`, which leaves out any file git does
 * not track. It is read-only.
 */
export const built = (app: string): string =>
  execFileSync("nix", ["build", `.#prosopon-${app}`, "--no-link", "--print-out-paths"], { encoding: "utf8" }).trim();

/**
 * Serves the application `app` as it is shipped (`built`). With nothing to add, the flake's own app serves it. `prepare`
 * adds what the scene reads from the same host, to a copy of the built page.
 */
export async function serve(app: string, prepare?: (site: string) => void): Promise<string> {
  if (prepare === undefined) return servedForSuite("nix", ["run", `.#prosopon-${app}`, "--", "0"]);
  const site = mkdtempSync(join(tmpdir(), `prosopon-${app}-`));
  execFileSync("cp", ["-r", "--no-preserve=mode", `${built(app)}/.`, site], { encoding: "utf8" });
  prepare(site);
  return serveSite(site);
}
