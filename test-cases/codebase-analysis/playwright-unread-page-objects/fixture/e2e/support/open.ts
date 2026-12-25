import type { Page } from "@playwright/test";

export async function openOrders(page: Page) {
  await page.goto("http://localhost:3000/orders");
}

export async function openSettings(page: Page, tab: string) {
  await page.goto(`http://localhost:3000/settings/${tab}`);
}

export async function openDocs(page: Page) {
  await page.goto("https://docs.example.com/help");
}

// The page has moved to /basket.
export async function openBag(page: Page) {
  await page.goto("http://localhost:3000/bag");
}
