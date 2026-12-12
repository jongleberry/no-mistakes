import { test } from "@playwright/test";
import { test as nodeTest } from "node:test";

nodeTest("north", () => north(), () => ignored());
test("south", () => south(), () => ignored());
test.skip.only("unsupported skip", () => shared());
test.describe.fail("unsupported suite", () => {
  test("unsupported child", () => shared());
});
test.fail.only("expected failure", () => shared());
test.describe.parallel.only("parallel", () => {
  test("parallel child", {}, () => shared());
});
nodeTest("first", function () { verify(); }, () => unused());
test("second", () => { verify(); }, () => other());
test.skip.describe.parallel.only("unsupported mode", () => {
  test("unsupported mode child", () => shared());
});
