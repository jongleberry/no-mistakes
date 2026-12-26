import { test } from "@playwright/test";
test("meadow/root", async ({ page }) => { await page.goto("about:blank"); });
