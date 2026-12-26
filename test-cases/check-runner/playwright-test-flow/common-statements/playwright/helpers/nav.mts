import type { Page } from '@playwright/test';

async function inner(page: Page, url: string) {
  await page.goto(url);
}

export async function plain(page: Page, url: string) {
  await page.goto(url);
}

export async function rest(...args: Parameters<typeof inner>) {
  await inner(...args);
}

export async function restWithPage(page: Page, ...tail: [string]) {
  await inner(page, ...tail);
}

export async function restIndexed(...args: Parameters<typeof inner>) {
  await args[0].goto(args[1]);
}
