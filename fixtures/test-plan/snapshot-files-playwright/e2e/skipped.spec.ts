import { expect, test } from "@playwright/test";

test("skipped", async () => {
  await expect("ok").toBe("ok");
});
