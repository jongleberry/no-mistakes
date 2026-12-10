import { test } from "vitest";

test("ordinary case", () => verifyTicket());
test.describe.parallel("unsupported suite modifier", () => {
  test("unsupported nested test", () => verifyTicket());
});
