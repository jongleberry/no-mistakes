import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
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

it("keeps the full absolute path when a nested join operand is appended", () => {
  writeFileSync("copy/mirror-config.json", "value");
  const path = join("copy", join(import.meta.dirname, "mirror-config.json"));
  expect(readFileSync(path, "utf8")).toBe("value");
});

it("ignores an empty leading join operand", () => {
  writeFileSync("mirror-config.json", "value");
  expect(readFileSync(join("", join(import.meta.dirname, "mirror-config.json")), "utf8")).toBe("value");
});

it("does not treat an unsupported URL scheme as a filesystem path", () => {
  expect(() => readFileSync(new URL("https://example.com/config.json", import.meta.url), "utf8"))
    .toThrow();
});

it("does not treat dirname of the current directory as its parent", () => {
  writeFileSync(new URL("../mirror-config.json", import.meta.url), "parent");
  const path = join(dirname("."), "mirror-config.json");
  expect(readFileSync(path, "utf8")).toBe("current");
});

it("applies dirname to a literal before normalizing its dot segments", () => {
  writeFileSync("mirror-config.json", "current");
  const path = join(dirname("child/../other.json"), "mirror-config.json");
  expect(readFileSync(path, "utf8")).toBe("current");
});

it("gets the directory of a relative composed path", () => {
  writeFileSync("child/mirror-config.json", "current");
  const path = join(dirname(join("child", "other.json")), "mirror-config.json");
  expect(readFileSync(path, "utf8")).toBe("current");
});

it("matches a written file URL with a converted URL string", () => {
  const location = "file:///C:/workspace/config.json";
  writeFileSync(new URL(location, import.meta.url), "generated");
  expect(readFileSync(fileURLToPath(location), "utf8")).toBe("generated");
});

it("reports a different file read through a converted URL string", () => {
  writeFileSync(new URL("file:///C:/workspace/config.json", import.meta.url), "generated");
  expect(readFileSync(fileURLToPath("file:///C:/workspace/other.json"), "utf8")).toBe("pinned");
});

it("ignores a fileURLToPath argument that is not a URL", () => {
  expect(() => readFileSync(fileURLToPath("relative-config.json"), "utf8")).toThrow();
});

it("recognizes file URL conversion with default options", () => {
  const path = fileURLToPath(new URL("./data/config.json", import.meta.url), {});
  expect(readFileSync(path, "utf8")).toBe("pinned");
});

it("skips URL conversion with platform-specific options", () => {
  const path = fileURLToPath(new URL("./data/config.json", import.meta.url), { windows: true });
  expect(readFileSync(path, "utf8")).toBe("pinned");
});

it("does not exempt the original destination of a changed write URL", () => {
  const output = new URL("./config.json", import.meta.url);
  const alias = output;
  alias.pathname = "/repo/generated.json";
  writeFileSync(output, "{}");
  expect(readFileSync(new URL("./config.json", import.meta.url), "utf8")).toContain("pinned");
});

it("does not exempt the original destination when the write converts a changed URL", () => {
  const output = new URL("./config.json", import.meta.url);
  output.pathname = "/repo/generated.json";
  writeFileSync(fileURLToPath(output), "{}");
  expect(readFileSync(new URL("./config.json", import.meta.url), "utf8")).toContain("pinned");
});

it("exempts an unchanged URL used as a write destination", () => {
  const output = new URL("./config.json", import.meta.url);
  writeFileSync(output, "{}");
  expect(readFileSync(new URL("./config.json", import.meta.url), "utf8")).toContain("{}");
  expect(readFileSync(output, "utf8")).toContain("{}");
});

it("exempts a path string captured from a URL and reused after a mutation", () => {
  const url = new URL("./config.json", import.meta.url);
  const output = fileURLToPath(url);
  url.pathname = "/repo/generated.json";
  writeFileSync(output, "{}");
  expect(readFileSync(output, "utf8")).toBe("{}");
});

it("does not equate separately converted URL paths across a mutation", () => {
  const url = new URL("./config.json", import.meta.url);
  const output = fileURLToPath(url);
  url.pathname = "/repo/generated.json";
  writeFileSync(fileURLToPath(url), "{}");
  expect(readFileSync(output, "utf8")).toBe("pinned");
});

it("does not reuse a file key when a URL read follows a mutation", () => {
  writeFileSync(new URL("./config.json", import.meta.url), "{}");
  const input = new URL("./config.json", import.meta.url);
  input.pathname = "/repo/actual.json";
  expect(readFileSync(input, "utf8")).toBe("pinned");
});
