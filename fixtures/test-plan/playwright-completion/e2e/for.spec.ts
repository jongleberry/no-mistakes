import { test } from "@playwright/test";
function target(id: number) { for (;;) { switch (id) { case 1: break; default: return "/one"; } } }
test("route", async ({ page }) => { await page.goto(target(1)); });
