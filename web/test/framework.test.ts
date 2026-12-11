// The framework's files name nothing of the application: `prosopon/` imports only itself and the framework's generated
// contract (`wire/generated/viewtree.ts`, `prosopon.ts`). A second application then takes the directory by moving it,
// and the moved files compile unchanged. Each application's page (`example/`, `slides/`, `viewer/`) is held to the same rule, with
// its own wasm module (`<app>.js`, copied beside the bundle) as the one file besides.

import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";

const SRC = "web/src";

// What a framework file may reach, by path from web/src.
const FRAMEWORK = [/^prosopon\//, /^wire\/generated\/(viewtree|prosopon)\.ts$/];

const APPS = ["example", "slides", "viewer"];

// What a file of an application's page may reach besides: its own wasm module.
const allowed = (app: string): RegExp[] => [...FRAMEWORK, new RegExp(`^${app}/${app}\\.js$`)];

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

const codeOf = (file: string): string =>
  readFileSync(join(SRC, file), "utf8").split("\n").filter((l) => !/^\s*(\/\/|\*|\/\*)/.test(l)).join("\n");

test("no file of the framework names the application, an API path or a stored name", () => {
  for (const file of [...filesOf("prosopon"), ...APPS.flatMap(filesOf)]) assert.ok(!/\/api\/|rich"/i.test(codeOf(file)), `${file} names the application`);
});
