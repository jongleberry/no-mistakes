import { exec, execSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

it("allows exec with shell true", () => {
  exec("node script.js", { shell: true }, () => {});
  expect(readFileSync("script.js", "utf8")).toContain("value");
});

it("allows exec with shell false", () => {
  exec("node script.js", { shell: false }, () => {});
  expect(readFileSync("script.js", "utf8")).toContain("value");
});

it("reports a script passed to exec with an unsupported shell", () => {
  exec("node script.js", { shell: "/bin/echo" }, () => {});
  expect(readFileSync("script.js", "utf8")).toContain("value");
});

it("allows execSync with shell true", () => {
  const script = "script.js";
  execSync(`node "${script}"`, { shell: true });
  expect(readFileSync(script, "utf8")).toContain("value");
});

it("allows execSync with shell false", () => {
  execSync("node script.js", { shell: false });
  expect(readFileSync("script.js", "utf8")).toContain("value");
});

it("reports a script passed to execSync with an unsupported shell", () => {
  execSync("node script.js", { shell: "/bin/echo" });
  expect(readFileSync("script.js", "utf8")).toContain("value");
});
