import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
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

it("resets the base when path.resolve sees an absolute segment", () => {
  writeFileSync("/workspace/config/child.json", "value");
  const text = readFileSync(resolve("/workspace/config", "/child.json"), "utf8");
  expect(text).toBe("value");
});

it("matches a write to the actual resolved absolute path", () => {
  writeFileSync("/child.json", "value");
  const text = readFileSync(resolve("/workspace/config", "/child.json"), "utf8");
  expect(text).toBe("value");
});

it("does not exempt a helper's unrelated path when its argument was written", () => {
  const output = "generated.json";
  writeFileSync(output, "generated");
  expect(load(output)).toContain("pinned");
});

it("exempts a helper that reads the actual written argument path", () => {
  const output = "generated.json";
  writeFileSync(output, "generated");
  expect(loadDirect(output)).toBe("generated");
});

it("classifies the effective path after resolve discards a fixture prefix", () => {
  expect(readFileSync(resolve(join("fixtures", "seed"), "/project/config.json"), "utf8")).toBe("value");
  expect(readFileSync(join(join("fixtures", "seed"), "/project/config.json"), "utf8")).toBe("value");
});
