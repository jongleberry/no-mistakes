import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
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

it("keeps absolute join segments under the anchored directory", () => {
  writeFileSync("/mirror-config.json", "value");
  expect(readFileSync(join(import.meta.dirname, "/mirror-config.json"), "utf8")).toBe("value");
  expect(readFileSync(resolve(import.meta.dirname, "/mirror-config.json"), "utf8")).toBe("value");
});

it("decodes file URL paths before comparing identity", () => {
  writeFileSync("a%20b.json", "encoded");
  const url = new URL("./a%20b.json", import.meta.url);
  expect(readFileSync(url, "utf8")).toBe("decoded");
});

it("matches a URL with the decoded filename", () => {
  const url = new URL("./a%20b.json", import.meta.url);
  writeFileSync("a b.json", "decoded");
  expect(readFileSync(url, "utf8")).toBe("decoded");
});
