import { expect, type Page } from '@playwright/test';

async function loadMap(canvas: Page, region: string) {
  await canvas.goto(region);
}

export async function explore(...parts: Parameters<typeof loadMap>) {
  await loadMap(...parts);
  await expect(parts[0].locator('main')).toHaveAttribute('data-map', 'ready');
}

export async function shifted(...parts: Parameters<typeof loadMap>) {
  await loadMap(...parts);
  parts.reverse();
  await expect(parts[0].locator('main')).toBeVisible();
}

export async function uncertain(slot: number, ...parts: Parameters<typeof loadMap>) {
  await loadMap(...parts);
  await expect(parts[slot].locator('main')).toBeVisible();
}
