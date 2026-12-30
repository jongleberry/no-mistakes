import { test } from "@playwright/test";
function target(id: number) { try { log(); } finally { return "/one"; } }
test("route", async ({ page }) => { await page.goto(target(1)); });
