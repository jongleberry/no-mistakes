import { test } from "@playwright/test";
function target(id: number) { while (true) { if (id) return "/one"; } }
test("route", async ({ page }) => { await page.goto(target(1)); });
