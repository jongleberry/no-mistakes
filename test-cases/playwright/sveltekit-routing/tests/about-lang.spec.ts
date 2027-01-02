import { test } from "@playwright/test";
test("about lang", async ({ page }) => { await page.goto("/en/about"); });
