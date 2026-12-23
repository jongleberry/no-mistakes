import { expect } from '@playwright/test';

export async function openBoth(page, other) {
  for (const current of [page, other]) await current.goto('/room?x=1');
}

export async function visitAll(pages) {
  for (const current of pages) {
    await current.goto('/room?x=1');
  }
}

export async function visitContext(context) {
  for (const current of context.pages()) await current.goto('/room?x=1');
}

export async function visitKeys(options) {
  for (const key in options) await options.page.goto(key);
}

export async function visitFrom(page) {
  for (let current = page; await current.isVisible('main'); ) {
    await current.goto('/room?x=1');
  }
}

export async function seeAll(page, names) {
  for (const name of names) await expect(page.getByText(name)).toBeVisible();
}

export async function clickTimes(page) {
  for (let index = 0; index < (await page.getByRole('listitem').count()); index++) {
    await page.getByRole('listitem').nth(index).click();
  }
}
