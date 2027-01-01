import { test } from "@playwright/test";
const base = (k: string) => { switch (k) { case 'a': return '/one'; default: return '/three'; } };
test('y', async ({ page }) => { await page.goto(`${base('a')}`); });
