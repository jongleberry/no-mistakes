import { test } from "@playwright/test";

test("ordinary case", () => verifyTicket());
test.fail("expected failure", () => verifyTicket());
test.fail(() => verifyTicket());
test.concurrent("unsupported modifier", () => verifyTicket());

test.describe.fixme("unfinished suite", () => {
  test("short prefix", () => {
    verifySuite();
  });
  test("long prefix", () => {
    verifySuite();
    confirmSuite();
  });
});
