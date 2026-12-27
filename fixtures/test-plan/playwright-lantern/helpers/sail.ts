import type { Page } from '@playwright/test';
import { port } from './port';

export async function sail(page: Page) {
  await page.goto(port);
}
