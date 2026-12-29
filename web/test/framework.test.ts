// The framework's files name nothing of the application: `prosopon/` imports only itself and the framework's generated
// contract (`wire/generated/viewtree.ts`, `prosopon.ts`, `components.ts`, `sourcefield.ts`, `tileshost.ts`). A second application then takes the directory by moving it,
// and the moved files compile unchanged. Each application's page (`counter/`, `example/`, `slides/`, `viewer/`) is held to the same rule, with
// its own wasm module (`<app>.js`, copied beside the bundle) and the generated types of its own program (`wire/generated/<app>.ts`) besides.

import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

const SRC = "web/src";

// What a framework file may reach, by path from web/src.
const FRAMEWORK = [/^prosopon\//, /^wire\/generated\/(viewtree|prosopon|components|sourcefield|tileshost)\.ts$/];

const APPS = ["counter", "balancingpole", "example", "slides", "viewer", "source", "tiles"];

// What a file of an application's page may reach besides: its own wasm module, and the types it exchanges with it.
const allowed = (app: string): RegExp[] => [...FRAMEWORK, new RegExp(`^${app}/${app}\\.js$`), new RegExp(`^wire/generated/${app}\\.ts$`)];

const filesOf = (dir: string): string[] => readdirSync(join(SRC, dir)).filter((f) => f.endsWith(".ts") && !f.endsWith(".d.ts")).map((f) => `${dir}/${f}`);

const importsOf = (file: string): string[] =>
  [...readFileSync(join(SRC, file), "utf8").matchAll(/(?:from|import\()\s*"(\.[^"]*)"/g)].map((m) => {
    const at = join(dirname(file), m[1] ?? "");
    return existsSync(join(SRC, `${at}.ts`)) ? `${at}.ts` : at;
  });

const reached = (roots: readonly string[]): Map<string, string> => {
  const from = new Map<string, string>();
  const todo = [...roots];
  for (let file = todo.pop(); file !== undefined; file = todo.pop()) {
    for (const to of importsOf(file)) {
      if (from.has(to) || roots.includes(to)) continue;
      from.set(to, file);
      if (to.endsWith(".ts")) todo.push(to);
    }
  }
  return from;
};

test("the framework imports nothing of the application, by path, however far an import leads", () => {
  const roots = filesOf("prosopon");
  assert.ok(roots.length >= 12, "the framework's files were found");
  for (const [to, by] of reached(roots)) assert.ok(FRAMEWORK.some((ok) => ok.test(to)), `${by} reaches ${to}, which is the application's`);
});

for (const app of APPS) {
  test(`the ${app}'s page imports nothing of the application, by path, however far an import leads`, () => {
    const roots = filesOf(app);
    assert.ok(roots.length >= 1, `the ${app}'s page was found`);
    for (const [to, by] of reached(roots)) assert.ok(allowed(app).some((ok) => ok.test(to)), `${by} reaches ${to}, which is the application's`);
  });
}

const NAMES_THE_APPLICATION = /\/api\/|rich"/i;

const codeOf = (file: string): string =>
  readFileSync(join(SRC, file), "utf8").split("\n").filter((l) => !/^\s*(\/\/|\*|\/\*)/.test(l)).join("\n");

test("no file of the framework names the application, an API path or a stored name", () => {
  for (const file of [...filesOf("prosopon"), ...APPS.flatMap(filesOf)]) assert.ok(!NAMES_THE_APPLICATION.test(codeOf(file)), `${file} names the application`);
});

// The parts of `crates/components` and their stylesheet are the framework's too: no application's name, no colour of their own.

const CRATE = "crates/components";

// The crate's files: those at its root, and in `src` and `tests`.
const crateFiles = (): string[] => ["", "src", "tests"].flatMap((d) => readdirSync(join(CRATE, d)).filter((f) => f.includes(".")).map((f) => join(CRATE, d, f)));

