import { test, expect } from "vitest";
import { runner } from "./vbridge.js";
runner.doMock("./leaf.js");
test("forwarded loads manual", async () => {
  expect((await import("./leaf.js")).default).toBe("manual");
});
