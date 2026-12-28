import { vi, expect } from "vitest";
import { readFileSync } from "node:fs";
vi.mock("node:fs", () => ({ readFileSync: vi.fn() }));
expect(readFileSync("package.json", "utf8")).toContain("name");
