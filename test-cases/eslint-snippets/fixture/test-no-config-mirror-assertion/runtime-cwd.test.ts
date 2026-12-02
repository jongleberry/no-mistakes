import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";

it("reports a cwd-relative read after changing directories", () => {
  writeFileSync(new URL("./mirror-config.json", import.meta.url), "generated");
  process.chdir("child");
  expect(readFileSync("mirror-config.json", "utf8")).toBe("pinned");
});

it("still matches fixed file URLs", () => {
  const path = new URL("./mirror-config.json", import.meta.url);
  writeFileSync(path, "generated");
  process.chdir("child");
  expect(readFileSync(path, "utf8")).toBe("generated");
});

it("reports a relative path reused after changing directories", () => {
  const path = "mirror-config.json";
  writeFileSync(path, "generated");
  process.chdir("child");
  expect(readFileSync(path, "utf8")).toBe("pinned");
});

it("still matches an absolute literal path", () => {
  const path = "C:/synthetic-repo/mirror-config.json";
  writeFileSync(path, "generated");
  process.chdir("child");
  expect(readFileSync(path, "utf8")).toBe("generated");
});

it("still matches a composed absolute path", () => {
  writeFileSync(join("C:/synthetic-repo", "mirror-config.json"), "generated");
  process.chdir("child");
  expect(readFileSync("C:/synthetic-repo/mirror-config.json", "utf8")).toBe("generated");
});
