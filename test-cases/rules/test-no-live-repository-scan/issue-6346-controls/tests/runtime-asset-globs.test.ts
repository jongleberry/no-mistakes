import { globSync } from "fast-glob";
import { readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "vitest";

test("reads a declared asset subtree", () => {
  globSync("assets/migrations/local/**");
});

test("brace expansion can leave the declared tree", () => {
  globSync("assets/migrations/{../../src,local}/**");
});

test("a class can expand to a parent directory", () => {
  globSync("assets/migrations/[.][.]/src/**");
});

test("a long path can leave the tree after the retained prefix", () => {
  readdirSync("assets/migrations/a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../../../src");
});

test("reads a joined asset glob with literal components", () => {
  globSync(join("assets", "migrations", "*.sql"));
});

test("a local path helper can redirect the scan", () => {
  const join = (..._components: string[]) => "src/*";
  globSync(join("assets", "migrations", "*.sql"));
});
