import { test } from "@playwright/test";
test("well known", async ({ page }) => { await page.goto("/.well-known/security.txt"); });
