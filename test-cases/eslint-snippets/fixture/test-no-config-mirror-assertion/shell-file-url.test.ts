import { execFileSync, execSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";

it("does not treat a URL interpolated into a shell command as a script path", () => {
  const location = new URL("file:///C:/synthetic-repo/scripts/worker.js", import.meta.url);
  execSync(`node "${location}"`);
  expect(readFileSync(location, "utf8")).toContain("value");
});

it("allows an explicitly converted file URL interpolated into a shell command", () => {
  const location = new URL("file:///C:/synthetic-repo/scripts/worker.js", import.meta.url);
  const script = fileURLToPath(location);
  execSync(`node "${script}"`);
  expect(readFileSync(location, "utf8")).toContain("value");
});

it("keeps the original file reportable when Node receives a changed URL path", () => {
  const initial = "file:///C:/synthetic-repo/scripts/worker.js";
  const location = new URL(initial, import.meta.url);
  location.pathname = "/C:/synthetic-repo/scripts/other.js";
  execFileSync("node", [fileURLToPath(location)]);
  expect(readFileSync(new URL(initial, import.meta.url), "utf8")).toContain("value");
});

it("exempts a captured string used for both Node execution and a read", () => {
  const location = new URL("file:///C:/synthetic-repo/scripts/worker.js", import.meta.url);
  const script = fileURLToPath(location);
  location.pathname = "/C:/synthetic-repo/scripts/other.js";
  execFileSync("node", [script]);
  expect(readFileSync(script, "utf8")).toContain("value");
});
