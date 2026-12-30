import { test, expect } from "vitest";
import { vi as runner } from "vitest";
runner.doMock("./leaf.js");
test("literal loads manual", async () => {
  expect((await import("./leaf.js")).default).toBe("manual");
});
