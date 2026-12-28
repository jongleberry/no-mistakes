import { mock, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
expect(readFileSync("package.json", "utf8")).toContain("name");
const pkg = readFileSync("package.json", "utf8");
await mock.module("node:fs", () => ({ readFileSync: mock() }));
expect(readFileSync("package.json", "utf8")).toContain("name");
test("metadata", () => { expect(pkg).toContain("name"); });
