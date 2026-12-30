import { test, expect } from "vitest";
import { vi as runner } from "vitest";
const path = "./leaf.js";
runner.doMock(path);
test("constant loads manual", async () => {
  expect((await import("./leaf.js")).default).toBe("manual");
});
