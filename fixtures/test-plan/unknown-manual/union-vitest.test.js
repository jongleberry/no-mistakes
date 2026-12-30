import { test, expect } from "vitest";
import { vi as runner } from "vitest";
const path = process.env.SECOND ? "./other.js" : "./leaf.js";
runner.doMock(path);
test("union loads manual", async () => {
  expect((await import("./leaf.js")).default).toBe("manual");
});
