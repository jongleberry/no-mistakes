import { expect, test } from '../fixtures.mts';
import {
  loopWithArrayRest,
  loopWithDefault,
  loopWithNested,
  loopWithNoDeclaration,
  loopWithObjectRest,
  loopWithReassigned,
  loopWithReassignedLet,
} from '../helpers/loops.mts';

type Case = { name: string; label?: string; id?: number; extra?: string };
type Section = { title: string };

declare function getCases(): Case[];
declare function getRows(): string[][];
declare function getItems(): string[];
declare const SECTIONS: Record<string, Section>;

let current = '';
let reused = '';
let first = '';
let restItems: string[] = [];

test('test default pattern', async ({ page }) => {
  await page.goto('/orders');
  for (const { name, label = name } of getCases()) {
    console.log(label);
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('test nested pattern', async ({ page }) => {
  await page.goto('/orders');
  for (const [key, { title }] of Object.entries(SECTIONS)) {
    console.log(key, title);
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('test array rest pattern', async ({ page }) => {
  await page.goto('/orders');
  for (const [head, ...tail] of getRows()) {
    console.log(head, tail.length);
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('test object rest pattern', async ({ page }) => {
  await page.goto('/orders');
  for (const { id, ...extra } of getCases()) {
    console.log(id, extra);
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('test reassigned variable', async ({ page }) => {
  await page.goto('/orders');
  for (reused of getItems()) {
    console.log(reused);
  }
  await page.route('**/sync', async (route) => {
    reused = 'updated';
    await route.continue();
  });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('test bare assignment target', async ({ page }) => {
  await page.goto('/orders');
  for (current of getItems()) {
    console.log(current);
  }
  for ([first, ...restItems] of getRows()) {
    console.log(first, restItems.length);
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('helper default pattern', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await loopWithDefault(page, getCases());
  await page.getByRole('button').click();
});

test('helper nested pattern', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await loopWithNested(page, SECTIONS);
  await page.getByRole('button').click();
});

test('helper array rest pattern', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await loopWithArrayRest(page, getRows());
  await page.getByRole('button').click();
});

test('helper object rest pattern', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await loopWithObjectRest(page, getCases());
  await page.getByRole('button').click();
});

test('helper reassigned variable', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await loopWithReassigned(page, getItems());
  await page.getByRole('button').click();
});

test('test reassigned let declaration', async ({ page }) => {
  await page.goto('/orders');
  for (let item of getItems()) {
    await page.route('**/sync', async (route) => {
      item = 'updated';
      await route.continue();
    });
    console.log(item);
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('helper bare assignment target', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await loopWithNoDeclaration(page, getItems(), getRows());
  await page.getByRole('button').click();
});

test('helper reassigned let declaration', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await loopWithReassignedLet(page, getItems());
  await page.getByRole('button').click();
});
