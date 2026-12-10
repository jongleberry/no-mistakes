import { globSync } from "fast-glob";
import { readdirSync } from "node:fs";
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
