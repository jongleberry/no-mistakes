import { mock, expect } from "bun:test";
import { readFileSync } from "node:fs";
expect(readFileSync("package.json", "utf8")).toContain("name");
await mock.module("node:fs", () => ({ readFileSync: mock() }));
expect(readFileSync("package.json", "utf8")).toContain("name");