test("the components crate names no application and depends on no application's crate", () => {
  const files = crateFiles();
  assert.ok(files.length >= 10, "the crate's files were found");
  for (const file of files) assert.ok(!NAMES_THE_APPLICATION.test(readFileSync(file, "utf8")), `${file} names the application`);
  const manifest = readFileSync(join(CRATE, "Cargo.toml"), "utf8");
  const dependencies = [...manifest.matchAll(/^\[(?:target\.[^\n]*\.)?(?:dev-)?dependencies\]\n((?:[^\[\n][^\n]*\n)*)/gm)]
    .flatMap((m) => (m[1] ?? "").split("\n"))
    .flatMap((line) => /^([a-z0-9_-]+)\s*[.=]/.exec(line)?.slice(1) ?? []);
  assert.deepEqual([...dependencies].sort(), ["clocked", "partnames", "prodrome", "prodrome_json", "prodrome_wasm_exports", "proptest", "prosopon", "prosopon-store", "qrcodegen", "scene", "serde", "serde_json", "trybuild", "ts-rs", "viewtree", "wasm-bindgen"]);
});

// The properties whose values may carry a colour. Beside `var(…)`, a number or a unit they take only these words.
// `Highlight` and its text are the person's own colours, which forced colours give for a chosen thing, and `ButtonText`
// is the one they give for what a button holds.
const COLOURED = /^(color|background(-color)?|border(-(top|right|bottom|left))?(-color)?|outline(-color)?|fill|stroke|box-shadow|text-shadow|caret-color|accent-color)$/;
const STRUCTURAL = new Set(["none", "solid", "dashed", "dotted", "inset", "inherit", "initial", "unset", "currentcolor", "transparent", "highlight", "highlighttext", "buttontext"]);

test("the stylesheet of the parts sets structure over custom properties and holds no colour", () => {
  const css = readFileSync("crates/components/src/components.css", "utf8").replace(/\/\*[\s\S]*?\*\//g, "").replace(/"[^"]*"/g, '""');
  assert.ok(!/@import|url\(/.test(css), "the stylesheet reaches no other file");
  assert.ok(!/#[0-9a-f]{3,8}\b|\b(rgba?|hsla?|hwb|lab|lch|oklab|oklch|color|color-mix|light-dark)\(/i.test(css), "a colour is written out");
  const declarations = [...css.matchAll(/\{([^{}]*)\}/g)].flatMap((m) => (m[1] ?? "").split(";")).map((d) => d.trim()).filter((d) => d !== "");
  assert.ok(declarations.length >= 30, "the declarations were found");
  for (const declaration of declarations) {
    const [property = "", ...rest] = declaration.split(":");
    if (!COLOURED.test(property.trim())) continue;
    const words = rest.join(":").replace(/var\(--[a-z0-9-]+\)/g, "").replace(/-?[0-9.]+[a-z%]*/g, "").split(/[\s,]+/).filter((w) => w !== "");
    for (const word of words) assert.ok(STRUCTURAL.has(word.toLowerCase()), `\`${declaration}\` sets a colour of its own: ${word}`);
  }
});

test("the file server gives a stylesheet and a data file the media types a browser needs", async () => {
  // A browser refuses a stylesheet that is not served as `text/css`, so a page that links one cannot be served without it.
  const site = mkdtempSync(join(tmpdir(), "prosopon-serve-"));
  const served = { "style.css": "text/css", "data.json": "application/json", "index.html": "text/html", "main.js": "text/javascript" };
  for (const name of Object.keys(served)) writeFileSync(join(site, name), "x");
  const server = spawn("node", ["web/serve.mjs", site, "0"], { stdio: ["ignore", "pipe", "pipe"] });
  try {
    // The server prints its address as its one line.
    const base = await new Promise<string>((found, lost) => {
      server.on("error", lost);
      server.stdout?.on("data", (line) => found(line.toString().trim()));
    });
    for (const [name, type] of Object.entries(served)) {
      const response = await fetch(`${base}${name}`);
      assert.equal(response.headers.get("content-type")?.split(";")[0], type, name);
    }
  } finally {
    server.kill();
  }
});
