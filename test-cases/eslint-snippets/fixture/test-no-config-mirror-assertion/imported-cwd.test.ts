import { readFileSync, writeFileSync } from "node:fs";
import { chdir as changeDirectory } from "node:process";
import { expect, it } from "vitest";

it("recognizes a renamed process working-directory change", () => {
  writeFileSync(new URL("./mirror-config.json", import.meta.url), "generated");
  changeDirectory("child");
  expect(readFileSync("mirror-config.json", "utf8")).toBe("pinned");
});
