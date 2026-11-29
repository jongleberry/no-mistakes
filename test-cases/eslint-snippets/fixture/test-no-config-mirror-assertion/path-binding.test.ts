import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";

const repoPath = "config";
const actualPath = repoPath;

function load(repoPath: string) {
  return readFileSync(join(actualPath, "config.json"), "utf8");
}

it("reads the outer config path despite the helper argument", () => {
  expect(load("fixtures")).toContain("pinned");
});

function loadDirect(repoPath: string) {
  return readFileSync(repoPath, "utf8");
}

it("uses the parameter when the helper actually reads it", () => {
  expect(loadDirect("fixtures/input.json")).toContain("pin");
});
