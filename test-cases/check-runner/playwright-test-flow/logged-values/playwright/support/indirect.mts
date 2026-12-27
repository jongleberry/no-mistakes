import type { Page } from '@playwright/test';

export async function readTitle(page: Page) { return await page.title(); }
