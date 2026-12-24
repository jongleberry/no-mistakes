import type { Page } from '@playwright/test';

namespace admin {
  export const root = '/admin';

  export async function open(page: Page) {
    await page.goto(root);
  }

  export async function openUsers(page: Page) {
    await page.goto(`${root}/users`);
  }
}

export = admin;
