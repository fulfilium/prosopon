// This repository's applications, built and served for their scenes.

import { execFileSync } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { serveSite, servedForSuite } from "../harness/harness";

/**
 * Serves the application `app` as it is shipped, `nix build .#prosopon-<app>`, which leaves out any file git does not
 * track. With nothing to add, the flake's own app serves it. `prepare` adds what the scene reads from the same host, to a
 * copy of the built page, because the store is read-only.
 */
export async function serve(app: string, prepare?: (site: string) => void): Promise<string> {
  const flake = `.#prosopon-${app}`;
  if (prepare === undefined) return servedForSuite("nix", ["run", flake, "--", "0"]);
  const built = execFileSync("nix", ["build", flake, "--no-link", "--print-out-paths"], { encoding: "utf8" }).trim();
  const site = mkdtempSync(join(tmpdir(), `prosopon-${app}-`));
  execFileSync("cp", ["-r", "--no-preserve=mode", `${built}/.`, site], { encoding: "utf8" });
  prepare(site);
  return serveSite(site);
}
