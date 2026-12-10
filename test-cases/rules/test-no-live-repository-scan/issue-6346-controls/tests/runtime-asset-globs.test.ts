import { globSync } from "fast-glob";
import { readdirSync } from "node:fs";
import { join } from "node:path";
import defaultPath from "node:path";
import * as path from "node:path";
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

test("uses the declared cwd of a literal glob", () => {
  globSync("*.sql", { cwd: path.join("assets", "migrations") });
});

test("a local cwd helper can redirect the glob", () => {
  const path = { join: (..._components: string[]) => "src" };
  globSync("*.sql", { cwd: path.join("assets", "migrations") });
});

test("interpolation can select a sibling of the declared asset directory", () => {
  const root = "assets/migrations";
  globSync(`${root}-source/**`);
  readdirSync(`${root}-source`);
});

test("interpolation followed by a slash stays in a declared subtree", () => {
  const root = "assets/migrations";
  globSync(`${root}/local/**`);
});

test("reads a declared asset with a default Node path import", () => {
  readdirSync(defaultPath.join("assets", "migrations"));
});
