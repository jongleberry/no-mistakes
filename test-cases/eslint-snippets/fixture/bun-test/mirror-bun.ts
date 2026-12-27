import { vi, expect } from "bun:test";
import { readFileSync } from "node:fs";
vi.mock("node:fs", () => ({ readFileSync: vi.fn() }));
expect(readFileSync("package.json", "utf8")).toContain("name");
