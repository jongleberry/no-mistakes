import fastGlob from "fast-glob";
import { globSync, readdirSync } from "node:fs";
import { join, normalize, resolve } from "node:path";
import defaultPath from "node:path";
import * as path from "node:path";
import { test } from "vitest";

test("recursive traversal can leave a declared asset subtree", () => {
  fastGlob.sync("assets/migrations/local/**", { cwd: join(import.meta.dirname, "..") });
});

test("brace expansion can leave the declared tree", () => {
  fastGlob.sync("assets/migrations/{../../src,local}/**");
});

test("reports a character class in an asset glob", () => {
  fastGlob.sync("assets/migrations/[.][.]/src/**");
});

test("a long path can leave the tree after the retained prefix", () => {
  readdirSync("assets/migrations/a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../../../src");
});

test("a joined relative glob still needs a working directory", () => {
  fastGlob.sync(join("assets", "migrations", "*.sql"));
});

test("a local path helper can redirect the scan", () => {
  const join = (..._components: string[]) => "src/*";
  fastGlob.sync(join("assets", "migrations", "*.sql"));
});

test("uses the declared cwd of a literal glob", () => {
  fastGlob.sync("*.sql", { cwd: path.join(import.meta.dirname, "../assets", "migrations") });
});

test("a local cwd helper can redirect the glob", () => {
  const path = { join: (..._components: string[]) => "src" };
  fastGlob.sync("*.sql", { cwd: path.join("assets", "migrations") });
});

test("interpolation can select a sibling of the declared asset directory", () => {
  const root = "assets/migrations";
  fastGlob.sync(`${root}-source/**`);
  readdirSync(`${root}-source`);
});

test("interpolation followed by a slash stays in a declared subtree", () => {
  const root = "assets/migrations";
  fastGlob.sync(`${root}/local/*.sql`, { cwd: join(import.meta.dirname, "..") });
});

test("reads a declared asset with a default Node path import", () => {
  readdirSync(defaultPath.join(import.meta.dirname, "../assets", "migrations"));
});

function scanOptions() {
  return { cwd: "src" };
}

test("an opaque options producer cannot prove an asset cwd", () => {
  fastGlob.sync("assets/migrations/*.sql", scanOptions());
});

test("a spread options argument cannot prove an asset cwd", () => {
  fastGlob.sync("assets/migrations/*.sql", ...[scanOptions()] as const);
});

test("a spread tuple supplies the actual glob cwd", () => {
  globSync(...["assets/migrations/*.sql", { cwd: "src" }] as const);
});

test("a spread containing just a relative pattern leaves the base unproven", () => {
  globSync(...["assets/migrations/*.sql"] as const);
});

test("explicit undefined also leaves a relative pattern's base unproven", () => {
  globSync("assets/migrations/*.sql", undefined);
});

test("a brace arm can leave a fixture cwd supplied by a spread", () => {
  globSync(...["{../../src,local}/*.txt", { cwd: "tests/fixtures" }] as const);
});

test("a bounded pattern uses the fixture cwd supplied by a spread", () => {
  globSync(...["local/*.txt", { cwd: "tests/fixtures" }] as const);
});

function globFromFixtureCaller(cwd: string) {
  globSync(...["{../../src,local}/*.txt", { cwd }] as const);
}

function boundedGlobFromFixtureCaller(cwd: string) {
  globSync(...["local/*.txt", { cwd }] as const);
}

test("a caller-supplied fixture does not contain an escaping brace arm", () => {
  globFromFixtureCaller(defaultPath.join(import.meta.dirname, "fixtures"));
});

test("a caller-supplied fixture contains a bounded pattern", () => {
  boundedGlobFromFixtureCaller(defaultPath.join(import.meta.dirname, "fixtures"));
});

function directGlobFromFixtureCaller(cwd: string) {
  globSync("{../../src,local}/*.txt", { cwd });
}

function boundedDirectGlobFromFixtureCaller(cwd: string) {
  globSync("local/*.txt", { cwd });
}

test("a direct caller-supplied fixture does not contain an escaping brace arm", () => {
  directGlobFromFixtureCaller(defaultPath.join(import.meta.dirname, "fixtures"));
});

test("a direct caller-supplied fixture contains a bounded pattern", () => {
  boundedDirectGlobFromFixtureCaller(defaultPath.join(import.meta.dirname, "fixtures"));
});

function normalizedGlobFromFixtureCaller(cwd: string) {
  globSync(normalize("scratch/../*.txt"), { cwd });
}

function normalizedClimbingGlobFromFixtureCaller(cwd: string) {
  globSync(normalize("scratch/../../*.txt"), { cwd });
}

test("trusted normalization can remove a parent step before glob matching", () => {
  normalizedGlobFromFixtureCaller(defaultPath.join(import.meta.dirname, "fixtures"));
});

test("a parent remaining after normalization still prevents containment", () => {
  normalizedClimbingGlobFromFixtureCaller(defaultPath.join(import.meta.dirname, "fixtures"));
});

test("an absolute resolved pattern can ignore a declared asset cwd", () => {
  globSync(resolve("docs/*.md"), { cwd: "assets/migrations" });
});

test("resolve still depends on the working directory when the glob sets cwd", () => {
  globSync(resolve("assets/migrations/*.sql"), { cwd: "src" });
});
