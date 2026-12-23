import { test } from "@playwright/test";

type Page = { keyboard: { press(key: string): Promise<void> } };

async function submit(page: Page) {
  await page.keyboard.press("Meta+Enter");
}

let shared: Page;

test("a local Page is not a Playwright page", async () => {
  await shared.keyboard.press("Meta+Enter");
  await submit(shared);
});
