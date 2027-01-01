import { test } from "@playwright/test";
test("direct", async ({ page }) => { await page.goto("/one"); });
