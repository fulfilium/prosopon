// Runs a built full typesetter as a page does: a one-line document becomes HTML, and the editor colours its source.
// `node scripts/typesets.mjs <dir with typeset.js and typeset_bg.wasm>`
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const dir = process.argv[2];
const script = await import(pathToFileURL(join(dir, "typeset.js")).href);
script.initSync({ module: await readFile(join(dir, "typeset_bg.wasm")) });

const source = "= Typeset";
const typesetter = new script.Typesetter();
typesetter.set_file("/main.typ", source);
assert.match(JSON.parse(typesetter.compile_html("/main.typ")).html, /<h2>Typeset<\/h2>/);
assert.notDeepEqual(JSON.parse(script.Typesetter.highlight(source)), []);
