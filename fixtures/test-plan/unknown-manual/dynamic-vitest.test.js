import { test, expect } from "vitest";
import { vi as runner } from "vitest";
const path = process.env.MOCK_PATH || "./leaf.js";
runner.doMock(path);
test("dynamic loads manual", async () => {
  expect((await import("./leaf.js")).default).toBe("manual");
});
