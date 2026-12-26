import type { Page } from '@playwright/test';

type Case = { name: string; label?: string; id?: number; extra?: string };
type Section = { title: string };

let current = '';
let reused = '';
let first = '';
let restItems: string[] = [];

export async function loopWithDefault(page: Page, cases: Case[]) {
  for (const { name, label = name } of cases) {
    console.log(label);
  }
  await page.getByRole('button').click();
}

export async function loopWithNested(page: Page, sections: Record<string, Section>) {
  for (const [key, { title }] of Object.entries(sections)) {
    console.log(key, title);
  }
  await page.getByRole('button').click();
}

export async function loopWithArrayRest(page: Page, rows: string[][]) {
  for (const [head, ...tail] of rows) {
    console.log(head, tail.length);
  }
  await page.getByRole('button').click();
}

export async function loopWithObjectRest(page: Page, cases: Case[]) {
  for (const { id, ...extra } of cases) {
    console.log(id, extra);
  }
  await page.getByRole('button').click();
}

export async function loopWithReassigned(page: Page, items: string[]) {
  for (reused of items) {
    console.log(reused);
  }
  await page.route('**/sync', async (route) => {
    reused = 'updated';
    await route.continue();
  });
  await page.getByRole('button').click();
}

export async function loopWithNoDeclaration(page: Page, items: string[], rows: string[][]) {
  for (current of items) {
    console.log(current);
  }
  for ([first, ...restItems] of rows) {
    console.log(first, restItems.length);
  }
  await page.getByRole('button').click();
}

export async function loopWithReassignedLet(page: Page, items: string[]) {
  for (let item of items) {
    await page.route('**/sync', async (route) => {
      item = 'updated';
      await route.continue();
    });
    console.log(item);
  }
  await page.getByRole('button').click();
}

export async function maybeLog(page: Page, flag: boolean) {
  if (flag) {
    console.log(page.url());
  }
}

type OrderLike = { id: string; open(): Promise<void> };

let barePo: OrderLike;

export async function openBareLoop(page: Page, items: OrderLike[]) {
  for (barePo of items) {
    await barePo.open();
  }
  console.log(page.url());
}

export async function openReassignedLetLoop(page: Page, items: OrderLike[]) {
  for (let item of items) {
    await page.route('**/sync', async (route) => {
      item = items[0];
      await route.continue();
    });
    await item.open();
  }
}

export async function firstVisibleName(page: Page, names: string[]) {
  for (const n of names) {
    if (await page.getByText(n).isVisible()) {
      return n;
    }
  }
  return '';
}

export async function firstVisibleItem(page: Page, items: OrderLike[]) {
  for (const item of items) {
    if (await page.getByText(item.id).isVisible()) {
      return item;
    }
  }
  return items[0];
}

export async function maybeOrderId(_page: Page, order: OrderLike, flag: boolean) {
  if (flag) {
    return order.id;
  }
  return '';
}

export async function maybeOrder(_page: Page, order: OrderLike, flag: boolean) {
  if (flag) {
    return order;
  }
  return null;
}
