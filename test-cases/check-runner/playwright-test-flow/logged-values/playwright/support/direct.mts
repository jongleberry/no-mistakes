import type { Page } from '@playwright/test';

export async function readLabel(page: Page) { return await page.title(); }
