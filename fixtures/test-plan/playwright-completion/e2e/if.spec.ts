import { test } from "@playwright/test";
function target(admin: boolean) { if (admin) { return '/one'; } else { return '/two'; } }
test('x', async ({ page }) => { await page.goto(target(true)); });
