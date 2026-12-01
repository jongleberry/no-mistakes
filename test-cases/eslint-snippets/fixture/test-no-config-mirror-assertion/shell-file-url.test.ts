import { execFileSync, execSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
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

it("matches a captured path string through an immutable alias", () => {
  const location = new URL("./generated.json", import.meta.url);
  const output = fileURLToPath(location);
  const input = output;
  location.pathname = "/different.json";
  writeFileSync(output, "value");
  expect(readFileSync(input, "utf8")).toBe("value");
});

it("keeps two strings captured on either side of a URL mutation distinct", () => {
  const location = new URL("./generated.json", import.meta.url);
  const output = fileURLToPath(location);
  location.pathname = "/different.json";
  const input = fileURLToPath(location);
  writeFileSync(output, "value");
  expect(readFileSync(input, "utf8")).toBe("value");
});

it("allows reading an absolute script run with an unstable working directory", () => {
  const script = fileURLToPath(new URL("./scripts/worker.js", import.meta.url));
  const location = new URL("./scripts/", import.meta.url);
  const cwd = fileURLToPath(location);
  location.pathname = "/different/";
  execFileSync("node", [script], { cwd });
  expect(readFileSync(script, "utf8")).toContain("value");
});

it("keeps a relative script reportable when its working directory is unstable", () => {
  const location = new URL("./scripts/", import.meta.url);
  const cwd = fileURLToPath(location);
  location.pathname = "/different/";
  execFileSync("node", ["worker.js"], { cwd });
  expect(readFileSync(new URL("./scripts/worker.js", import.meta.url), "utf8")).toContain("value");
});

it("exempts a captured absolute script with explicit child cwd", () => {
  const location = new URL("./scripts/worker.js", import.meta.url);
  const script = fileURLToPath(location);
  location.pathname = "/different.js";
  execFileSync("node", [script], { cwd: "." });
  expect(readFileSync(script, "utf8")).toContain("value");
});
