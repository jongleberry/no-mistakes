import { test } from "./local";

test("unknown wrapper", async ({ page }) => {
  await page.goto("/roost");
});
