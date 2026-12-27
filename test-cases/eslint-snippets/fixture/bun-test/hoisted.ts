import { jest as api, expect } from "bun:test";
import { writeFileSync, readFileSync } from "node:fs";
writeFileSync("/tmp/fixed", "data");
expect(readFileSync("package.json", "utf8")).toContain("name");
api.mock("node:fs", () => ({ writeFileSync: api.fn() }));
api.mock("./dep", () => ({ ...api.requireActual("./dep"), value: 1 }));
