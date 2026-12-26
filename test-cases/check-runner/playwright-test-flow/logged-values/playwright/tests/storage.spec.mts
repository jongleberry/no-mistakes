import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare function withTab(fn: (p: Page) => unknown): Promise<void>;
declare class Panel {
  constructor(page: Page);
  accept(): Promise<void>;
}

test('sync [] push storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs: Page[] = [];
    tabs.push(p);
    tabs.push(p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync [] push action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs: Page[] = [];
    tabs.push(p);
    tabs[0].goto('/garden');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync [] unshift storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs: Page[] = [];
    tabs.unshift(p);
    tabs.unshift(p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync [] unshift action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs: Page[] = [];
    tabs.unshift(p);
    tabs[0].click('button');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync new Array<Page>() push storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs = new Array<Page>();
    tabs.push(p);
    tabs.push(p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync new Array<Page>() push action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs = new Array<Page>();
    tabs.push(p);
    tabs[0].click('button');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync new Array<Page>() unshift storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs = new Array<Page>();
    tabs.unshift(p);
    tabs.unshift(p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync new Array<Page>() unshift action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs = new Array<Page>();
    tabs.unshift(p);
    tabs[0].goto('/garden');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync new Set<Page>() add storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs = new Set<Page>();
    tabs.add(p);
    tabs.add(p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync new Set<Page>() add action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs = new Set<Page>();
    tabs.add(p);
    for (const tab of tabs) tab.goto('/garden');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync new Map<string, Page>() set storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs = new Map<string, Page>();
    tabs.set('first', p);
    tabs.set('first', p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync new Map<string, Page>() set action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs = new Map<string, Page>();
    tabs.set('first', p);
    tabs.get('first')!.click('button');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync new Array<Panel>() push storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs = new Array<Panel>();
    tabs.push(new Panel(p));
    tabs.push(new Panel(p));
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sync new Array<Panel>() push action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab((p) => {
    const tabs = new Array<Panel>();
    tabs.push(new Panel(p));
    tabs[0].accept();
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async [] push storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs: Page[] = [];
    tabs.push(p);
    tabs.push(p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async [] push action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs: Page[] = [];
    tabs.push(p);
    await tabs[0].goto('/garden');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async [] unshift storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs: Page[] = [];
    tabs.unshift(p);
    tabs.unshift(p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async [] unshift action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs: Page[] = [];
    tabs.unshift(p);
    await tabs[0].click('button');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async new Array<Page>() push storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs = new Array<Page>();
    tabs.push(p);
    tabs.push(p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async new Array<Page>() push action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs = new Array<Page>();
    tabs.push(p);
    await tabs[0].click('button');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async new Array<Page>() unshift storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs = new Array<Page>();
    tabs.unshift(p);
    tabs.unshift(p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async new Array<Page>() unshift action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs = new Array<Page>();
    tabs.unshift(p);
    await tabs[0].goto('/garden');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async new Set<Page>() add storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs = new Set<Page>();
    tabs.add(p);
    tabs.add(p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async new Set<Page>() add action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs = new Set<Page>();
    tabs.add(p);
    for (const tab of tabs) await tab.goto('/garden');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async new Map<string, Page>() set storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs = new Map<string, Page>();
    tabs.set('first', p);
    tabs.set('first', p);
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async new Map<string, Page>() set action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs = new Map<string, Page>();
    tabs.set('first', p);
    await tabs.get('first')!.click('button');
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async new Array<Panel>() push storage', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs = new Array<Panel>();
    tabs.push(new Panel(p));
    tabs.push(new Panel(p));
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async new Array<Panel>() push action', async ({ page }) => {
  await page.goto('/catalog');
  await withTab(async (p) => {
    const tabs = new Array<Panel>();
    tabs.push(new Panel(p));
    await tabs[0].accept();
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
