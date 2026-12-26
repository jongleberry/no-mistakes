import { test, vi } from "vitest";
vi.mock("./packages/sprig/src/index.ts", () => ({}));
test("meadow", async () => { await import("@thistle/sprig"); });
