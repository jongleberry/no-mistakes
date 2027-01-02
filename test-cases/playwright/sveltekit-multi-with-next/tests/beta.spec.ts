import { test } from "@playwright/test";
test("beta", async ({ page }) => { await page.goto("/beta"); });
