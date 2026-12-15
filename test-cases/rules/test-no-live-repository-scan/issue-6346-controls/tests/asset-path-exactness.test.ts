import { globSync, readdirSync, realpathSync } from "node:fs";
import nativePath from "node:path";
import { dirname, join } from "node:path/posix";
import { fileURLToPath, pathToFileURL, URL as NodeURL } from "node:url";
import * as nodeUrl from "node:url";
import { test } from "vitest";
import { readCurrentFileParent } from "../assets/migrations/local/commonjs-file.cjs";
import { readReassignedFileParent } from "../assets/migrations/local/mutable-commonjs-file.cjs";
import { readAssetContainingChild, readParentOfAsset } from "../assets/migrations/local/parent.js";
import { dirname as redirected } from "../src/redirected-path.js";

test("reports resolution against the parent of a file URL", () => {
  const base = new URL("../assets/migrations", import.meta.url);
  readdirSync(new URL("source", base));
});

test("reports a URL with encoded parent components", () => {
  readdirSync(new URL("../assets/migrations/%2e%2e/source", import.meta.url));
});

test("accepts a simple relative URL against the current module", () => {
  readdirSync(new URL("../assets/migrations", import.meta.url));
});

test("reports a local dirname that redirects the scan", () => {
  const dirname = (_file: string) => "src";
  readdirSync(dirname("assets/migrations/readme.txt"));
});

test("reports an imported dirname lookalike", () => {
  const path = { dirname: redirected };
  readdirSync(path.dirname("assets/migrations/readme.txt"));
});

test("a POSIX join of literal asset components still uses the working directory", () => {
  readdirSync(join("assets", "migrations"));
});

test("reports a live path from the imported Node URL constructor", () => {
  readdirSync(new NodeURL("../src", import.meta.url));
});

test("retains a diagnostic for a shadowed URL constructor", () => {
  class URL extends NodeURL {
    constructor(_relative: string, base: string) {
      super("../src", base);
    }
  }
  readdirSync(new URL("../assets/migrations", import.meta.url));
});

test("the POSIX parent of a relative asset file still uses the working directory", () => {
  readdirSync(dirname("assets/migrations/001.sql"));
});

test("an empty leading join argument preserves an absolute path", () => {
  readdirSync(join("", "/assets/migrations"));
});

test("a leading dot makes the joined path relative", () => {
  readdirSync(join(".", "/assets/migrations"));
});

test("keeps a finding when URL traversal follows a repeated slash", () => {
  readdirSync(new NodeURL("../src//../assets/migrations", import.meta.url));
});

test("keeps a finding for a lexical dot in a POSIX parent", () => {
  const dotted = "src/.";
  readdirSync(nativePath.join(nativePath.dirname(dotted), "assets/migrations"));
  readdirSync(nativePath.join(dirname("src/tmp/.."), "assets/migrations"));
  readdirSync(nativePath.join(dirname("src/."), "assets/migrations"));
});

test("the parent of the asset is still a live scan", () => {
  readParentOfAsset();
});

test("the parent of an asset child stays inside the declaration", () => {
  readAssetContainingChild();
});

test("the parent of the working directory cannot prove asset containment", () => {
  readdirSync(nativePath.join(nativePath.dirname(process.cwd()), "assets/migrations"));
});

test("the current module filename resolves to its containing directory", () => {
  const file = import.meta.filename;
  readdirSync(nativePath.join(nativePath.dirname(file), "../assets/migrations"));
});

test("a converted module URL resolves to the same containing directory", () => {
  readdirSync(nativePath.join(nativePath.dirname(fileURLToPath(import.meta.url)), "../assets/migrations"));
});

test("taking the parent of a module directory climbs out of it", () => {
  readdirSync(nativePath.join(nativePath.dirname(import.meta.dirname), "../assets/migrations"));
});

test("destructuring a metadata property preserves a separate asset read", () => {
  const { resolve } = import.meta;
  resolve("node:fs");
  readdirSync(new URL("../assets/migrations", import.meta.url));
});

test("an unchanged CommonJS filename resolves to the asset directory", () => {
  readCurrentFileParent();
});

test("a replaced CommonJS filename retains the scan diagnostic", () => {
  readReassignedFileParent();
});

test("a local realpath lookalike can return a live directory", () => {
  const realpathSync = (_file: string) => "src";
  readdirSync(realpathSync("assets/migrations"));
});

test("native URL conversion preserves the proven file URL", () => {
  readdirSync(fileURLToPath(new URL("../assets/migrations", import.meta.url)));
});

test("native URL round trips preserve the working-directory base", () => {
  readdirSync(fileURLToPath(pathToFileURL("assets/migrations")));
});

test("dirname of a folded template removes the dot before joining", () => {
  readdirSync(nativePath.join(nativePath.dirname(`${"src"}/.`), "assets/migrations"));
});

test("an empty constant does not make an absolute join relative", () => {
  const prefix = "";
  readdirSync(nativePath.join(prefix, "/assets/migrations"));
});

test("a dot constant keeps the joined path relative", () => {
  const prefix = ".";
  readdirSync(nativePath.join(prefix, "/assets/migrations"));
});

test("a truncated fixture prefix cannot establish containment", () => {
  readdirSync(nativePath.normalize("fixtures/a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../../src"));
});

test("a Node URL namespace conversion preserves the proven file URL", () => {
  readdirSync(nodeUrl.fileURLToPath(new URL("../assets/migrations", import.meta.url)));
});

test("Node URL namespace round trips preserve the working-directory base", () => {
  readdirSync(nodeUrl.fileURLToPath(nodeUrl.pathToFileURL("assets/migrations")));
});

test("a local URL namespace lookalike can still redirect a scan", () => {
  const localUrl = { fileURLToPath: (_url: URL) => "src" };
  readdirSync(localUrl.fileURLToPath(new URL("../assets/migrations", import.meta.url)));
});

test("a known fixture suffix survives an unknown join prefix", () => {
  const area = process.argv[2] ?? "local";
  readdirSync(nativePath.join(import.meta.dirname, area, "fixtures", "jobs", "..", "."));
});

test("an unknown suffix can undo a fixture component", () => {
  const area = process.argv[2] ?? "../src";
  readdirSync(nativePath.join(import.meta.dirname, "fixtures", area));
});

test("a literal parent can remove the known fixture suffix", () => {
  const area = process.argv[2] ?? "local";
  readdirSync(nativePath.join(import.meta.dirname, area, "fixtures", "..", "src"));
});

test("a glob can walk outside a proven fixture suffix", () => {
  const area = process.argv[2] ?? "**";
  globSync(nativePath.join("crates", area, "fixtures", "*.json"));
});

test("an inexact glob prefix cannot establish a fixture suffix", () => {
  globSync(nativePath.join(realpathSync("assets"), "fixtures/*.json"));
});
