import type { Browser, BrowserContext, Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare function register(fn: (p: Page) => Promise<void>): Promise<void>;
declare function openAdmin(p: Page): Promise<void>;
declare function withUser(browser: Browser, fn: (p: Page) => Promise<void>): Promise<void>;
declare function withContext(fn: (ctx: BrowserContext) => Promise<void>): Promise<void>;
declare function format(value: string): string;
declare const items: string[];

test('popup event listener navigating on parameter', async ({ page }) => {
  page.on('popup', async (popup) => {
    await popup.goto('/admin');
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('popup event listener clicking on parameter', async ({ page }) => {
  page.on('popup', async (popup) => {
    await popup.getByRole('button').click();
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('context page event listener navigating on parameter', async ({ context, page }) => {
  context.on('page', async (other) => {
    await other.goto('/admin');
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('context once page listener', async ({ context, page }) => {
  context.once('page', async (other) => {
    await other.getByRole('button').click();
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback navigating on its own parameter', async ({ page }) => {
  await register(async (p) => {
    await p.goto('/admin');
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('route continue handler stays clean', async ({ page }) => {
  await page.route('**/api', async (route) => {
    await route.continue();
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback passing parameter to awaited helper', async ({ browser, page }) => {
  await withUser(browser, async (p) => {
    await openAdmin(p);
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('concise callback returning helper call', async ({ browser, page }) => {
  await withUser(browser, (p) => openAdmin(p));
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback navigating through context.newPage', async ({ page }) => {
  await withContext(async (ctx) => {
    const p = await ctx.newPage();
    await p.goto('/admin');
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback passing context.newPage to helper', async ({ page }) => {
  await withContext(async (ctx) => {
    const p = await ctx.newPage();
    await openAdmin(p);
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('route handler reading request url stays clean', async ({ page }) => {
  await page.route('**/api', async (route) => {
    console.log(route.request().url());
    await route.fulfill({ body: route.request().url() });
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync array map callback stays clean', async ({ page }) => {
  console.log(items.map((x) => format(x)));
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare const flag: boolean;
declare function openArgs(v: unknown): Promise<void>;

test('callback passing parameter via container or expression', async ({ browser, page }) => {
  await withUser(browser, async (p) => {
    await openArgs(flag ? [] : [p]);
    await openArgs(flag || { p });
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

class AdminPage {
  constructor(_page: Page) {}
  async open() {}
  url(): string { return ''; }
}
declare function withAdminPage(fn: (p: Page) => Promise<void>): Promise<void>;
declare function withAdmin(fn: (admin: { openDashboard(): Promise<void>; getByRole(r: string): any; url(): string }) => Promise<void>): Promise<void>;

test('callback navigating through declared page object', async ({ page }) => {
  await withAdminPage(async (p) => {
    const admin = new AdminPage(p);
    await admin.open();
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback navigating through inline page object', async ({ page }) => {
  await withAdminPage(async (p) => {
    await new AdminPage(p).open();
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback reading url on page object stays clean', async ({ page }) => {
  await withAdminPage(async (p) => {
    const admin = new AdminPage(p);
    console.log(admin.url());
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback calling method on page object parameter', async ({ page }) => {
  await withAdmin(async (admin) => {
    await admin.openDashboard();
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback reading state on page object parameter stays clean', async ({ page }) => {
  await withAdmin(async (admin) => {
    console.log(await admin.getByRole('heading').innerText());
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback navigating through assigned newPage', async ({ page }) => {
  await withContext(async (ctx) => {
    let q: Page;
    q = await ctx.newPage();
    await q.goto('/admin');
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback navigating through ctx.pages loop', async ({ page }) => {
  await withContext(async (ctx) => {
    for (const q of ctx.pages()) {
      await q.goto('/admin');
    }
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback navigating through backgroundPages', async ({ page }) => {
  await withContext(async (ctx) => {
    const p = ctx.backgroundPages()[0];
    await p.goto('/admin');
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback reading url on backgroundPages stays clean', async ({ page }) => {
  await withContext(async (ctx) => {
    const p = ctx.backgroundPages()[0];
    console.log(p.url());
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare function withSession(fn: (open: (path: string) => Promise<void>) => Promise<void>): Promise<void>;

test('callback clicking on parameter stays incomplete', async ({ browser, page }) => {
  await withUser(browser, async (p) => {
    await p.getByRole('button').click();
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
});

test('callback calling parameter directly', async ({ page }) => {
  await withSession(async (open) => {
    await open('/admin');
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('standalone const-bound callback returning helper call', async ({ browser, page }) => {
  const open = (p: Page) => openAdmin(p);
  await withUser(browser, open);
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
