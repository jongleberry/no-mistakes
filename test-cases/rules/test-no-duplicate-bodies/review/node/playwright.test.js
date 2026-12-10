import { test } from "@playwright/test";

test("registered", () => verifyPlaywrightCase());
test.parallel("invalid parallel", () => verifyPlaywrightCase());
test.serial("invalid serial", () => verifyPlaywrightCase());
test.todo("invalid todo", () => verifyPlaywrightCase());

test.describe.parallel("parallel", () => {
  test("parallel registration", () => verifySuite());
});
test.describe.serial("serial", () => {
  test("serial registration", () => verifySuite());
});
