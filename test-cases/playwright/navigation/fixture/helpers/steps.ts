import type { Page } from '@playwright/test';

export async function runSteps(...steps: Array<() => Promise<void>>) {
  for (const step of steps) await step();
}

export async function visitAll(page: Page, ...paths: string[]) {
  for (const path of paths) await page.goto(path);
}
