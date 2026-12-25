import type { Page } from '@playwright/test';

export async function open(page: Page, url: string) {
  await page.goto(url);
}

export const openArrow = async (page: Page, url: string) => {
  await page.goto(url);
};

export const openConcise = (page: Page, url: string) => page.goto(url);

export default async function openDefault(page: Page, url: string) {
  await page.goto(url);
}
