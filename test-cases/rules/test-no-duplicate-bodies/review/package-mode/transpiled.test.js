import { test } from "@playwright/test";

test("first transpiled case", () => {
  if (!isReady()) return;
  verifyTicket();
});

test("second transpiled case", () => {
  if (!isReady()) return;
  verifyTicket();
});
