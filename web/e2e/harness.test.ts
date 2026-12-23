// What an application outside this repository takes: a server of its own that it starts and stops, and a built page's
// server, which answers a request that is no address.

import assert from "node:assert/strict";
import { copyFileSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { serveSite, served, suite } from "../harness/harness";

const site = mkdtempSync(join(tmpdir(), "prosopon-harness-"));
copyFileSync("web/serve.mjs", join(site, "serve.mjs"));
writeFileSync(join(site, "index.html"), `<!doctype html><meta charset="utf-8"><title>here</title>`);

const address = await serveSite(site);
const { page, scene } = await suite("harness");

scene("a request that is no address is answered, and the server goes on", async () => {
  await page.navigate(address);
  const status = (path: string): Promise<number> => page.evaluate(`fetch(location.origin + ${JSON.stringify(path)}).then((answer) => answer.status)`);
  assert.equal(await status("//?again"), 400);
  assert.equal(await status("/%"), 400);
  assert.equal(await status("/"), 200);
});

scene("a server that is stopped leaves its port to the next one", async () => {
  const command = (port: string): readonly string[] => [join(site, "serve.mjs"), site, port];
  const first = await served("node", command("0"));
  await first.stop();
  const again = await served("node", command(new URL(first.address).port));
  assert.equal(again.address, first.address);
  await again.stop();
});
