import { execSync } from "node:child_process";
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
