import { expect, test } from "@playwright/test";

test("clean", async () => {
  await expect("ok").toBe("ok");
});
