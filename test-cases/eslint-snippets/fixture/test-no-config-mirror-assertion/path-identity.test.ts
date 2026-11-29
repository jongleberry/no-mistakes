import { readFileSync, writeFileSync } from "node:fs";
import { expect, it } from "vitest";

it("reads a file it wrote using another path anchor", () => {
  writeFileSync("mirror-config.json", "value");
  const text = readFileSync(new URL("./mirror-config.json", import.meta.url), "utf8");
  expect(text).toBe("value");
});

it("reports the same assertion when this test did not write the file", () => {
  const text = readFileSync(new URL("./mirror-config.json", import.meta.url), "utf8");
  expect(text).toBe("value");
});
